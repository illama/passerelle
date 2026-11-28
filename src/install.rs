//! Repérage des installations de Star Citizen (un dossier par canal).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

pub const CHANNELS: &[&str] = &["LIVE", "HOTFIX", "PTU", "EPTU", "TECH-PREVIEW"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Install {
    pub channel: String,
    pub dir: PathBuf,
    pub p4k: PathBuf,
    pub version: String,
}

impl Install {
    pub fn from_channel_dir(channel: &str, dir: PathBuf) -> Option<Self> {
        let p4k = dir.join("Data.p4k");
        if !p4k.is_file() {
            return None;
        }
        let version = read_version(&dir).unwrap_or_default();
        Some(Self { channel: channel.to_string(), dir, p4k, version })
    }

    /// Profil du joueur : le plus récent des `user/client/*/Profiles/default/actionmaps.xml`.
    pub fn actionmaps(&self) -> Option<PathBuf> {
        let client = self.dir.join("user").join("client");
        std::fs::read_dir(client)
            .ok()?
            .flatten()
            .map(|e| e.path().join("Profiles").join("default").join("actionmaps.xml"))
            .filter(|p| p.is_file())
            .max_by_key(|p| mtime(p))
    }

    pub fn user_cfg(&self) -> PathBuf {
        self.dir.join("user.cfg")
    }
}

pub fn mtime(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// Version lisible depuis `build_manifest.id` (« sc-alpha-4.10.3 » → « 4.10.3 »).
fn read_version(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("build_manifest.id")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let data = &v["Data"];
    let branch = data["Branch"].as_str().unwrap_or_default();
    let short = branch.rsplit('-').next().unwrap_or(branch).to_string();
    match data["RequestedP4ChangeNum"].as_str() {
        Some(n) if !n.is_empty() => Some(format!("{short} ({n})")),
        _ => Some(short).filter(|s| !s.is_empty()),
    }
}

/// Ramène un chemin quelconque (dossier de canal, exécutable, Data.p4k…)
/// au dossier racine qui contient les canaux.
fn root_of(path: &Path) -> Option<PathBuf> {
    let mut cur = Some(path);
    while let Some(p) = cur {
        let name = p.file_name()?.to_string_lossy().to_ascii_uppercase();
        if CHANNELS.contains(&name.as_str()) {
            return p.parent().map(Path::to_path_buf);
        }
        if name == "STARCITIZEN" {
            return Some(p.to_path_buf());
        }
        cur = p.parent();
    }
    None
}

/// Chemins cités dans les journaux du lanceur RSI.
pub fn paths_from_launcher_log(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in text.lines() {
        // « Launching Star Citizen LIVE from (C:\…\StarCitizen\LIVE) »
        if let Some(i) = line.find("Launching Star Citizen")
            && let Some(open) = line[i..].find('(')
            && let Some(close) = line[i + open..].find(')')
        {
            out.push(PathBuf::from(line[i + open + 1..i + open + close].trim()));
        }
        // « [LauncherSupport::validateDirectories] - C:\a, D:\b »
        if let Some(i) = line.find("validateDirectories]") {
            let rest = line[i..].split_once('-').map_or("", |x| x.1);
            out.extend(rest.split(',').map(|p| PathBuf::from(p.trim().replace("\\\\", "\\"))));
        }
        // « [Installer] - Installing Star Citizen LIVE at C:\… »
        if line.contains("[Installer]")
            && let Some(i) = line.find(" at ").or_else(|| line.find(" in "))
        {
            let p = line[i + 4..].trim().trim_matches('"').replace("\\\\", "\\");
            if p.len() > 3 && p.as_bytes().get(1) == Some(&b':') {
                out.push(PathBuf::from(p));
            }
        }
    }
    out
}

fn default_roots() -> Vec<PathBuf> {
    let mut v = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(pf) = std::env::var_os(var) {
            v.push(Path::new(&pf).join("Roberts Space Industries").join("StarCitizen"));
        }
    }
    for d in b'C'..=b'Z' {
        let drive = format!("{}:\\", d as char);
        if !Path::new(&drive).exists() {
            continue;
        }
        for sub in [
            "Roberts Space Industries\\StarCitizen",
            "Program Files\\Roberts Space Industries\\StarCitizen",
            "Program Files (x86)\\Roberts Space Industries\\StarCitizen",
            "StarCitizen",
            "Games\\StarCitizen",
            "Games\\Roberts Space Industries\\StarCitizen",
        ] {
            v.push(Path::new(&drive).join(sub));
        }
    }
    v
}

/// Chemins Windows (« X:\… ») présents dans un texte quelconque : journaux,
/// réglages JSON (barres obliques doublées), stockage local du lanceur.
pub fn paths_in_text(text: &str) -> Vec<PathBuf> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 3 < b.len() {
        let is_start = b[i].is_ascii_alphabetic()
            && b[i + 1] == b':'
            && (b[i + 2] == b'\\' || b[i + 2] == b'/')
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric());
        if !is_start {
            i += 1;
            continue;
        }
        let end = b[i..]
            .iter()
            .position(|&c| c < 0x20 || matches!(c, b'"' | b'\'' | b'<' | b'>' | b'|' | b'*' | b'?' | b',' | b';' | b')' | b']' | b'}'))
            .map_or(b.len(), |n| i + n);
        let raw = String::from_utf8_lossy(&b[i..end]);
        let mut p = raw.replace('/', "\\");
        while p.contains("\\\\") {
            p = p.replace("\\\\", "\\");
        }
        let p = p.trim_end_matches(['\\', ' ', '.']).to_string();
        let low = p.to_ascii_lowercase();
        if low.contains("starcitizen") || low.contains("star citizen") || low.contains("roberts space") || low.contains("\\live") || low.contains("\\ptu") {
            out.push(PathBuf::from(p));
        }
        i = end.max(i + 1);
    }
    out
}

fn decode_utf16le(bytes: &[u8]) -> String {
    let u: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&u)
}

/// Tous les fichiers du lanceur RSI (journaux, réglages, stockage local) :
/// le chemin de la bibliothèque de jeux y figure toujours quelque part.
fn launcher_paths() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for var in ["APPDATA", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            dirs.push(Path::new(&base).join("rsilauncher"));
        }
    }
    let mut files = Vec::new();
    let mut stack: Vec<(PathBuf, u8)> = dirs.into_iter().map(|d| (d, 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = e.path();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                // Caches du navigateur intégré : volumineux et inutiles.
                if depth < 5 && !matches!(name.as_str(), "cache" | "code cache" | "gpucache" | "dawncache" | "grshadercache" | "shadercache" | "crashpad" | "service worker" | "blob_storage" | "dawngraphitecache" | "dawnwebgpucache") {
                    stack.push((path, depth + 1));
                }
            } else if meta.len() < 32 << 20 {
                files.push(path);
            }
        }
    }
    // Petits fichiers d'abord (réglages, journaux), 96 Mo lus au plus.
    files.sort_by_key(|f| std::fs::metadata(f).map_or(u64::MAX, |m| m.len()));
    let mut budget: u64 = 96 << 20;
    let mut out = Vec::new();
    for f in files {
        let len = std::fs::metadata(&f).map_or(0, |m| m.len());
        if len > budget {
            break;
        }
        budget -= len;
        if let Ok(bytes) = std::fs::read(&f) {
            let text = String::from_utf8_lossy(&bytes);
            out.extend(paths_in_text(&text));
            out.extend(paths_from_launcher_log(&text));
            out.extend(paths_in_text(&decode_utf16le(&bytes)));
            if bytes.len() > 1 {
                out.extend(paths_in_text(&decode_utf16le(&bytes[1..])));
            }
        }
    }
    out
}

/// Racines possibles à partir d'un chemin cité (dossier de canal, dossier
/// de bibliothèque, exécutable…).
fn roots_from(path: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(r) = root_of(path) {
        v.push(r);
    }
    v.push(path.to_path_buf());
    v.push(path.join("StarCitizen"));
    // Tous les dossiers parents : couvre les chemins cités avec du texte en trop.
    v.extend(path.ancestors().skip(1).take(6).map(Path::to_path_buf));
    v
}

const SKIP: &[&str] = &[
    "windows", "$recycle.bin", "system volume information", "programdata", "users", "recovery",
    "perflogs", "$windows.~bt", "$windows.~ws", "msocache", "intel", "amd", "nvidia",
];

fn looks_relevant(name: &str) -> bool {
    ["roberts", "rsi", "star", "citizen", "jeu", "game", "program"].iter().any(|k| name.contains(k))
}

/// Recherche sur les disques : dossiers de 1er et 2e niveau, et 3e niveau
/// sous les dossiers dont le nom évoque des jeux. Seulement si rien d'autre n'a marché.
fn scan_drives() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let list = |p: &Path| -> Vec<(PathBuf, String)> {
        std::fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| (e.path(), e.file_name().to_string_lossy().to_ascii_lowercase()))
            .filter(|(_, n)| !SKIP.contains(&n.as_str()))
            .collect()
    };
    for d in b'C'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", d as char));
        if !drive.exists() {
            continue;
        }
        out.push(drive.clone());
        for (l1, n1) in list(&drive) {
            out.push(l1.clone());
            for (l2, n2) in list(&l1) {
                out.push(l2.clone());
                if looks_relevant(&n1) || looks_relevant(&n2) {
                    out.extend(list(&l2).into_iter().map(|(p, _)| p));
                }
            }
        }
    }
    out
}

fn add_installs(found: &mut Vec<Install>, roots: impl IntoIterator<Item = PathBuf>) {
    let mut seen = BTreeSet::new();
    for root in roots {
        if !seen.insert(root.clone()) {
            continue;
        }
        for ch in CHANNELS {
            if found.iter().any(|i| i.channel == *ch) {
                continue;
            }
            if let Some(i) = Install::from_channel_dir(ch, root.join(ch)) {
                found.push(i);
            }
        }
    }
}

/// Toutes les installations trouvées, avec les chemins imposés par
/// l'utilisateur (`overrides` : canal → Data.p4k ou dossier) en priorité.
pub fn detect(overrides: &[(String, PathBuf)]) -> Vec<Install> {
    let mut found: Vec<Install> = Vec::new();
    for (channel, path) in overrides {
        let dir = if path.is_file() { path.parent().map(Path::to_path_buf) } else { Some(path.clone()) };
        match dir.and_then(|d| Install::from_channel_dir(channel, d)) {
            Some(i) => found.push(i),
            None => crate::log!("Chemin manuel {channel} invalide (Data.p4k absent) : {}", path.display()),
        }
    }

    let cited = launcher_paths();
    let mut roots: Vec<PathBuf> = cited.iter().flat_map(|p| roots_from(p)).collect();
    roots.extend(default_roots());
    add_installs(&mut found, roots);
    crate::log!("Détection : {} chemins cités par le lanceur, {} installation(s)", cited.len(), found.len());

    if found.is_empty() {
        let start = std::time::Instant::now();
        let scanned = scan_drives();
        let n = scanned.len();
        add_installs(&mut found, scanned);
        crate::log!("Recherche sur les disques : {n} dossiers en {} ms, {} installation(s)", start.elapsed().as_millis(), found.len());
    }
    for i in &found {
        crate::log!("  {} {} : {}", i.channel, i.version, i.dir.display());
    }
    found.sort_by_key(|i| CHANNELS.iter().position(|c| *c == i.channel));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journaux_du_lanceur() {
        let log = "[2026-11-20] [info] Launching Star Citizen LIVE from (D:\\Jeux\\StarCitizen\\LIVE)\n\
                   [x] [LauncherSupport::validateDirectories] - C:\\\\Program Files\\\\Roberts Space Industries, E:\\SC\n\
                   [x] [Installer] - Installing Star Citizen PTU at F:\\RSI\\StarCitizen\\PTU";
        let p = paths_from_launcher_log(log);
        assert_eq!(p[0], PathBuf::from("D:\\Jeux\\StarCitizen\\LIVE"));
        assert!(p.contains(&PathBuf::from("E:\\SC")));
        assert!(p.contains(&PathBuf::from("F:\\RSI\\StarCitizen\\PTU")));
    }

    #[test]
    fn chemins_dans_un_texte_quelconque() {
        let json = r#"{"library":{"defaultInstallPath":"E:\\Jeux\\Roberts Space Industries","x":"C:/Users/a/AppData"},"g":"D:\\SC\\StarCitizen\\LIVE\\Bin64\\StarCitizen.exe"}"#;
        let p = paths_in_text(json);
        assert_eq!(p, [PathBuf::from("E:\\Jeux\\Roberts Space Industries"), PathBuf::from("D:\\SC\\StarCitizen\\LIVE\\Bin64\\StarCitizen.exe")]);
        let r = roots_from(&p[0]);
        assert!(r.contains(&p[0].join("StarCitizen")));
        // Texte UTF-16 (stockage local du navigateur intégré).
        let utf16: Vec<u8> = "xx \"F:\\RSI\\StarCitizen\" yy".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(paths_in_text(&decode_utf16le(&utf16)), [PathBuf::from("F:\\RSI\\StarCitizen")]);
    }

    #[test]
    fn racine_depuis_un_canal() {
        assert_eq!(root_of(Path::new("/jeux/StarCitizen/LIVE/Bin64")), Some(PathBuf::from("/jeux/StarCitizen")));
        assert_eq!(root_of(Path::new("/x/Tech-Preview")), Some(PathBuf::from("/x")));
        assert_eq!(root_of(Path::new("/x/y")), None);
    }

    #[test]
    fn dossier_de_canal() {
        let dir = std::env::temp_dir().join(format!("passerelle-inst-{}", std::process::id()));
        let live = dir.join("LIVE");
        let prof = live.join("user/client/0/Profiles/default");
        std::fs::create_dir_all(&prof).unwrap();
        std::fs::write(live.join("Data.p4k"), b"x").unwrap();
        std::fs::write(prof.join("actionmaps.xml"), b"<a/>").unwrap();
        std::fs::write(live.join("build_manifest.id"), r#"{"Data":{"Branch":"sc-alpha-4.10.3","RequestedP4ChangeNum":"13165946"}}"#).unwrap();
        let inst = Install::from_channel_dir("LIVE", live.clone()).unwrap();
        assert_eq!(inst.version, "4.10.3 (13165946)");
        assert_eq!(inst.actionmaps(), Some(prof.join("actionmaps.xml")));
        let found = detect(&[("LIVE".into(), live.join("Data.p4k"))]);
        assert_eq!(found[0].dir, live);
        std::fs::remove_dir_all(dir).ok();
    }
}
