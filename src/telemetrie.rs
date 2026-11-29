//! Télémétrie du jeu (Star Citizen 4.10.3+) : service gRPC local
//! `sc.game.telemetry.v1.GameTelemetryService` sur 127.0.0.1:2942.
//!
//! Client gRPC minimal sur HTTP/2 en clair : une seule requête en flux
//! (`TelemetryStream`), aucune dépendance réseau supplémentaire. Le flux
//! envoie des trames partielles (seulement le joueur, seulement le
//! vaisseau…) : on les fusionne et on oublie une partie qui n'est plus
//! envoyée depuis 3 s (on a quitté son siège, par exemple).

use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::proto::{self, Schema, Val};

pub const DEFAULT_PORT: u16 = 2942;
const PATH: &str = "/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream";
const ROOT: &str = "sc.game.telemetry.v1.TelemetryStreamResponse";
const STALE: Duration = Duration::from_secs(3);
const EMIT_EVERY: Duration = Duration::from_millis(100);
const EVENT_TTL: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub connected: bool,
    pub values: HashMap<String, Val>,
    /// Derniers événements (nom, âge) : mort, à terre, siège…
    pub events: Vec<(String, Instant)>,
}

impl Snapshot {
    pub fn get(&self, path: &str) -> Option<&Val> {
        self.values.get(path)
    }

    /// Comme `get`, mais tolère une organisation différente selon la version du
    /// jeu : même racine et même fin de chemin (« vehicle.….shields.level »).
    pub fn trouver(&self, path: &str) -> Option<(&str, &Val)> {
        if let Some((k, v)) = self.values.get_key_value(path) {
            return Some((k.as_str(), v));
        }
        let parts: Vec<&str> = path.split('.').collect();
        if parts.len() < 3 {
            return None;
        }
        let racine = parts[0];
        let fin = parts[parts.len() - 2..].join(".");
        let mut candidats: Vec<(&String, &Val)> =
            self.values.iter().filter(|(k, _)| k.starts_with(racine) && (k.ends_with(&format!(".{fin}")) || **k == fin)).collect();
        candidats.sort_by_key(|(k, _)| k.len());
        candidats.first().map(|(k, v)| (k.as_str(), *v))
    }
}

#[derive(Debug, Clone)]
pub enum Etat {
    /// Le jeu ne répond pas sur le port (fermé, ou télémétrie désactivée).
    Absent,
    Connecte,
    Erreur(String),
}

pub enum Message {
    Donnees(Arc<Snapshot>),
    Etat(Etat, String),
}

/// Réglages partagés avec le fil de télémétrie.
pub struct Controle {
    pub voulu: AtomicBool,
    pub port: AtomicU16,
    pub exe: Mutex<Option<PathBuf>>,
}

impl Controle {
    pub fn new() -> Arc<Self> {
        Arc::new(Self { voulu: AtomicBool::new(false), port: AtomicU16::new(DEFAULT_PORT), exe: Mutex::new(None) })
    }
}

// ---------------------------------------------------------------------------
// Schéma : lu dans StarCitizen.exe, sinon schéma intégré
// ---------------------------------------------------------------------------

const NEEDLE: &[u8] = b"sc/game/telemetry/v1/";

/// Cherche les descriptions `.proto` de la télémétrie intégrées à l'exécutable.
fn descriptors_from_exe(exe: &Path) -> io::Result<Vec<Vec<u8>>> {
    let mut f = std::fs::File::open(exe)?;
    let len = f.metadata()?.len();
    const CHUNK: usize = 16 << 20;
    let mut buf = vec![0u8; CHUNK + 256];
    let mut found: Vec<(u64, usize)> = Vec::new();
    let mut offset = 0u64;
    while offset < len {
        f.seek(SeekFrom::Start(offset))?;
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let hay = &buf[..n];
        let mut i = 0;
        while let Some(p) = hay[i..].windows(NEEDLE.len()).position(|w| w == NEEDLE) {
            let at = i + p;
            if let Some(end) = hay[at..].iter().take(96).position(|&c| c == 0 || !(0x20..=0x7E).contains(&c)) {
                let name = &hay[at..at + end];
                if name.ends_with(b".proto") && !found.iter().any(|(o, _)| *o == offset + at as u64) {
                    found.push((offset + at as u64, end));
                }
            }
            i = at + 1;
        }
        if n < CHUNK {
            break;
        }
        offset += CHUNK as u64;
    }
    let mut out = Vec::new();
    for (pos, name_len) in found {
        let start = pos.saturating_sub(2);
        f.seek(SeekFrom::Start(start))?;
        let mut win = vec![0u8; 256 * 1024];
        let n = f.read(&mut win)?;
        win.truncate(n);
        let rel = (pos - start) as usize;
        if let Some(d) = proto::descriptor_at(&win, rel, name_len) {
            out.push(d.to_vec());
        }
    }
    Ok(out)
}

pub fn fallback_schema() -> Schema {
    proto::parse_compact("sc.game.telemetry.v1", include_str!("telemetrie.schema"))
}

/// Schéma utilisé et sa provenance. La lecture de l'exécutable est mise en cache.
pub fn load_schema(exe: Option<&Path>, cache_dir: &Path) -> (Schema, String) {
    if let Some(exe) = exe.filter(|p| p.is_file()) {
        let meta = std::fs::metadata(exe).ok();
        let key = meta.map(|m| format!("{}-{}", m.len(), crate::install::mtime(exe))).unwrap_or_default();
        let cache = cache_dir.join(format!("telemetrie-v2-{key}.desc"));
        let descs: Vec<Vec<u8>> = match std::fs::read(&cache) {
            Ok(bytes) => split_cache(&bytes),
            Err(_) => {
                let d = descriptors_from_exe(exe).unwrap_or_default();
                let mut out = Vec::new();
                for x in &d {
                    out.extend_from_slice(&(x.len() as u32).to_le_bytes());
                    out.extend_from_slice(x);
                }
                let _ = std::fs::write(&cache, out);
                d
            }
        };
        let mut s = Schema::default();
        for d in &descs {
            let _ = s.add_file_descriptor(d);
        }
        if s.messages.contains_key(ROOT) {
            let src = format!("StarCitizen.exe ({} messages)", s.messages.len());
            return (s, src);
        }
    }
    (fallback_schema(), "schéma intégré".into())
}

fn split_cache(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut p = 0;
    while p + 4 <= bytes.len() {
        let n = u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap()) as usize;
        p += 4;
        let Some(d) = bytes.get(p..p + n) else { break };
        out.push(d.to_vec());
        p += n;
    }
    out
}

// ---------------------------------------------------------------------------
// HTTP/2 minimal
// ---------------------------------------------------------------------------

const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
const T_DATA: u8 = 0;
const T_HEADERS: u8 = 1;
const T_RST: u8 = 3;
const T_SETTINGS: u8 = 4;
const T_PING: u8 = 6;
const T_GOAWAY: u8 = 7;
const T_WINDOW: u8 = 8;
const F_END_STREAM: u8 = 0x1;
const F_ACK: u8 = 0x1;
const F_END_HEADERS: u8 = 0x4;
const F_PADDED: u8 = 0x8;
const F_PRIORITY: u8 = 0x20;

fn frame(out: &mut Vec<u8>, kind: u8, flags: u8, stream: u32, payload: &[u8]) {
    let n = payload.len() as u32;
    out.extend_from_slice(&n.to_be_bytes()[1..]);
    out.push(kind);
    out.push(flags);
    out.extend_from_slice(&stream.to_be_bytes());
    out.extend_from_slice(payload);
}

fn hpack_literal(out: &mut Vec<u8>, name_index: Option<u8>, name: &str, value: &str) {
    match name_index {
        // Littéral sans indexation, nom indexé (préfixe 4 bits).
        Some(i) if i < 15 => out.push(i),
        Some(i) => {
            out.push(0x0F);
            out.push(i - 15);
        }
        None => {
            out.push(0x00);
            out.push(name.len() as u8);
            out.extend_from_slice(name.as_bytes());
        }
    }
    out.push(value.len() as u8);
    out.extend_from_slice(value.as_bytes());
}

fn request(port: u16) -> Vec<u8> {
    let mut out = PREFACE.to_vec();
    // Réglages : pas de « push », grande fenêtre de réception.
    let mut s = Vec::new();
    s.extend_from_slice(&2u16.to_be_bytes());
    s.extend_from_slice(&0u32.to_be_bytes());
    s.extend_from_slice(&4u16.to_be_bytes());
    s.extend_from_slice(&0x7FFF_FFFFu32.to_be_bytes());
    frame(&mut out, T_SETTINGS, 0, 0, &s);
    frame(&mut out, T_WINDOW, 0, 0, &0x7FFF_0000u32.to_be_bytes());
    let mut h = vec![0x83, 0x86]; // :method POST, :scheme http
    hpack_literal(&mut h, Some(4), ":path", PATH);
    hpack_literal(&mut h, Some(1), ":authority", &format!("127.0.0.1:{port}"));
    hpack_literal(&mut h, Some(31), "content-type", "application/grpc");
    hpack_literal(&mut h, None, "te", "trailers");
    hpack_literal(&mut h, Some(58), "user-agent", concat!("passerelle/", env!("CARGO_PKG_VERSION")));
    frame(&mut out, T_HEADERS, F_END_HEADERS, 1, &h);
    // Message vide (TelemetryStreamRequest) : drapeau 0 + longueur 0.
    frame(&mut out, T_DATA, F_END_STREAM, 1, &[0, 0, 0, 0, 0]);
    out
}

/// Lit le flux et appelle `on_message` pour chaque message gRPC reçu.
/// Revient quand le flux se termine ou que `stop()` devient vrai.
pub fn stream(
    port: u16,
    connect_timeout: Duration,
    mut on_message: impl FnMut(&[u8]),
    stop: impl Fn() -> bool,
) -> io::Result<()> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, connect_timeout)?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_millis(500)))?;
    s.write_all(&request(port))?;

    let mut grpc = Vec::new();
    let mut consumed = 0u32;
    let mut header = [0u8; 9];
    let mut last_data = Instant::now();
    loop {
        if stop() {
            return Ok(());
        }
        match s.read_exact(&mut header) {
            Ok(()) => {}
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                if last_data.elapsed() > Duration::from_secs(20) {
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "aucune donnée depuis 20 s"));
                }
                continue;
            }
            Err(e) => return Err(e),
        }
        let len = u32::from_be_bytes([0, header[0], header[1], header[2]]) as usize;
        let (kind, flags) = (header[3], header[4]);
        let stream_id = u32::from_be_bytes([header[5], header[6], header[7], header[8]]) & 0x7FFF_FFFF;
        if len > 16 << 20 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "trame HTTP/2 trop grande"));
        }
        let mut payload = vec![0u8; len];
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.read_exact(&mut payload)?;
        s.set_read_timeout(Some(Duration::from_millis(500)))?;

        let mut reply = Vec::new();
        match kind {
            T_SETTINGS if flags & F_ACK == 0 => frame(&mut reply, T_SETTINGS, F_ACK, 0, &[]),
            T_PING if flags & F_ACK == 0 => frame(&mut reply, T_PING, F_ACK, 0, &payload),
            T_GOAWAY => return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "le jeu a fermé la connexion")),
            T_RST if stream_id == 1 => {
                let code = payload.get(..4).map_or(0, |c| u32::from_be_bytes(c.try_into().unwrap()));
                return Err(io::Error::new(io::ErrorKind::ConnectionReset, format!("flux refusé (code {code})")));
            }
            T_HEADERS if stream_id == 1 && flags & F_END_STREAM != 0 => {
                // Fin du flux (avec grpc-status dans les en-têtes de fin).
                return Ok(());
            }
            T_DATA if stream_id == 1 => {
                last_data = Instant::now();
                let mut body: &[u8] = &payload;
                if flags & F_PADDED != 0 && !body.is_empty() {
                    let pad = body[0] as usize;
                    body = body.get(1..body.len().saturating_sub(pad)).unwrap_or_default();
                }
                grpc.extend_from_slice(body);
                while grpc.len() >= 5 {
                    let n = u32::from_be_bytes([grpc[1], grpc[2], grpc[3], grpc[4]]) as usize;
                    if grpc.len() < 5 + n {
                        break;
                    }
                    if grpc[0] == 0 {
                        on_message(&grpc[5..5 + n]);
                    }
                    grpc.drain(..5 + n);
                }
                consumed = consumed.saturating_add(len as u32);
                if consumed > 1 << 20 {
                    frame(&mut reply, T_WINDOW, 0, 0, &consumed.to_be_bytes());
                    frame(&mut reply, T_WINDOW, 0, 1, &consumed.to_be_bytes());
                    consumed = 0;
                }
                if flags & F_END_STREAM != 0 {
                    return Ok(());
                }
            }
            _ => {
                let _ = (F_PRIORITY,);
            }
        }
        if !reply.is_empty() {
            s.write_all(&reply)?;
        }
    }
}

// ---------------------------------------------------------------------------
// Fusion des trames partielles
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Fusion {
    parts: HashMap<String, (Instant, Vec<(String, Val)>)>,
    events: Vec<(String, Instant)>,
}

impl Fusion {
    /// Intègre un message `TelemetryStreamResponse`.
    pub fn push(&mut self, schema: &Schema, msg: &[u8], now: Instant) {
        let mut values = Vec::new();
        schema.decode(ROOT, msg, "", &mut values);
        let mut fresh: HashMap<String, Vec<(String, Val)>> = HashMap::new();
        for (path, v) in values {
            let top = path.split('.').next().unwrap_or_default().to_string();
            if top == "events" {
                if path.ends_with(".type")
                    && let Val::Text(t) = &v
                {
                    self.events.push((t.clone(), now));
                }
                continue;
            }
            fresh.entry(top).or_default().push((path, v));
        }
        for (top, vals) in fresh {
            self.parts.insert(top, (now, vals));
        }
    }

    pub fn snapshot(&mut self, now: Instant) -> Snapshot {
        self.parts.retain(|_, (t, _)| now.duration_since(*t) < STALE);
        self.events.retain(|(_, t)| now.duration_since(*t) < EVENT_TTL);
        let mut values = HashMap::new();
        for (_, vals) in self.parts.values() {
            for (p, v) in vals {
                values.insert(p.clone(), v.clone());
            }
        }
        // Valeurs dérivées utiles à l'affichage.
        add_percent(&mut values);
        add_armes(&mut values);
        Snapshot { connected: true, values, events: self.events.clone() }
    }
}

/// « 4/4 » armes prêtes à tirer et alimentées.
fn add_armes(values: &mut HashMap<String, Val>) {
    let mut total = 0;
    let (mut pretes, mut alim) = (0, 0);
    for (k, v) in values.iter() {
        let Some(rest) = k.strip_prefix("weapons.weapons.") else { continue };
        if rest.ends_with(".ready_to_fire") {
            total += 1;
            pretes += (v == &Val::Bool(true)) as u32;
        } else if rest.ends_with(".is_powered") {
            alim += (v == &Val::Bool(true)) as u32;
        }
    }
    if total > 0 {
        values.insert("weapons.pretes".into(), Val::Text(format!("{pretes}/{total}")));
        values.insert("weapons.alimentees".into(), Val::Text(format!("{alim}/{total}")));
    }
}

/// Pour chaque jauge (current/max), ajoute « …percent » (0..100).
fn add_percent(values: &mut HashMap<String, Val>) {
    let gauges: Vec<(String, f64)> = values
        .iter()
        .filter_map(|(k, v)| {
            let base = k.strip_suffix(".current")?;
            let cur = v.num()?;
            let max = values.get(&format!("{base}.max"))?.num()?;
            (max > 0.0).then(|| (format!("{base}.percent"), (cur / max * 100.0).clamp(0.0, 100.0)))
        })
        .collect();
    for (k, p) in gauges {
        values.insert(k, Val::Num(p));
    }
}

// ---------------------------------------------------------------------------
// Fil de travail
// ---------------------------------------------------------------------------

pub fn start(ctrl: Arc<Controle>, cache_dir: PathBuf, tx: Sender<crate::plugin::Internal>) {
    std::thread::Builder::new()
        .name("passerelle-telemetrie".into())
        .spawn(move || {
            let mut schema: Option<(Schema, Option<PathBuf>, String)> = None;
            let mut dernier_etat = String::new();
            let send_etat = |etat: Etat, detail: String, last: &mut String| {
                let cle = format!("{etat:?}{detail}");
                if *last != cle {
                    *last = cle;
                    let _ = tx.send(crate::plugin::Internal::Telemetrie(Message::Etat(etat, detail)));
                }
            };
            loop {
                if !ctrl.voulu.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
                let exe = ctrl.exe.lock().map(|e| e.clone()).unwrap_or_default();
                if schema.as_ref().is_none_or(|(_, e, _)| *e != exe) {
                    let (s, src) = load_schema(exe.as_deref(), &cache_dir);
                    crate::log!("Télémétrie : schéma {src} (exe : {})", exe.as_ref().map_or("inconnu".into(), |p| p.display().to_string()));
                    schema = Some((s, exe.clone(), src));
                }
                let (s, _, src) = schema.as_ref().unwrap();
                let mut bruts: Vec<Vec<u8>> = Vec::new();
                let mut dernier_diag = Instant::now() - Duration::from_secs(10);
                let port = ctrl.port.load(Ordering::Relaxed);
                let mut fusion = Fusion::default();
                let mut last_emit = Instant::now() - EMIT_EVERY;
                let mut connected = false;
                let result = stream(
                    port,
                    Duration::from_millis(800),
                    |msg| {
                        let now = Instant::now();
                        if !connected {
                            connected = true;
                            send_etat(Etat::Connecte, String::new(), &mut dernier_etat);
                        }
                        fusion.push(s, msg, now);
                        bruts.push(msg.to_vec());
                        if bruts.len() > 4 {
                            bruts.remove(0);
                        }
                        if now.duration_since(dernier_diag) >= Duration::from_secs(5) {
                            dernier_diag = now;
                            let snap = fusion.snapshot(now);
                            let _ = std::fs::write(cache_dir.join("telemetrie-diagnostic.txt"), diagnostic(src, &exe, s, &snap, &bruts));
                        }
                        if now.duration_since(last_emit) >= EMIT_EVERY {
                            last_emit = now;
                            let snap = Arc::new(fusion.snapshot(now));
                            let _ = tx.send(crate::plugin::Internal::Telemetrie(Message::Donnees(snap)));
                        }
                    },
                    || !ctrl.voulu.load(Ordering::Relaxed),
                );
                let _ = tx.send(crate::plugin::Internal::Telemetrie(Message::Donnees(Arc::new(Snapshot::default()))));
                match result {
                    Err(e) if e.kind() == io::ErrorKind::ConnectionRefused || e.kind() == io::ErrorKind::TimedOut && !connected => {
                        send_etat(Etat::Absent, String::new(), &mut dernier_etat);
                    }
                    Err(e) => {
                        crate::log!("Télémétrie : {e}");
                        send_etat(Etat::Erreur(e.to_string()), String::new(), &mut dernier_etat);
                    }
                    Ok(()) => send_etat(Etat::Absent, String::new(), &mut dernier_etat),
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .expect("fil de télémétrie");
}

/// Contenu du fichier de diagnostic (%APPDATA%\\Passerelle\\telemetrie-diagnostic.txt).
pub fn diagnostic(src: &str, exe: &Option<PathBuf>, schema: &Schema, snap: &Snapshot, bruts: &[Vec<u8>]) -> String {
    use std::fmt::Write as _;
    let mut o = String::new();
    let _ = writeln!(o, "Passerelle {} — diagnostic de télémétrie", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(o, "Schéma : {src}");
    let _ = writeln!(o, "Exécutable : {}", exe.as_ref().map_or("inconnu".into(), |p| p.display().to_string()));
    let _ = writeln!(o, "\n== {} valeurs reçues ==", snap.values.len());
    let mut cles: Vec<_> = snap.values.iter().collect();
    cles.sort_by(|a, b| a.0.cmp(b.0));
    for (k, v) in cles {
        let _ = writeln!(o, "{k} = {v:?}");
    }
    let _ = writeln!(o, "\n== Événements récents ==");
    for (e, _) in &snap.events {
        let _ = writeln!(o, "{e}");
    }
    let _ = writeln!(o, "\n== Dernières trames brutes (hexadécimal) ==");
    for b in bruts {
        let hex: String = b.iter().take(4096).map(|x| format!("{x:02x}")).collect();
        let _ = writeln!(o, "{} octets : {hex}", b.len());
    }
    let _ = writeln!(o, "\n== Schéma utilisé ==\n{}", crate::proto::describe(schema));
    o
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::proto::enc;
    use std::net::TcpListener;

    /// Faux jeu : serveur HTTP/2 minimal qui envoie `messages` sur le flux.
    pub fn faux_jeu(messages: Vec<Vec<u8>>) -> (u16, std::thread::JoinHandle<Vec<u8>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut pre = [0u8; 24];
            c.read_exact(&mut pre).unwrap();
            assert_eq!(&pre, PREFACE);
            let mut got_headers = Vec::new();
            // Lit jusqu'au DATA de fin de requête.
            loop {
                let mut h = [0u8; 9];
                c.read_exact(&mut h).unwrap();
                let len = u32::from_be_bytes([0, h[0], h[1], h[2]]) as usize;
                let mut p = vec![0u8; len];
                c.read_exact(&mut p).unwrap();
                if h[3] == T_HEADERS {
                    got_headers = p;
                }
                if h[3] == T_DATA && h[4] & F_END_STREAM != 0 {
                    break;
                }
            }
            let mut out = Vec::new();
            frame(&mut out, T_SETTINGS, 0, 0, &[]);
            frame(&mut out, T_PING, 0, 0, b"12345678");
            frame(&mut out, T_HEADERS, F_END_HEADERS, 1, &[0x88]);
            // Messages gRPC, le premier coupé en deux trames DATA.
            let mut grpc = Vec::new();
            for m in &messages {
                grpc.push(0);
                grpc.extend_from_slice(&(m.len() as u32).to_be_bytes());
                grpc.extend_from_slice(m);
            }
            let cut = 3.min(grpc.len());
            frame(&mut out, T_DATA, 0, 1, &grpc[..cut]);
            frame(&mut out, T_DATA, 0, 1, &grpc[cut..]);
            frame(&mut out, T_HEADERS, F_END_STREAM | F_END_HEADERS, 1, &[0x88]);
            c.write_all(&out).unwrap();
            // Le client doit accuser réception des réglages et du ping.
            let mut ack = Vec::new();
            let _ = c.set_read_timeout(Some(Duration::from_millis(300)));
            let _ = c.read_to_end(&mut ack);
            assert!(ack.windows(2).any(|w| w == [T_PING, F_ACK]), "ping sans réponse");
            got_headers
        });
        (port, h)
    }

    pub fn trame_joueur(sante: f32, radiation: f32) -> Vec<u8> {
        let mut gauge = Vec::new();
        enc::f32(&mut gauge, 1, sante);
        enc::f32(&mut gauge, 2, 100.0);
        let mut vitals = Vec::new();
        enc::bytes(&mut vitals, 1, &gauge);
        enc::f32(&mut vitals, 7, 72.0);
        let mut env = Vec::new();
        enc::f32(&mut env, 2, radiation);
        let mut actor = Vec::new();
        enc::bytes(&mut actor, 1, &vitals);
        enc::bytes(&mut actor, 3, &env);
        let mut root = Vec::new();
        enc::bytes(&mut root, 6, &actor);
        root
    }

    pub fn trame_vaisseau(boucliers: f32) -> Vec<u8> {
        let mut shields = Vec::new();
        enc::f32(&mut shields, 1, boucliers);
        let mut cm = Vec::new();
        enc::uint(&mut cm, 1, 1);
        enc::uint(&mut cm, 2, 24);
        let mut weapons = Vec::new();
        enc::bytes(&mut weapons, 5, &cm);
        let mut state = Vec::new();
        enc::bytes(&mut state, 1, b"AEGS Gladius");
        enc::bytes(&mut state, 10, &shields);
        enc::f32(&mut state, 11, 0.9);
        let mut vehicle = Vec::new();
        enc::bytes(&mut vehicle, 2, &state);
        let mut ev = Vec::new();
        enc::uint(&mut ev, 1, 3);
        let mut events = Vec::new();
        enc::bytes(&mut events, 1, &ev);
        let mut root = Vec::new();
        enc::bytes(&mut root, 3, &vehicle);
        enc::bytes(&mut root, 4, &weapons);
        enc::bytes(&mut root, 5, &events);
        root
    }

    #[test]
    fn flux_grpc_face_a_un_faux_jeu() {
        let (port, server) = faux_jeu(vec![trame_joueur(87.0, 0.02), trame_vaisseau(0.75), trame_joueur(50.0, 0.5)]);
        let schema = fallback_schema();
        let mut fusion = Fusion::default();
        let mut n = 0;
        stream(port, Duration::from_secs(1), |m| {
            fusion.push(&schema, m, Instant::now());
            n += 1;
        }, || false)
        .unwrap();
        let headers = server.join().unwrap();
        assert!(headers.windows(PATH.len()).any(|w| w == PATH.as_bytes()));
        assert_eq!(n, 3);
        let snap = fusion.snapshot(Instant::now());
        let num = |k: &str| snap.get(k).and_then(Val::num);
        assert_eq!(num("actor.vitals.health.current"), Some(50.0), "trame la plus récente");
        assert_eq!(num("actor.vitals.health.percent"), Some(50.0));
        assert!((num("actor.environment.ambient_radiation_rate").unwrap() - 0.5).abs() < 1e-6);
        assert!((num("vehicle.state.shields.level").unwrap() - 0.75).abs() < 1e-6, "partie vaisseau conservée");
        assert_eq!(snap.get("vehicle.state.name"), Some(&Val::Text("AEGS Gladius".into())));
        assert_eq!(num("weapons.countermeasures.DECOY.amount"), Some(24.0));
        assert_eq!(snap.events[0].0, "ACTOR_ENTER_SEAT");
    }


    /// Trame réelle reçue de Star Citizen 4.10.3 LIVE (Constellation Andromeda, au sol).
    const TRAME_4_10_3: &str = "1a83021280020a2b5253495f436f6e7374656c6c6174696f6e5f416e64726f6d6564615f47535f393630383538373739343038121e5253495f436f6e7374656c6c6174696f6e5f416e64726f6d6564615f4753200128013a1408011004180120012802300238014001480150014284010a0608011003180112470a04080110011204080110011a040801100122002a0030013a00420208014a0208015204080110015a0408011001600168017001780182010408011001880101920104080110011a310d7124243415efec7f3f220515cf8f91402a051d0000803f3500fc5e443d5074ab4045712424b44d5199993f55601e87424a100801100118012001280138014001480122c0010a024001222a0a224b4c57455f4c6173657252657065617465725f53355f393630383538373739343537100118012001222a0a224b4c57455f4c6173657252657065617465725f53355f393630383538373739363032100118012001222a0a224b4c57455f4c6173657252657065617465725f53355f393630383538373739353533100118012001222a0a224b4c57455f4c6173657252657065617465725f53355f3936303835383737393432331001180120012a04080110302a0408021005329e010a4b0a0a0d0000c842150000c842120a0d0000803f150000803f1a0a0d8552b142150000c842220a0d75ef7b42150000c8422a0a0d00001242150000c8423d2b5e6d4245320b803f4d0000803f1246080310011a3c5253495f436f6e7374656c6c6174696f6e5f47535f50696c6f745f53434974656d5f5365617444617368626f6172645f393630383538373739343539209dbc271a070dfdffa7411801";

    pub fn snapshot_reel() -> Snapshot {
        let brut: Vec<u8> = (0..TRAME_4_10_3.len()).step_by(2).map(|i| u8::from_str_radix(&TRAME_4_10_3[i..i + 2], 16).unwrap()).collect();
        let mut f = Fusion::default();
        f.push(&fallback_schema(), &brut, Instant::now());
        f.snapshot(Instant::now())
    }

    #[test]
    fn trame_reelle_4_10_3() {
        let brut: Vec<u8> = (0..TRAME_4_10_3.len()).step_by(2).map(|i| u8::from_str_radix(&TRAME_4_10_3[i..i + 2], 16).unwrap()).collect();
        let schema = fallback_schema();
        let mut f = Fusion::default();
        f.push(&schema, &brut, Instant::now());
        let snap = f.snapshot(Instant::now());
        assert_eq!(snap.get("vehicle.state.flight.state.gear"), Some(&Val::Text("DEPLOYED".into())));
        assert_eq!(snap.get("vehicle.state.flight.state.is_landed"), Some(&Val::Bool(true)));
        assert_eq!(snap.get("weapons.countermeasures.DECOY.amount"), Some(&Val::Num(48.0)));
        assert_eq!(snap.get("weapons.countermeasures.NOISE.amount"), Some(&Val::Num(5.0)));
        assert_eq!(snap.get("weapons.pretes"), Some(&Val::Text("4/4".into())));
        assert_eq!(snap.get("vehicle.state.annunciators.wpn"), Some(&Val::Text("MINOR_ON".into())));
        assert_eq!(snap.get("actor.state.uec_balance"), Some(&Val::Num(646685.0)));
        assert_eq!(snap.get("actor.vitals.health.percent"), Some(&Val::Num(100.0)));
        // 4.10.3 n'envoie ni coque ni boucliers, et aucun champ inconnu.
        assert!(snap.get("vehicle.state.health").is_none());
        assert!(!snap.values.keys().any(|k| k.contains("shields") || k.contains('#')), "{:?}", snap.values.keys().filter(|k| k.contains('#')).collect::<Vec<_>>());
        assert_eq!(snap.values.len(), 129 + 2, "129 valeurs du diagnostic + 2 dérivées");
    }

    #[test]
    fn partie_perimee_oubliee() {
        let schema = fallback_schema();
        let mut f = Fusion::default();
        let t = Instant::now();
        f.push(&schema, &trame_vaisseau(1.0), t);
        f.push(&schema, &trame_joueur(100.0, 0.0), t + Duration::from_secs(2));
        let snap = f.snapshot(t + Duration::from_secs(4));
        assert!(snap.get("vehicle.state.health").is_none(), "vaisseau quitté");
        assert!(snap.get("actor.vitals.health.current").is_some());
    }

    #[test]
    fn jeu_absent() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        let e = stream(port, Duration::from_millis(300), |_| {}, || false).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::ConnectionRefused);
    }
}
