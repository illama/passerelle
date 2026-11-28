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
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        v.push(Path::new(&pf).join("Roberts Space Industries").join("StarCitizen"));
    }
    for d in b'C'..=b'Z' {
        let drive = format!("{}:\\", d as char);
        if !Path::new(&drive).exists() {
            continue;
        }
        for sub in [
            "Roberts Space Industries\\StarCitizen",
            "Program Files\\Roberts Space Industries\\StarCitizen",
            "StarCitizen",
            "Games\\StarCitizen",
            "Games\\Roberts Space Industries\\StarCitizen",
        ] {
            v.push(Path::new(&drive).join(sub));
        }
    }
    v
}

fn launcher_logs() -> Vec<PathBuf> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let dir = Path::new(&appdata).join("rsilauncher");
    let mut logs: Vec<PathBuf> = std::fs::read_dir(dir.join("logs"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("log")))
        .collect();
    logs.push(dir.join("log.log"));
    logs.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
    logs.truncate(5);
    logs
}

/// Toutes les installations trouvées, avec les chemins imposés par
/// l'utilisateur (`overrides` : canal → Data.p4k ou dossier) en priorité.
pub fn detect(overrides: &[(String, PathBuf)]) -> Vec<Install> {
    let mut found: Vec<Install> = Vec::new();
    for (channel, path) in overrides {
        let dir = if path.is_file() { path.parent().map(Path::to_path_buf) } else { Some(path.clone()) };
        if let Some(i) = dir.and_then(|d| Install::from_channel_dir(channel, d)) {
            found.push(i);
        }
    }

    let mut roots = BTreeSet::new();
    for log in launcher_logs() {
        if let Ok(bytes) = std::fs::read(&log) {
            let text = String::from_utf8_lossy(&bytes);
            roots.extend(paths_from_launcher_log(&text).iter().filter_map(|p| root_of(p)));
        }
    }
    roots.extend(default_roots());

    for root in roots {
        for ch in CHANNELS {
            if found.iter().any(|i| i.channel == *ch) {
                continue;
            }
            if let Some(i) = Install::from_channel_dir(ch, root.join(ch)) {
                found.push(i);
            }
        }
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
