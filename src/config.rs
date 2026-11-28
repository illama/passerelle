//! Réglages globaux (fichier `config.json` dans %APPDATA%\Passerelle).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// « auto » ou un canal (LIVE, PTU…).
    pub canal: String,
    /// « auto » (langue du jeu) ou un dossier de langue (`french_(france)`…).
    pub langue: String,
    /// Durée d'un appui bref, en millisecondes.
    pub duree_appui_ms: u64,
    /// Chemins imposés : canal → Data.p4k (ou dossier du canal).
    pub chemins: Vec<(String, PathBuf)>,
    /// Port local de la télémétrie du jeu.
    pub telemetrie_port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self { canal: "auto".into(), langue: "auto".into(), duree_appui_ms: 60, chemins: Vec::new(), telemetrie_port: crate::telemetrie::DEFAULT_PORT }
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("Passerelle");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

impl Config {
    pub fn load() -> Self {
        std::fs::read_to_string(data_dir().join("config.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = data_dir().join("config.json");
        let tmp = path.with_extension("tmp");
        if let Ok(text) = serde_json::to_string_pretty(self)
            && std::fs::write(&tmp, text).is_ok()
        {
            let _ = std::fs::rename(tmp, path);
        }
    }

    pub fn sanitize(&mut self) {
        self.duree_appui_ms = self.duree_appui_ms.clamp(20, 500);
        if self.telemetrie_port < 1024 {
            self.telemetrie_port = crate::telemetrie::DEFAULT_PORT;
        }
        self.canal = self.canal.trim().to_ascii_uppercase();
        if self.canal.is_empty() || self.canal == "AUTO" {
            self.canal = "auto".into();
        }
        if self.langue.trim().is_empty() {
            self.langue = "auto".into();
        }
        self.chemins.retain(|(_, p)| !p.as_os_str().is_empty());
    }
}
