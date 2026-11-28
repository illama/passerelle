//! XML binaire CryEngine (« CryXmlB »), utilisé pour defaultProfile.xml.
//!
//! En-tête de 44 octets : signature, puis positions/tailles des tables
//! de nœuds (28 octets), d'attributs (8 octets), d'enfants (4 octets)
//! et de la zone de chaînes.

use std::io;

use crate::xml::Element;

const SIGNATURE: &[u8] = b"CryXmlB";
const HEADER: usize = 44;
const NODE: usize = 28;
const MAX_DEPTH: usize = 256;

pub fn is_cryxml(data: &[u8]) -> bool {
    data.len() >= HEADER && data.starts_with(SIGNATURE)
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("CryXmlB : {msg}"))
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}

fn u16_at(d: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([d[o], d[o + 1]])
}

struct Doc<'a> {
    nodes: &'a [u8],
    node_count: usize,
    attrs: &'a [u8],
    attr_count: usize,
    childs: &'a [u8],
    child_count: usize,
    strings: &'a [u8],
}

fn slice(data: &[u8], pos: u32, len: usize) -> io::Result<&[u8]> {
    let pos = pos as usize;
    data.get(pos..pos.checked_add(len).ok_or_else(|| bad("débordement"))?)
        .ok_or_else(|| bad("table hors du fichier"))
}

impl Doc<'_> {
    fn string(&self, offset: u32) -> String {
        let Some(tail) = self.strings.get(offset as usize..) else { return String::new() };
        let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        String::from_utf8_lossy(&tail[..end]).into_owned()
    }

    fn build(&self, index: usize, depth: usize) -> io::Result<Element> {
        if depth > MAX_DEPTH {
            return Err(bad("imbrication trop profonde"));
        }
        if index >= self.node_count {
            return Err(bad("indice de nœud invalide"));
        }
        let n = &self.nodes[index * NODE..(index + 1) * NODE];
        let tag = u32_at(n, 0);
        let attr_count = u16_at(n, 8) as usize;
        let child_count = u16_at(n, 10) as usize;
        let first_attr = u32_at(n, 16) as usize;
        let first_child = u32_at(n, 20) as usize;

        if first_attr + attr_count > self.attr_count || first_child + child_count > self.child_count {
            return Err(bad("indices d'attributs ou d'enfants invalides"));
        }

        let attrs = (first_attr..first_attr + attr_count)
            .map(|a| {
                let o = a * 8;
                (self.string(u32_at(self.attrs, o)), self.string(u32_at(self.attrs, o + 4)))
            })
            .filter(|(k, _)| !k.is_empty())
            .collect();

        let mut children = Vec::with_capacity(child_count);
        for c in first_child..first_child + child_count {
            let child = u32_at(self.childs, c * 4) as usize;
            children.push(self.build(child, depth + 1)?);
        }

        Ok(Element { name: self.string(tag), attrs, children })
    }
}

pub fn parse(data: &[u8]) -> io::Result<Element> {
    if !is_cryxml(data) {
        return Err(bad("signature absente"));
    }
    let h = |i: usize| u32_at(data, 12 + i * 4);
    let (node_pos, node_count) = (h(0), h(1) as usize);
    let (attr_pos, attr_count) = (h(2), h(3) as usize);
    let (child_pos, child_count) = (h(4), h(5) as usize);
    let (str_pos, str_size) = (h(6), h(7) as usize);

    let doc = Doc {
        nodes: slice(data, node_pos, node_count.checked_mul(NODE).ok_or_else(|| bad("débordement"))?)?,
        node_count,
        attrs: slice(data, attr_pos, attr_count.checked_mul(8).ok_or_else(|| bad("débordement"))?)?,
        attr_count,
        childs: slice(data, child_pos, child_count.checked_mul(4).ok_or_else(|| bad("débordement"))?)?,
        child_count,
        strings: slice(data, str_pos, str_size)?,
    };
    if node_count == 0 {
        return Err(bad("aucun nœud"));
    }
    doc.build(0, 0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Encode un arbre en CryXmlB (pour les tests).
    pub fn encode(root: &Element) -> Vec<u8> {
        let mut nodes: Vec<(u32, u16, u16, u32, u32, u32)> = Vec::new();
        let mut attrs: Vec<(u32, u32)> = Vec::new();
        let mut childs: Vec<u32> = Vec::new();
        let mut strings: Vec<u8> = vec![0];
        let intern = |s: &str, strings: &mut Vec<u8>| -> u32 {
            let o = strings.len() as u32;
            strings.extend_from_slice(s.as_bytes());
            strings.push(0);
            o
        };
        // Parcours en largeur pour que les enfants d'un nœud soient contigus.
        let mut queue: std::collections::VecDeque<(&Element, u32)> = [(root, u32::MAX)].into();
        let mut order: Vec<&Element> = Vec::new();
        while let Some((e, parent)) = queue.pop_front() {
            let idx = order.len() as u32;
            order.push(e);
            let tag = intern(&e.name, &mut strings);
            let first_attr = attrs.len() as u32;
            for (k, v) in &e.attrs {
                let k = intern(k, &mut strings);
                let v = intern(v, &mut strings);
                attrs.push((k, v));
            }
            nodes.push((tag, e.attrs.len() as u16, e.children.len() as u16, parent, first_attr, 0));
            for c in &e.children {
                queue.push_back((c, idx));
            }
        }
        // Indices des enfants : en largeur, l'enfant i du nœud n arrive dans l'ordre.
        let mut next = 1u32;
        for (i, e) in order.iter().enumerate() {
            nodes[i].5 = childs.len() as u32;
            for _ in &e.children {
                childs.push(next);
                next += 1;
            }
        }
        let mut out = vec![0u8; HEADER];
        out[..7].copy_from_slice(SIGNATURE);
        let node_pos = out.len();
        for n in &nodes {
            out.extend_from_slice(&n.0.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&n.1.to_le_bytes());
            out.extend_from_slice(&n.2.to_le_bytes());
            out.extend_from_slice(&n.3.to_le_bytes());
            out.extend_from_slice(&n.4.to_le_bytes());
            out.extend_from_slice(&n.5.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
        }
        let attr_pos = out.len();
        for a in &attrs {
            out.extend_from_slice(&a.0.to_le_bytes());
            out.extend_from_slice(&a.1.to_le_bytes());
        }
        let child_pos = out.len();
        for c in &childs {
            out.extend_from_slice(&c.to_le_bytes());
        }
        let str_pos = out.len();
        out.extend_from_slice(&strings);
        let fields = [
            node_pos as u32,
            nodes.len() as u32,
            attr_pos as u32,
            attrs.len() as u32,
            child_pos as u32,
            childs.len() as u32,
            str_pos as u32,
            strings.len() as u32,
        ];
        for (i, f) in fields.iter().enumerate() {
            out[12 + i * 4..16 + i * 4].copy_from_slice(&f.to_le_bytes());
        }
        out
    }

    #[test]
    fn aller_retour() {
        let xml = r#"<profile><actionmap name="a"><action name="x" keyboard="n"/><action name="y"/></actionmap><b/></profile>"#;
        let tree = crate::xml::parse_text(xml).unwrap();
        let back = parse(&encode(&tree)).unwrap();
        assert_eq!(back.name, "profile");
        assert_eq!(back.children.len(), 2);
        let map = &back.children[0];
        assert_eq!(map.attr("name"), Some("a"));
        assert_eq!(map.children[0].attr("keyboard"), Some("n"));
        assert_eq!(map.children[1].attr("name"), Some("y"));
    }

    #[test]
    fn refuse_un_fichier_tronque() {
        let tree = crate::xml::parse_text("<a><b/></a>").unwrap();
        let bytes = encode(&tree);
        assert!(parse(&bytes[..bytes.len() - 8]).is_err());
    }
}
