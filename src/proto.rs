//! Décodage protobuf piloté par un schéma (sans code généré).
//!
//! Le schéma vient de la description binaire intégrée à StarCitizen.exe
//! (`FileDescriptorProto`) quand elle est lisible, sinon d'un schéma texte
//! compact livré avec Passerelle. Les champs inconnus sont ignorés : une
//! nouvelle version du jeu ne casse rien, elle ajoute au pire des valeurs.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    F32,
    F64,
    I32,
    I64,
    U32,
    U64,
    S32,
    S64,
    Fixed32,
    Fixed64,
    SFixed32,
    SFixed64,
    Bool,
    Str,
    Bytes,
    /// Message ou énumération, résolu par nom complet.
    Named(String),
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub kind: Kind,
    pub repeated: bool,
    /// `optional` en proto3 : absent ≠ valeur par défaut.
    pub optional: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Message {
    pub fields: Vec<(u32, Field)>,
}

#[derive(Debug, Clone, Default)]
pub struct Schema {
    pub messages: HashMap<String, Message>,
    /// Énumération → (numéro → nom court).
    pub enums: HashMap<String, HashMap<i32, String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Num(f64),
    Bool(bool),
    Text(String),
}

impl Val {
    pub fn num(&self) -> Option<f64> {
        match self {
            Val::Num(n) => Some(*n),
            Val::Bool(b) => Some(*b as u8 as f64),
            Val::Text(_) => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Lecture du format binaire
// ---------------------------------------------------------------------------

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, p: 0 }
    }
    fn done(&self) -> bool {
        self.p >= self.b.len()
    }
    fn varint(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.b.get(self.p)?;
            self.p += 1;
            v |= ((byte & 0x7F) as u64) << shift;
            if byte & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.p..self.p.checked_add(n)?)?;
        self.p += n;
        Some(s)
    }
    fn fixed32(&mut self) -> Option<u32> {
        self.take(4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn fixed64(&mut self) -> Option<u64> {
        self.take(8).map(|s| u64::from_le_bytes(s.try_into().unwrap()))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.varint()? as usize;
        self.take(n)
    }
    /// (numéro de champ, type de transport)
    fn tag(&mut self) -> Option<(u32, u8)> {
        let t = self.varint()?;
        Some(((t >> 3) as u32, (t & 7) as u8))
    }
    fn skip(&mut self, wire: u8) -> Option<()> {
        match wire {
            0 => self.varint().map(|_| ()),
            1 => self.take(8).map(|_| ()),
            2 => self.bytes().map(|_| ()),
            5 => self.take(4).map(|_| ()),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Décodage d'un message en valeurs à plat (« actor.vitals.health.current »)
// ---------------------------------------------------------------------------

impl Schema {
    fn scalar(&self, kind: &Kind, r: &mut Reader, wire: u8) -> Option<Val> {
        Some(match (kind, wire) {
            (Kind::F32, 5) => Val::Num(f32::from_bits(r.fixed32()?) as f64),
            (Kind::F64, 1) => Val::Num(f64::from_bits(r.fixed64()?)),
            (Kind::Fixed32, 5) => Val::Num(r.fixed32()? as f64),
            (Kind::SFixed32, 5) => Val::Num(r.fixed32()? as i32 as f64),
            (Kind::Fixed64, 1) => Val::Num(r.fixed64()? as f64),
            (Kind::SFixed64, 1) => Val::Num(r.fixed64()? as i64 as f64),
            (Kind::Bool, 0) => Val::Bool(r.varint()? != 0),
            (Kind::I32, 0) => Val::Num(r.varint()? as i32 as f64),
            (Kind::I64, 0) => Val::Num(r.varint()? as i64 as f64),
            (Kind::U32 | Kind::U64, 0) => Val::Num(r.varint()? as f64),
            (Kind::S32 | Kind::S64, 0) => {
                let v = r.varint()?;
                Val::Num(((v >> 1) as i64 ^ -((v & 1) as i64)) as f64)
            }
            (Kind::Str, 2) => Val::Text(String::from_utf8_lossy(r.bytes()?).into_owned()),
            (Kind::Bytes, 2) => Val::Text(format!("{} octets", r.bytes()?.len())),
            (Kind::Named(n), 0) => {
                let v = r.varint()? as i32;
                let name = self.enums.get(n).and_then(|e| e.get(&v)).cloned().unwrap_or_else(|| v.to_string());
                Val::Text(name)
            }
            _ => return None,
        })
    }

    fn default_of(&self, kind: &Kind) -> Option<Val> {
        Some(match kind {
            Kind::Bool => Val::Bool(false),
            Kind::Str => Val::Text(String::new()),
            Kind::Bytes => return None,
            Kind::Named(n) => {
                let e = self.enums.get(n)?;
                Val::Text(e.get(&0).cloned().unwrap_or_else(|| "0".into()))
            },
            _ => Val::Num(0.0),
        })
    }

    /// Décode `data` (message `msg`) et ajoute les valeurs à `out`, préfixées par `prefix`.
    pub fn decode(&self, msg: &str, data: &[u8], prefix: &str, out: &mut Vec<(String, Val)>) {
        let Some(m) = self.messages.get(msg) else { return };
        let mut seen: Vec<u32> = Vec::new();
        let mut counters: HashMap<u32, usize> = HashMap::new();
        let mut r = Reader::new(data);
        while !r.done() {
            let Some((num, wire)) = r.tag() else { return };
            let Some((_, f)) = m.fields.iter().find(|(n, _)| *n == num) else {
                // Champ absent du schéma (nouveauté du jeu, schéma d'une autre version) :
                // décodé quand même, sous « …#numéro ».
                let i = counters.entry(num).or_insert(0);
                let path = match (prefix.is_empty(), *i) {
                    (true, 0) => format!("#{num}"),
                    (true, k) => format!("#{num}.{k}"),
                    (false, 0) => format!("{prefix}.#{num}"),
                    (false, k) => format!("{prefix}.#{num}.{k}"),
                };
                *i += 1;
                if raw_field(&mut r, wire, &path, out, 0).is_none() {
                    return;
                }
                continue;
            };
            seen.push(num);
            let path = if prefix.is_empty() { f.name.clone() } else { format!("{prefix}.{}", f.name) };
            let is_msg = matches!(&f.kind, Kind::Named(n) if self.messages.contains_key(n));
            if is_msg {
                let Some(sub) = r.bytes() else { return };
                let Kind::Named(n) = &f.kind else { unreachable!() };
                if f.repeated {
                    let i = counters.entry(num).or_insert(0);
                    // Liste dont les éléments ont un « type » énuméré : on indexe par ce type
                    // (« countermeasures.DECOY.amount » plutôt que « countermeasures.0.amount »).
                    let key = self.type_key(n, sub).unwrap_or_else(|| i.to_string());
                    *i += 1;
                    self.decode(n, sub, &format!("{path}.{key}"), out);
                } else {
                    self.decode(n, sub, &path, out);
                }
                continue;
            }
            if f.repeated && wire == 2 && !matches!(f.kind, Kind::Str | Kind::Bytes) {
                // Liste « packed » de nombres.
                let Some(packed) = r.bytes() else { return };
                let mut pr = Reader::new(packed);
                let inner = match f.kind {
                    Kind::F32 | Kind::Fixed32 | Kind::SFixed32 => 5,
                    Kind::F64 | Kind::Fixed64 | Kind::SFixed64 => 1,
                    _ => 0,
                };
                while !pr.done() {
                    let i = counters.entry(num).or_insert(0);
                    let Some(v) = self.scalar(&f.kind, &mut pr, inner) else { break };
                    out.push((format!("{path}.{i}"), v));
                    *i += 1;
                }
                continue;
            }
            match self.scalar(&f.kind, &mut r, wire) {
                Some(v) if f.repeated => {
                    let i = counters.entry(num).or_insert(0);
                    out.push((format!("{path}.{i}"), v));
                    *i += 1;
                }
                Some(v) => out.push((path, v)),
                None => {
                    if r.skip(wire).is_none() {
                        return;
                    }
                }
            }
        }
        // proto3 n'envoie pas les valeurs par défaut : on les complète.
        for (num, f) in &m.fields {
            if f.repeated || f.optional || seen.contains(num) {
                continue;
            }
            if let Some(v) = self.default_of(&f.kind) {
                let path = if prefix.is_empty() { f.name.clone() } else { format!("{prefix}.{}", f.name) };
                out.push((path, v));
            }
        }
    }

    fn type_key(&self, msg: &str, data: &[u8]) -> Option<String> {
        let m = self.messages.get(msg)?;
        let (num, f) = m.fields.iter().find(|(_, f)| f.name == "type")?;
        let Kind::Named(e) = &f.kind else { return None };
        let names = self.enums.get(e)?;
        let mut r = Reader::new(data);
        while !r.done() {
            let (n, wire) = r.tag()?;
            if n == *num && wire == 0 {
                let v = r.varint()? as i32;
                return names.get(&v).cloned();
            }
            r.skip(wire)?;
        }
        names.get(&0).cloned()
    }
}

/// Décodage sans schéma d'un champ : nombre, texte ou sous-message deviné.
fn raw_field(r: &mut Reader, wire: u8, path: &str, out: &mut Vec<(String, Val)>, depth: u8) -> Option<()> {
    match wire {
        0 => out.push((path.to_string(), Val::Num(r.varint()? as i64 as f64))),
        5 => out.push((path.to_string(), Val::Num(f32::from_bits(r.fixed32()?) as f64))),
        1 => out.push((path.to_string(), Val::Num(f64::from_bits(r.fixed64()?)))),
        2 => {
            let b = r.bytes()?;
            let mut sub = Vec::new();
            if depth < 8 && !b.is_empty() && raw_message(b, path, &mut sub, depth + 1) {
                out.extend(sub);
            } else if let Ok(t) = std::str::from_utf8(b)
                && t.chars().all(|c| !c.is_control())
            {
                out.push((path.to_string(), Val::Text(t.to_string())));
            } else if b.len() % 4 == 0 && !b.is_empty() {
                // Liste « packed » de flottants (le cas le plus courant ici).
                for (i, c) in b.chunks_exact(4).enumerate() {
                    out.push((format!("{path}.{i}"), Val::Num(f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64)));
                }
            }
        }
        _ => return None,
    }
    Some(())
}

/// Vrai si `b` se lit entièrement comme un message protobuf.
fn raw_message(b: &[u8], prefix: &str, out: &mut Vec<(String, Val)>, depth: u8) -> bool {
    let mut r = Reader::new(b);
    let mut counters: HashMap<u32, usize> = HashMap::new();
    while !r.done() {
        let Some((num, wire)) = r.tag() else { return false };
        if num == 0 || num > 10_000 {
            return false;
        }
        let i = counters.entry(num).or_insert(0);
        let path = if *i == 0 { format!("{prefix}.#{num}") } else { format!("{prefix}.#{num}.{i}") };
        *i += 1;
        if raw_field(&mut r, wire, &path, out, depth).is_none() {
            return false;
        }
    }
    true
}

/// Description lisible du schéma (fichier de diagnostic).
pub fn describe(s: &Schema) -> String {
    use std::fmt::Write as _;
    let mut names: Vec<&String> = s.messages.keys().collect();
    names.sort();
    let mut out = String::new();
    for n in names {
        let _ = writeln!(out, "message {n}");
        for (num, f) in &s.messages[n].fields {
            let _ = writeln!(out, "  {num:>3} {}{} {:?}", f.name, if f.repeated { "[]" } else if f.optional { "?" } else { "" }, f.kind);
        }
    }
    out
}

/// « VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED » → « DEPLOYED » (préfixe commun retiré).
fn shorten_enum(values: &mut HashMap<i32, String>) {
    let names: Vec<&String> = values.values().collect();
    if names.len() < 2 {
        return;
    }
    let first = names[0].as_bytes();
    let mut common = first.len();
    for n in &names[1..] {
        common = common.min(first.iter().zip(n.as_bytes()).take_while(|(a, b)| a == b).count());
    }
    let cut = first[..common].iter().rposition(|&c| c == b'_').map_or(0, |i| i + 1);
    if cut > 0 && names.iter().all(|n| n.len() > cut) {
        for v in values.values_mut() {
            *v = v[cut..].to_string();
        }
    }
}

// ---------------------------------------------------------------------------
// Schéma depuis des descriptions binaires (FileDescriptorProto)
// ---------------------------------------------------------------------------

fn kind_from(t: u64, type_name: &str) -> Option<Kind> {
    Some(match t {
        1 => Kind::F64,
        2 => Kind::F32,
        3 => Kind::I64,
        4 => Kind::U64,
        5 => Kind::I32,
        6 => Kind::Fixed64,
        7 => Kind::Fixed32,
        8 => Kind::Bool,
        9 => Kind::Str,
        11 | 14 => Kind::Named(type_name.trim_start_matches('.').to_string()),
        12 => Kind::Bytes,
        13 => Kind::U32,
        15 => Kind::SFixed32,
        16 => Kind::SFixed64,
        17 => Kind::S32,
        18 => Kind::S64,
        _ => return None,
    })
}

impl Schema {
    fn add_enum(&mut self, scope: &str, data: &[u8]) -> Option<()> {
        let mut r = Reader::new(data);
        let mut name = String::new();
        let mut values = HashMap::new();
        while !r.done() {
            let (n, w) = r.tag()?;
            match (n, w) {
                (1, 2) => name = String::from_utf8_lossy(r.bytes()?).into_owned(),
                (2, 2) => {
                    let mut vr = Reader::new(r.bytes()?);
                    let (mut vn, mut vnum) = (String::new(), 0i32);
                    while !vr.done() {
                        match vr.tag()? {
                            (1, 2) => vn = String::from_utf8_lossy(vr.bytes()?).into_owned(),
                            (2, 0) => vnum = vr.varint()? as i32,
                            (_, w) => vr.skip(w)?,
                        }
                    }
                    values.insert(vnum, vn);
                }
                (_, w) => r.skip(w)?,
            }
        }
        shorten_enum(&mut values);
        self.enums.insert(format!("{scope}.{name}"), values);
        Some(())
    }

    fn add_message(&mut self, scope: &str, data: &[u8]) -> Option<()> {
        let mut r = Reader::new(data);
        let mut name = String::new();
        let mut fields = Vec::new();
        let mut nested: Vec<&[u8]> = Vec::new();
        let mut enums: Vec<&[u8]> = Vec::new();
        while !r.done() {
            let (n, w) = r.tag()?;
            match (n, w) {
                (1, 2) => name = String::from_utf8_lossy(r.bytes()?).into_owned(),
                (2, 2) => {
                    let mut fr = Reader::new(r.bytes()?);
                    let (mut fname, mut num, mut label, mut t, mut tn, mut opt) = (String::new(), 0u32, 1u64, 0u64, String::new(), false);
                    while !fr.done() {
                        match fr.tag()? {
                            (1, 2) => fname = String::from_utf8_lossy(fr.bytes()?).into_owned(),
                            (3, 0) => num = fr.varint()? as u32,
                            (4, 0) => label = fr.varint()?,
                            (5, 0) => t = fr.varint()?,
                            (6, 2) => tn = String::from_utf8_lossy(fr.bytes()?).into_owned(),
                            (17, 0) => opt = fr.varint()? != 0,
                            (_, w) => fr.skip(w)?,
                        }
                    }
                    if let Some(kind) = kind_from(t, &tn) {
                        fields.push((num, Field { name: fname, kind, repeated: label == 3, optional: opt }));
                    }
                }
                (3, 2) => nested.push(r.bytes()?),
                (4, 2) => enums.push(r.bytes()?),
                (_, w) => r.skip(w)?,
            }
        }
        let full = format!("{scope}.{name}");
        for n in nested {
            self.add_message(&full, n)?;
        }
        for e in enums {
            self.add_enum(&full, e)?;
        }
        self.messages.insert(full, Message { fields });
        Some(())
    }

    /// Ajoute une description de fichier `.proto` compilée. Renvoie le
    /// nombre de messages lus, ou `None` si les données sont incohérentes.
    pub fn add_file_descriptor(&mut self, data: &[u8]) -> Option<usize> {
        let mut r = Reader::new(data);
        let mut package = String::new();
        let mut messages = Vec::new();
        let mut enums = Vec::new();
        // Tolérant : on garde tout ce qui a pu être lu avant une éventuelle incohérence.
        while !r.done() {
            let Some((n, w)) = r.tag() else { break };
            let ok = match (n, w) {
                (2, 2) => r.bytes().map(|b| package = String::from_utf8_lossy(b).into_owned()).is_some(),
                (4, 2) => r.bytes().map(|b| messages.push(b)).is_some(),
                (5, 2) => r.bytes().map(|b| enums.push(b)).is_some(),
                (1..=14, _) => r.skip(w).is_some(),
                _ => false,
            };
            if !ok {
                break;
            }
        }
        if package.is_empty() {
            return None;
        }
        let before = self.messages.len();
        for m in &messages {
            let _ = self.add_message(&package, m);
        }
        for e in &enums {
            let _ = self.add_enum(&package, e);
        }
        Some(self.messages.len() - before)
    }
}

/// Lit une description de fichier noyée dans un binaire : on part de son nom
/// (`0A <long> nom`) et on avance tant que les champs sont valides.
pub fn descriptor_at(blob: &[u8], name_pos: usize, name_len: usize) -> Option<&[u8]> {
    if name_pos < 2 || blob[name_pos - 2] != 0x0A || blob[name_pos - 1] as usize != name_len {
        return None;
    }
    let start = name_pos - 2;
    let mut r = Reader::new(&blob[start..]);
    let mut last_ok = 0;
    let mut seen_name = false;
    while let Some((n, w)) = r.tag() {
        // Un deuxième « name » : c'est la description du fichier suivant.
        if n == 1 {
            if seen_name {
                break;
            }
            seen_name = true;
        }
        if !(1..=14).contains(&n) || r.skip(w).is_none() {
            break;
        }
        last_ok = r.p;
    }
    (last_ok > 0).then(|| &blob[start..start + last_ok])
}

// ---------------------------------------------------------------------------
// Schéma texte compact (secours)
// ---------------------------------------------------------------------------

/// Syntaxe : `enum Nom { 0 A; 1 B; }` et `msg Nom { 1 champ type; 2 liste type[]; 3 opt type?; }`
/// (types : f32 f64 i32 i64 u32 u64 bool str bytes ou nom de message/énumération).
/// Les noms imbriqués s'écrivent `Parent.Enfant`.
pub fn parse_compact(package: &str, text: &str) -> Schema {
    let mut s = Schema::default();
    let text: String = text.lines().filter(|l| !l.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
    let mut tokens = text
        .split(|c: char| c.is_whitespace() || c == ';')
        .flat_map(|t| {
            // « {» et «}» peuvent être collés.
            let mut v = Vec::new();
            let mut cur = String::new();
            for ch in t.chars() {
                if ch == '{' || ch == '}' {
                    if !cur.is_empty() {
                        v.push(std::mem::take(&mut cur));
                    }
                    v.push(ch.to_string());
                } else {
                    cur.push(ch);
                }
            }
            if !cur.is_empty() {
                v.push(cur);
            }
            v
        })
        .filter(|t| !t.is_empty())
        .peekable();
    let full = |n: &str| format!("{package}.{n}");
    while let Some(kw) = tokens.next() {
        let Some(name) = tokens.next() else { break };
        if tokens.next().as_deref() != Some("{") {
            break;
        }
        match kw.as_str() {
            "enum" => {
                let mut values = HashMap::new();
                while let Some(t) = tokens.next() {
                    if t == "}" {
                        break;
                    }
                    let num: i32 = t.parse().unwrap_or(0);
                    let v = tokens.next().unwrap_or_default();
                    values.insert(num, v);
                }
                shorten_enum(&mut values);
                s.enums.insert(full(&name), values);
            }
            _ => {
                let mut fields = Vec::new();
                while let Some(t) = tokens.next() {
                    if t == "}" {
                        break;
                    }
                    let num: u32 = t.parse().unwrap_or(0);
                    let fname = tokens.next().unwrap_or_default();
                    let mut ty = tokens.next().unwrap_or_default();
                    let repeated = ty.ends_with("[]");
                    let optional = ty.ends_with('?');
                    ty = ty.trim_end_matches("[]").trim_end_matches('?').to_string();
                    let kind = match ty.as_str() {
                        "f32" => Kind::F32,
                        "f64" => Kind::F64,
                        "i32" => Kind::I32,
                        "i64" => Kind::I64,
                        "u32" => Kind::U32,
                        "u64" => Kind::U64,
                        "bool" => Kind::Bool,
                        "str" => Kind::Str,
                        "bytes" => Kind::Bytes,
                        other => Kind::Named(full(other)),
                    };
                    fields.push((num, Field { name: fname, kind, repeated, optional }));
                }
                s.messages.insert(full(&name), Message { fields });
            }
        }
    }
    s
}

/// Encodage minimal (tests et faux serveur).
#[cfg(test)]
pub mod enc {
    pub fn varint(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push((v as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    pub fn tag(out: &mut Vec<u8>, num: u32, wire: u8) {
        varint(out, ((num as u64) << 3) | wire as u64);
    }
    pub fn f32(out: &mut Vec<u8>, num: u32, v: f32) {
        tag(out, num, 5);
        out.extend_from_slice(&v.to_le_bytes());
    }
    pub fn uint(out: &mut Vec<u8>, num: u32, v: u64) {
        tag(out, num, 0);
        varint(out, v);
    }
    pub fn bytes(out: &mut Vec<u8>, num: u32, b: &[u8]) {
        tag(out, num, 2);
        varint(out, b.len() as u64);
        out.extend_from_slice(b);
    }
}

#[cfg(test)]
mod tests {
    use super::enc::*;
    use super::*;

    const SCHEMA: &str = "
        enum Kind { 0 KIND_UNSPECIFIED; 1 KIND_DECOY; 2 KIND_NOISE; }
        msg Gauge { 1 current f32; 2 max f32; }
        msg Cm { 1 type Kind; 2 amount u32; }
        msg Root { 1 health Gauge; 2 faces f32[]; 3 name str; 4 landed bool; 5 cms Cm[]; 6 gear Kind?; 7 balance i64; }";

    #[test]
    fn decode_a_plat_avec_valeurs_par_defaut() {
        let s = parse_compact("p", SCHEMA);
        let mut gauge = Vec::new();
        f32(&mut gauge, 1, 80.0);
        f32(&mut gauge, 2, 100.0);
        let mut msg = Vec::new();
        bytes(&mut msg, 1, &gauge);
        let mut packed = Vec::new();
        packed.extend_from_slice(&0.5f32.to_le_bytes());
        packed.extend_from_slice(&0.25f32.to_le_bytes());
        bytes(&mut msg, 2, &packed);
        bytes(&mut msg, 3, b"AEGS Gladius");
        let mut cm = Vec::new();
        uint(&mut cm, 1, 1);
        uint(&mut cm, 2, 12);
        bytes(&mut msg, 5, &cm);
        uint(&mut msg, 7, (-5i64) as u64);
        uint(&mut msg, 99, 7); // champ inconnu : décodé sans schéma
        let mut inconnu = Vec::new();
        f32(&mut inconnu, 3, 0.5);
        bytes(&mut msg, 98, &inconnu);

        let mut out = Vec::new();
        s.decode("p.Root", &msg, "", &mut out);
        let get = |k: &str| out.iter().find(|(p, _)| p == k).map(|(_, v)| v.clone());
        assert_eq!(get("health.current"), Some(Val::Num(80.0)));
        assert_eq!(get("faces.1"), Some(Val::Num(0.25)));
        assert_eq!(get("name"), Some(Val::Text("AEGS Gladius".into())));
        assert_eq!(get("cms.DECOY.amount"), Some(Val::Num(12.0)));
        assert_eq!(get("landed"), Some(Val::Bool(false)), "valeur par défaut complétée");
        assert_eq!(get("gear"), None, "optionnel absent");
        assert_eq!(get("balance"), Some(Val::Num(-5.0)));
        assert_eq!(get("#99"), Some(Val::Num(7.0)));
        assert_eq!(get("#98.#3"), Some(Val::Num(0.5)));
    }

    #[test]
    fn schema_depuis_une_description_binaire_noyee() {
        // FileDescriptorProto : name, package, message Gauge { float current = 1; }
        // et enum State { STATE_OFF = 0; STATE_ON = 1; }
        let mut field = Vec::new();
        bytes(&mut field, 1, b"current");
        uint(&mut field, 3, 1);
        uint(&mut field, 4, 1);
        uint(&mut field, 5, 2);
        let mut msg = Vec::new();
        bytes(&mut msg, 1, b"Gauge");
        bytes(&mut msg, 2, &field);
        let ev = |n: &str, v: u64| {
            let mut e = Vec::new();
            bytes(&mut e, 1, n.as_bytes());
            uint(&mut e, 2, v);
            e
        };
        let mut en = Vec::new();
        bytes(&mut en, 1, b"State");
        let (a, b) = (ev("STATE_OFF", 0), ev("STATE_ON", 1));
        bytes(&mut en, 2, &a);
        bytes(&mut en, 2, &b);
        let name = b"sc/game/telemetry/v1/types.proto";
        let mut file = Vec::new();
        bytes(&mut file, 1, name);
        bytes(&mut file, 2, b"sc.game.telemetry.v1");
        bytes(&mut file, 4, &msg);
        bytes(&mut file, 5, &en);
        let mut blob = b"\x00\x13garbage before".to_vec();
        let pos = blob.len() + 2;
        blob.extend_from_slice(&file);

        // La description du fichier suivant (nouveau « name ») ne doit pas être avalée.
        let mut suivant = Vec::new();
        bytes(&mut suivant, 1, b"sc/game/telemetry/v1/api.proto");
        bytes(&mut suivant, 2, b"sc.game.telemetry.v1");
        let fin = blob.len();
        blob.extend_from_slice(&suivant);
        blob.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0x00, 0x42]);
        let desc = descriptor_at(&blob, pos, name.len()).expect("description trouvée");
        assert_eq!(desc, &file[..]);
        assert_eq!(pos - 2 + desc.len(), fin);
        let mut s = Schema::default();
        assert_eq!(s.add_file_descriptor(desc), Some(1));
        assert!(s.messages.contains_key("sc.game.telemetry.v1.Gauge"));
        assert_eq!(s.enums["sc.game.telemetry.v1.State"][&1], "ON");
    }
}
