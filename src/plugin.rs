//! Logique du plugin : événements Stream Deck → actions du jeu.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::catalogue::{Action, Catalogue};
use crate::charge;
use crate::config::{self, Config};
use crate::engine::{Engine, Plan, plan_for};
use crate::install::{self, Install};
use crate::keys::{self, Input};
use crate::son::Son;
use crate::{affichage, telemetrie};

pub const PREFIX: &str = "org.illama.passerelle.";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Fonction,
    Bascule,
    Molette,
    Panneau,
    Telemetrie,
}

impl Kind {
    fn from_uuid(uuid: &str) -> Option<Self> {
        Some(match uuid.strip_prefix(PREFIX)? {
            "fonction" => Kind::Fonction,
            "bascule" => Kind::Bascule,
            "molette" => Kind::Molette,
            "panneau" => Kind::Panneau,
            "telemetrie" => Kind::Telemetrie,
            _ => return None,
        })
    }
}

struct Ctx {
    kind: Kind,
    encoder: bool,
    settings: Value,
    pressed: Option<Instant>,
}

impl Ctx {
    fn s(&self, key: &str) -> &str {
        self.settings[key].as_str().unwrap_or_default()
    }
    fn auto_title(&self) -> bool {
        self.settings["titreAuto"].as_bool().unwrap_or(true)
    }
}

/// Messages internes venant des fils de travail.
pub enum Internal {
    Loaded { installs: Vec<Install>, result: Result<(Install, charge::Loaded), String> },
    Tick,
    Telemetrie(crate::telemetrie::Message),
}

#[derive(Default)]
struct Status {
    state: &'static str, // "chargement" | "pret" | "erreur"
    message: String,
}

pub struct Plugin {
    pub out: Vec<String>,
    cfg: Config,
    installs: Vec<Install>,
    current: Option<Install>,
    catalogue: Option<Arc<Catalogue>>,
    /// Liste des fonctions déjà sérialisée pour les pages de réglage.
    pi_groups: Option<Arc<String>>,
    status: Status,
    contexts: HashMap<String, Ctx>,
    /// État des bascules, conservé quand on change de page du Stream Deck.
    toggles: HashMap<String, usize>,
    engine: Engine,
    son: Son,
    internal: Sender<Internal>,
    loading: bool,
    reload_again: bool,
    /// Pages de réglage ouvertes : elles reçoivent l'état après chaque chargement.
    pi_open: std::collections::HashSet<String>,
    // Télémétrie du jeu
    tele: Arc<telemetrie::Controle>,
    tele_snap: Option<Arc<telemetrie::Snapshot>>,
    tele_etat: (telemetrie::Etat, String),
    /// Dernier dessin envoyé par touche (on n'envoie que les changements).
    tele_dernier: HashMap<String, String>,
    tele_pi_envoi: Instant,
    debut: Instant,
}

fn fr_en(fr: &str, en: &str) -> String {
    if crate::i18n::anglais() { en } else { fr }.to_string()
}

fn wrap_title(label: &str, width: usize, lines: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    for word in label.split_whitespace() {
        match out.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= width => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(word.to_string()),
        }
    }
    if out.len() > lines {
        out.truncate(lines);
        if let Some(l) = out.last_mut() {
            l.push('…');
        }
    }
    out.join("\n")
}

impl Plugin {
    pub fn new(engine: Engine, son: Son, internal: Sender<Internal>, tele: Arc<telemetrie::Controle>) -> Self {
        let mut cfg = Config::load();
        cfg.sanitize();
        engine.set_stroke_ms(cfg.duree_appui_ms);
        tele.port.store(cfg.telemetrie_port, std::sync::atomic::Ordering::Relaxed);
        Self {
            out: Vec::new(),
            cfg,
            installs: Vec::new(),
            current: None,
            catalogue: None,
            pi_groups: None,
            status: Status { state: "chargement", message: fr_en("Recherche de Star Citizen…", "Looking for Star Citizen…") },
            contexts: HashMap::new(),
            toggles: HashMap::new(),
            engine,
            son,
            internal,
            loading: false,
            reload_again: false,
            pi_open: Default::default(),
            tele,
            tele_snap: None,
            tele_etat: (telemetrie::Etat::Absent, String::new()),
            tele_dernier: HashMap::new(),
            tele_pi_envoi: Instant::now(),
            debut: Instant::now(),
        }
    }

    fn send(&mut self, v: Value) {
        self.out.push(v.to_string());
    }

    // -----------------------------------------------------------------------
    // Chargement
    // -----------------------------------------------------------------------

    pub fn start_loading(&mut self) {
        if self.loading {
            self.reload_again = true;
            return;
        }
        self.loading = true;
        let cfg = self.cfg.clone();
        let tx = self.internal.clone();
        std::thread::Builder::new()
            .name("passerelle-chargement".into())
            .spawn(move || {
                let installs = install::detect(&cfg.chemins);
                let chosen = if cfg.canal == "auto" {
                    installs.iter().find(|i| i.channel == "LIVE").or(installs.first())
                } else {
                    installs.iter().find(|i| i.channel == cfg.canal)
                };
                let result = match chosen {
                    None if installs.is_empty() => Err(fr_en(
                        "Star Citizen introuvable : choisissez votre Data.p4k ci-dessous",
                        "Star Citizen not found: choose your Data.p4k below",
                    )),
                    None => Err(format!("{} {}", fr_en("Canal introuvable :", "Channel not found:"), cfg.canal)),
                    Some(i) => charge::load(i, &cfg.langue, &config::data_dir())
                        .map(|l| (i.clone(), l))
                        .map_err(|e| format!("{} {} : {e}", fr_en("Lecture impossible :", "Cannot read"), i.channel)),
                };
                let _ = tx.send(Internal::Loaded { installs, result });
            })
            .expect("fil de chargement");
    }

    pub fn on_internal(&mut self, msg: Internal) {
        match msg {
            Internal::Loaded { installs, result } => {
                self.loading = false;
                self.installs = installs;
                match result {
                    Ok((inst, loaded)) => {
                        let c = loaded.catalogue;
                        crate::log!(
                            "{} {} : {} fonctions, langue {}, {} ({} ms)",
                            inst.channel,
                            inst.version,
                            c.actions.len(),
                            c.language,
                            if loaded.from_cache { "cache" } else { "Data.p4k" },
                            loaded.millis
                        );
                        self.status = Status {
                            state: "pret",
                            message: format!("{} {} · {} {}", inst.channel, inst.version, c.actions.len(), fr_en("fonctions", "functions")),
                        };
                        self.pi_groups = Some(Arc::new(pi_groups(&c)));
                        self.catalogue = Some(Arc::new(c));
                        if let Ok(mut exe) = self.tele.exe.lock() {
                            *exe = Some(inst.dir.join("Bin64").join("StarCitizen.exe"));
                        }
                        self.current = Some(inst);
                    }
                    Err(e) => {
                        crate::log!("{e}");
                        self.status = Status { state: "erreur", message: e };
                    }
                }
                self.refresh_all();
                let open: Vec<String> = self.pi_open.iter().cloned().collect();
                for ctx in open {
                    self.send_pi(&ctx);
                }
                if std::mem::take(&mut self.reload_again) {
                    self.start_loading();
                }
            }
            Internal::Telemetrie(telemetrie::Message::Donnees(snap)) => {
                self.tele_snap = Some(snap);
                self.refresh_telemetrie(false);
                // Pages de télémétrie ouvertes : valeurs en direct, une fois par seconde.
                if self.tele_pi_envoi.elapsed() >= Duration::from_secs(1) {
                    self.tele_pi_envoi = Instant::now();
                    let ouvertes: Vec<String> = self
                        .pi_open
                        .iter()
                        .filter(|c| self.contexts.get(*c).is_some_and(|x| x.kind == Kind::Telemetrie))
                        .cloned()
                        .collect();
                    for c in ouvertes {
                        self.send_pi_telemetrie(&c);
                    }
                }
            }
            Internal::Telemetrie(telemetrie::Message::Etat(etat, detail)) => {
                crate::log!("Télémétrie : {etat:?} {detail}");
                self.tele_etat = (etat, detail);
                self.refresh_telemetrie(true);
                let ouvertes: Vec<String> = self.pi_open.iter().cloned().collect();
                for c in ouvertes {
                    if self.contexts.get(&c).is_some_and(|x| x.kind == Kind::Telemetrie) {
                        self.send_pi_telemetrie(&c);
                    }
                }
            }
            Internal::Tick => {
                // Profil modifié en jeu, mise à jour, changement de langue : on recharge.
                if self.loading {
                    return;
                }
                let changed = match (&self.current, &self.catalogue) {
                    (Some(i), Some(c)) => charge::signature(i, &charge::language(i, &self.cfg.langue), &config::data_dir()) != c.signature,
                    _ => false,
                };
                if changed {
                    crate::log!("Changement détecté, rechargement");
                    self.start_loading();
                }
            }
        }
    }

    fn force_rebuild(&mut self) {
        for i in &self.installs {
            let _ = std::fs::remove_file(config::data_dir().join(format!("catalogue-{}.json", i.channel.to_ascii_lowercase())));
        }
        self.status = Status { state: "chargement", message: fr_en("Lecture de Data.p4k…", "Reading Data.p4k…") };
        self.start_loading();
        self.refresh_all();
    }

    // -----------------------------------------------------------------------
    // Résolution
    // -----------------------------------------------------------------------

    fn resolve(&self, id: &str) -> Option<(Action, Input, Plan)> {
        let c = self.catalogue.as_ref()?;
        let a = c.get(id)?;
        let input = keys::parse(a.playable_binding()?)?;
        let plan = plan_for(&a.mode, &c.mode_of(a), &input);
        Some((a.clone(), input, plan))
    }

    fn label_of(&self, id: &str) -> Option<String> {
        self.catalogue.as_ref()?.get(id).map(|a| a.label.clone())
    }

    // -----------------------------------------------------------------------
    // Affichage (titres et écran des molettes)
    // -----------------------------------------------------------------------

    fn refresh_all(&mut self) {
        let ids: Vec<String> = self.contexts.keys().cloned().collect();
        for id in ids {
            self.refresh(&id);
        }
    }

    fn refresh(&mut self, ctx_id: &str) {
        let Some(ctx) = self.contexts.get(ctx_id) else { return };
        let (kind, encoder, auto) = (ctx.kind, ctx.encoder, ctx.auto_title());
        let fonction = ctx.s("fonction").to_string();
        let action = self.catalogue.as_ref().and_then(|c| c.get(&fonction)).cloned();
        let key_txt = action
            .as_ref()
            .map(|a| a.playable_binding().map_or_else(|| crate::i18n::t("Non assignée"), keys::display))
            .unwrap_or_default();

        match kind {
            Kind::Fonction | Kind::Bascule => {
                let state = *self.toggles.get(ctx_id).unwrap_or(&0);
                let label = match &action {
                    Some(a) if kind == Kind::Bascule && a.states.len() >= 2 => a.states[state.min(a.states.len() - 1)].clone(),
                    Some(a) => a.label.clone(),
                    None if fonction.is_empty() => crate::i18n::t("Choisir"),
                    None => crate::i18n::t("Introuvable"),
                };
                if kind == Kind::Bascule {
                    self.send(json!({"event": "setState", "context": ctx_id, "payload": {"state": state}}));
                }
                if encoder {
                    let mut payload = json!({"titre": label, "touche": key_txt});
                    if kind == Kind::Bascule {
                        payload["etat"] = json!({"value": state * 100});
                    }
                    self.send(json!({"event": "setFeedback", "context": ctx_id, "payload": payload}));
                } else if auto {
                    let title = if fonction.is_empty() { String::new() } else { wrap_title(&label, 10, 3) };
                    self.send(json!({"event": "setTitle", "context": ctx_id, "payload": {"title": title}}));
                }
            }
            Kind::Molette => {
                let (g, d, a) = {
                    let ctx = &self.contexts[ctx_id];
                    (ctx.s("gauche").to_string(), ctx.s("droite").to_string(), ctx.s("appui").to_string())
                };
                let nom = self.contexts[ctx_id].s("nom").to_string();
                let short = |id: &str, me: &Self| me.label_of(id).unwrap_or_else(|| if id.is_empty() { "—".into() } else { "?".into() });
                let titre = if !nom.is_empty() { nom } else if !a.is_empty() { short(&a, self) } else { crate::i18n::t("Molette") };
                let payload = json!({"titre": titre, "gauche": format!("◀ {}", short(&g, self)), "droite": format!("{} ▶", short(&d, self))});
                self.send(json!({"event": "setFeedback", "context": ctx_id, "payload": payload}));
            }
            Kind::Telemetrie => {
                self.tele_dernier.remove(ctx_id);
                self.refresh_telemetrie(false);
            }
            Kind::Panneau => {
                let title = match self.status.state {
                    "pret" => format!("{}\n{}", self.current.as_ref().map_or("", |i| i.channel.as_str()), self.catalogue.as_ref().map_or(0, |c| c.actions.len())),
                    "chargement" => crate::i18n::t("Lecture…"),
                    _ => crate::i18n::t("Erreur"),
                };
                if encoder {
                    self.send(json!({"event": "setFeedback", "context": ctx_id, "payload": {"titre": "Passerelle", "touche": title.replace('\n', " · ")}}));
                } else {
                    self.send(json!({"event": "setTitle", "context": ctx_id, "payload": {"title": title}}));
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Événements Stream Deck
    // -----------------------------------------------------------------------

    pub fn on_message(&mut self, text: &str) {
        let Ok(msg) = serde_json::from_str::<Value>(text) else { return };
        let event = msg["event"].as_str().unwrap_or_default();
        let ctx_id = msg["context"].as_str().unwrap_or_default().to_string();
        let payload = &msg["payload"];
        let now = Instant::now();

        // Action réglée alors qu'elle n'est pas affichée sur l'appareil (autre page,
        // autre calque de molette du Galleon) : le logiciel n'a pas envoyé willAppear.
        if matches!(event, "sendToPlugin" | "propertyInspectorDidAppear" | "didReceiveSettings")
            && !ctx_id.is_empty()
            && !self.contexts.contains_key(&ctx_id)
            && let Some(kind) = msg["action"].as_str().and_then(Kind::from_uuid)
        {
            let settings = if payload["settings"].is_object() { payload["settings"].clone() } else { json!({}) };
            self.contexts.insert(ctx_id.clone(), Ctx { kind, encoder: kind == Kind::Molette, settings, pressed: None });
        }

        match event {
            "willAppear" => {
                let Some(kind) = msg["action"].as_str().and_then(Kind::from_uuid) else { return };
                let encoder = payload["controller"].as_str() == Some("Encoder");
                let settings = payload["settings"].clone();
                self.contexts.insert(ctx_id.clone(), Ctx { kind, encoder, settings, pressed: None });
                self.update_tele_voulu();
                self.refresh(&ctx_id);
            }
            "willDisappear" => {
                self.engine.release(&ctx_id);
                self.pi_open.remove(&ctx_id);
                self.tele_dernier.remove(&ctx_id);
                self.contexts.remove(&ctx_id);
            }
            "didReceiveSettings" => {
                if let Some(ctx) = self.contexts.get_mut(&ctx_id) {
                    ctx.settings = payload["settings"].clone();
                }
                self.refresh(&ctx_id);
            }
            "keyDown" | "dialDown" => self.down(&ctx_id, now),
            "keyUp" | "dialUp" => self.up(&ctx_id, now),
            "touchTap" => {
                self.down(&ctx_id, now);
                self.up(&ctx_id, now);
            }
            "dialRotate" => self.rotate(&ctx_id, payload["ticks"].as_i64().unwrap_or(0)),
            "propertyInspectorDidAppear" => {
                self.pi_open.insert(ctx_id.clone());
                self.send_pi(&ctx_id);
            }
            "propertyInspectorDidDisappear" => {
                self.pi_open.remove(&ctx_id);
            }
            "sendToPlugin" => self.on_pi(&ctx_id, payload),
            "systemDidWakeUp" => self.engine.release_all(),
            _ => {}
        }
    }

    fn play_sound(&self, ctx_id: &str) {
        if let Some(ctx) = self.contexts.get(ctx_id) {
            self.son.play(ctx.s("son"));
        }
    }

    fn down(&mut self, ctx_id: &str, now: Instant) {
        let Some(ctx) = self.contexts.get_mut(ctx_id) else { return };
        ctx.pressed = Some(now);
        let (kind, id) = match ctx.kind {
            Kind::Fonction => (Kind::Fonction, ctx.s("fonction").to_string()),
            Kind::Molette => (Kind::Molette, ctx.s("appui").to_string()),
            Kind::Telemetrie => (Kind::Telemetrie, ctx.s("fonction").to_string()),
            _ => return,
        };
        if matches!(kind, Kind::Molette | Kind::Telemetrie) && id.is_empty() {
            return;
        }
        match self.resolve(&id) {
            Some((_, input, plan)) => {
                self.engine.press(ctx_id, input, plan);
                self.play_sound(ctx_id);
            }
            None => self.send(json!({"event": "showAlert", "context": ctx_id})),
        }
    }

    fn up(&mut self, ctx_id: &str, now: Instant) {
        let Some(ctx) = self.contexts.get_mut(ctx_id) else { return };
        let held = ctx.pressed.take().map(|t| now.duration_since(t)).unwrap_or_default();
        match ctx.kind {
            Kind::Fonction | Kind::Molette | Kind::Telemetrie => self.engine.release(ctx_id),
            Kind::Panneau => {
                self.force_rebuild();
                self.send(json!({"event": "showOk", "context": ctx_id}));
            }
            Kind::Bascule => {
                let long = Duration::from_secs_f64(ctx.settings["appuiLong"].as_f64().unwrap_or(1.0).clamp(0.2, 10.0));
                let id = ctx.s("fonction").to_string();
                let state = self.toggles.entry(ctx_id.to_string()).or_insert(0);
                if held >= long {
                    // Appui long : on resynchronise l'affichage sans rien envoyer au jeu.
                    *state ^= 1;
                    self.send(json!({"event": "showOk", "context": ctx_id}));
                } else if let Some((_, input, plan)) = self.resolve(&id) {
                    self.engine.tap(input, plan);
                    *self.toggles.get_mut(ctx_id).unwrap() ^= 1;
                    self.play_sound(ctx_id);
                } else {
                    self.send(json!({"event": "showAlert", "context": ctx_id}));
                    return;
                }
                self.refresh(ctx_id);
            }
        }
    }

    fn rotate(&mut self, ctx_id: &str, ticks: i64) {
        let Some(ctx) = self.contexts.get(ctx_id) else { return };
        if ticks == 0 {
            return;
        }
        let id = match ctx.kind {
            Kind::Molette if ticks < 0 => ctx.s("gauche").to_string(),
            Kind::Molette => ctx.s("droite").to_string(),
            _ => return,
        };
        if let Some((_, input, plan)) = self.resolve(&id) {
            // Une rotation est une suite d'appuis brefs, jamais un maintien.
            let plan = if plan == Plan::Mirror { Plan::Stroke } else { plan };
            self.engine.tap_n(input, plan, ticks.unsigned_abs() as u32);
        }
    }

    // -----------------------------------------------------------------------
    // Pages de réglage
    // -----------------------------------------------------------------------

    fn status_json(&self) -> Value {
        json!({
            "etat": self.status.state,
            "message": self.status.message,
            "canal": self.current.as_ref().map(|i| i.channel.clone()),
            "version": self.current.as_ref().map(|i| i.version.clone()),
            "langue": self.catalogue.as_ref().map(|c| c.language.clone()),
        })
    }

    fn send_pi(&mut self, ctx_id: &str) {
        let Some(ctx) = self.contexts.get(ctx_id) else { return };
        if ctx.kind == Kind::Telemetrie {
            // Liste des fonctions (pour « fonction à l'appui ») puis valeurs de télémétrie.
            let groups = self.pi_groups.clone();
            let msg = format!(
                r#"{{"event":"sendToPropertyInspector","context":{},"payload":{{"event":"catalogue","statut":{},"groupes":{}}}}}"#,
                Value::from(ctx_id),
                self.status_json(),
                groups.as_deref().map_or("[]", String::as_str)
            );
            self.out.push(msg);
            self.send_pi_telemetrie(ctx_id);
            return;
        }
        if ctx.kind == Kind::Panneau {
            let langues = self.current.as_ref().map(available_languages).unwrap_or_default();
            let payload = json!({
                "event": "panneau",
                "statut": self.status_json(),
                "config": self.cfg,
                "installations": self.installs,
                "langues": langues,
            });
            self.send(json!({"event": "sendToPropertyInspector", "context": ctx_id, "payload": payload}));
            return;
        }
        // La liste des fonctions (plusieurs centaines de Ko) est insérée telle quelle.
        let groups = self.pi_groups.clone();
        let msg = format!(
            r#"{{"event":"sendToPropertyInspector","context":{},"payload":{{"event":"catalogue","statut":{},"groupes":{}}}}}"#,
            Value::from(ctx_id),
            self.status_json(),
            groups.as_deref().map_or("[]", String::as_str)
        );
        self.out.push(msg);
    }

    fn on_pi(&mut self, ctx_id: &str, payload: &Value) {
        match payload["event"].as_str().unwrap_or_default() {
            "pret" => {
                self.pi_open.insert(ctx_id.to_string());
                self.send_pi(ctx_id);
            }
            "config" => {
                let Ok(mut cfg) = serde_json::from_value::<Config>(payload["config"].clone()) else { return };
                cfg.sanitize();
                let reload = cfg.canal != self.cfg.canal || cfg.langue != self.cfg.langue || cfg.chemins != self.cfg.chemins;
                self.engine.set_stroke_ms(cfg.duree_appui_ms);
                self.tele.port.store(cfg.telemetrie_port, std::sync::atomic::Ordering::Relaxed);
                cfg.save();
                self.cfg = cfg;
                if reload {
                    self.status = Status { state: "chargement", message: fr_en("Rechargement…", "Reloading…") };
                    self.start_loading();
                }
                self.send_pi(ctx_id);
            }
            "chemin" => {
                // Data.p4k choisi depuis n'importe quelle page : le canal est
                // déduit du dossier (LIVE, PTU…), LIVE par défaut.
                let Some(path) = payload["chemin"].as_str().map(str::trim).filter(|p| !p.is_empty()) else { return };
                let path = std::path::PathBuf::from(path);
                let dir = if path.is_dir() { path.clone() } else { path.parent().map(|p| p.to_path_buf()).unwrap_or_default() };
                let canal = dir
                    .file_name()
                    .map(|n| n.to_string_lossy().to_ascii_uppercase())
                    .filter(|n| install::CHANNELS.contains(&n.as_str()))
                    .unwrap_or_else(|| "LIVE".into());
                crate::log!("Chemin choisi pour {canal} : {}", path.display());
                self.cfg.chemins.retain(|(c, _)| *c != canal);
                self.cfg.chemins.push((canal.clone(), path));
                if self.cfg.canal != "auto" && self.cfg.canal != canal {
                    self.cfg.canal = "auto".into();
                }
                self.cfg.save();
                self.status = Status { state: "chargement", message: fr_en("Lecture de Data.p4k…", "Reading Data.p4k…") };
                self.start_loading();
                self.send_pi(ctx_id);
            }
            "reconstruire" => {
                self.force_rebuild();
                self.send_pi(ctx_id);
            }
            "activerTelemetrie" => {
                let resultat = activer_telemetrie(&self.installs);
                crate::log!("Activation de la télémétrie : {resultat}");
                self.send(json!({"event": "sendToPropertyInspector", "context": ctx_id,
                    "payload": {"event": "activation", "message": resultat}}));
            }
            "essai" => {
                // Bouton « Tester » de la page : joue la fonction une fois.
                if let Some((_, input, plan)) = payload["fonction"].as_str().and_then(|id| self.resolve(id)) {
                    self.engine.tap(input, plan);
                }
            }
            _ => {}
        }
    }

    fn update_tele_voulu(&self) {
        let voulu = self.contexts.values().any(|c| c.kind == Kind::Telemetrie);
        self.tele.voulu.store(voulu, std::sync::atomic::Ordering::Relaxed);
    }

    /// Redessine les touches de télémétrie dont l'affichage a changé.
    fn refresh_telemetrie(&mut self, force: bool) {
        let phase = (self.debut.elapsed().as_millis() / 450) % 2 == 1;
        let snap = self.tele_snap.clone().filter(|s| s.connected);
        let ids: Vec<String> = self.contexts.iter().filter(|(_, c)| c.kind == Kind::Telemetrie).map(|(k, _)| k.clone()).collect();
        for id in ids {
            let ctx = &self.contexts[&id];
            let reg = affichage::Reglages::depuis(&ctx.settings);
            let mut r = affichage::rendu(&reg, snap.as_deref());
            if snap.is_none() && !reg.chemin.is_empty() {
                r.valeur = match self.tele_etat.0 {
                    telemetrie::Etat::Erreur(_) => crate::i18n::t("Erreur"),
                    _ => crate::i18n::t("Hors jeu"),
                };
            }
            let msg = if ctx.encoder {
                json!({"event": "setFeedback", "context": id, "payload": affichage::feedback(&r, phase)})
            } else {
                json!({"event": "setImage", "context": id, "payload": {"image": affichage::data_url(&affichage::svg(&r, phase)), "target": 0}})
            }
            .to_string();
            if force || self.tele_dernier.get(&id) != Some(&msg) {
                self.tele_dernier.insert(id, msg.clone());
                self.out.push(msg);
            }
        }
    }

    fn send_pi_telemetrie(&mut self, ctx_id: &str) {
        let (etat, detail) = match &self.tele_etat.0 {
            telemetrie::Etat::Connecte => ("connecte", String::new()),
            telemetrie::Etat::Absent => ("absent", String::new()),
            telemetrie::Etat::Erreur(e) => ("erreur", e.clone()),
        };
        let payload = json!({
            "event": "telemetrie",
            "etat": etat,
            "detail": detail,
            "port": self.cfg.telemetrie_port,
            "champs": affichage::liste_pour_pi(self.tele_snap.as_deref().filter(|s| s.connected)),
        });
        self.send(json!({"event": "sendToPropertyInspector", "context": ctx_id, "payload": payload}));
    }

    pub fn shutdown(&self) {
        self.engine.release_all();
    }
}

/// Active la télémétrie du jeu : variable d'environnement utilisateur
/// (4.10.3) et ligne de user.cfg (5.0). Le jeu doit être relancé.
fn activer_telemetrie(installs: &[Install]) -> String {
    let mut faits = Vec::new();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let ok = std::process::Command::new("setx")
            .args(["GRPC_CLIENT_SERVER_ENABLED", "true"])
            .creation_flags(0x0800_0000) // pas de fenêtre de console
            .status()
            .is_ok_and(|s| s.success());
        faits.push(if ok {
            fr_en("variable GRPC_CLIENT_SERVER_ENABLED définie", "GRPC_CLIENT_SERVER_ENABLED variable set")
        } else {
            fr_en("échec de setx", "setx failed")
        });
    }
    for i in installs {
        let cfg = i.user_cfg();
        let texte = std::fs::read(&cfg).map(|b| crate::catalogue::decode_text(&b)).unwrap_or_default();
        if texte.lines().any(|l| l.trim().to_ascii_lowercase().replace(' ', "").starts_with("server.game.telemetry.enabled=1")) {
            continue;
        }
        let mut nouveau = texte.clone();
        if !nouveau.is_empty() && !nouveau.ends_with('\n') {
            nouveau.push_str("\r\n");
        }
        nouveau.push_str("server.game.telemetry.enabled = 1\r\n");
        if std::fs::write(&cfg, nouveau).is_ok() {
            faits.push(format!("{} {}", fr_en("user.cfg complété :", "user.cfg updated:"), i.channel));
        }
    }
    if faits.is_empty() {
        fr_en("Déjà activée.", "Already enabled.")
    } else {
        format!(
            "{}. {}",
            faits.join(", "),
            fr_en(
                "Fermez complètement le jeu et le lanceur RSI (icône près de l'horloge comprise), puis relancez.",
                "Fully close the game and the RSI Launcher (including its tray icon), then start them again."
            )
        )
    }
}

/// Dossiers de langue présents (archive : anglais ; dossier local : traductions).
fn available_languages(i: &Install) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(i.dir.join("data").join("Localization"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("global.ini").is_file())
        .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
        .collect();
    if !v.iter().any(|l| l == "english") {
        v.insert(0, "english".into());
    }
    v
}

/// Fonctions regroupées par catégorie, au format compact attendu par les pages.
fn pi_groups(c: &Catalogue) -> String {
    let mut groups: Vec<(String, Vec<Value>)> = Vec::new();
    for a in &c.actions {
        let title = if a.category == a.group { a.group.clone() } else { format!("{} › {}", a.category, a.group) };
        let binding = a.playable_binding();
        let ok = binding.and_then(keys::parse).is_some();
        let mut item = json!({
            "id": a.id,
            "l": a.label,
            "k": binding.map(keys::display).unwrap_or_default(),
            "m": a.mode,
        });
        if !a.description.is_empty() && a.description != a.label {
            item["d"] = a.description.clone().into();
        }
        if a.toggle {
            item["t"] = 1.into();
        }
        if !ok {
            item["x"] = 1.into();
        }
        if a.states.len() >= 2 {
            item["s"] = json!(a.states);
        }
        let other: Vec<String> = [("Joystick", &a.joystick), ("Manette", &a.gamepad)]
            .iter()
            .filter_map(|(n, b)| {
                b.as_ref().map(|b| if crate::i18n::anglais() { format!("{}: {b}", crate::i18n::t(n)) } else { format!("{n} : {b}") })
            })
            .collect();
        if !other.is_empty() {
            item["o"] = other.join(" · ").into();
        }
        match groups.iter_mut().find(|(t, _)| *t == title) {
            Some((_, v)) => v.push(item),
            None => groups.push((title, vec![item])),
        }
    }
    let arr: Vec<Value> = groups.into_iter().map(|(t, a)| json!({"g": t, "a": a})).collect();
    Value::from(arr).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Données réelles pour les captures des pages de réglage :
    /// `PASSERELLE_APERCU_PI=<dossier> PASSERELLE_PROFIL=… PASSERELLE_INI_EN=… PASSERELLE_INI_FR=… cargo test donnees_apercu`
    #[test]
    fn donnees_apercu() {
        let (Ok(dir), Ok(profil)) = (std::env::var("PASSERELLE_APERCU_PI"), std::env::var("PASSERELLE_PROFIL")) else { return };
        let root = crate::xml::parse_any(&std::fs::read(profil).unwrap()).unwrap();
        for (langue, var) in [("en", "PASSERELLE_INI_EN"), ("fr", "PASSERELLE_INI_FR")] {
            crate::i18n::forcer(langue == "en");
            let (modes, mut actions) = crate::catalogue::parse_profile(&root);
            let wanted = crate::catalogue::wanted_keys(&actions);
            let ini = std::env::var(var).ok().and_then(|p| std::fs::read(p).ok()).map(|b| crate::catalogue::decode_text(&b)).unwrap_or_default();
            let table = crate::catalogue::parse_global_ini(&ini, &wanted);
            crate::catalogue::localize(&mut actions, &table, &HashMap::new(), &HashMap::new());
            let mut c = Catalogue { modes: modes.into_iter().collect(), actions, ..Default::default() };
            c.reindex();
            std::fs::write(format!("{dir}/catalogue-{langue}.json"), pi_groups(&c)).unwrap();
            let snap = crate::telemetrie::tests::snapshot_reel();
            std::fs::write(format!("{dir}/telemetrie-{langue}.json"), crate::affichage::liste_pour_pi(Some(&snap)).to_string()).unwrap();
        }
    }

    #[test]
    fn titres_sur_plusieurs_lignes() {
        assert_eq!(wrap_title("Train d'atterrissage", 10, 3), "Train\nd'atterrissage");
        assert_eq!(wrap_title("Puissance des boucliers avant", 10, 2), "Puissance\ndes…");
    }
}
