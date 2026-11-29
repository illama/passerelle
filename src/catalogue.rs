//! Catalogue des fonctions du jeu : profil par défaut + surcharges du joueur
//! + traduction des libellés.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::xml::Element;

/// À incrémenter quand la forme du cache change.
pub const SCHEMA: u32 = 2;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Mode {
    pub on_press: bool,
    pub on_hold: bool,
    pub on_release: bool,
    pub retriggerable: bool,
    pub multi_tap: u8,
    pub multi_tap_block: bool,
    /// Durée d'appui avant déclenchement (s), négative si absente.
    pub press_threshold: f32,
    /// Durée maximale pour qu'un relâchement compte (s), négative si absente.
    pub release_threshold: f32,
    pub release_delay: f32,
}

impl Mode {
    fn from_element(e: &Element) -> Self {
        let b = |k| e.attr(k) == Some("1");
        let f = |k, d| e.attr(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        Self {
            on_press: b("onPress"),
            on_hold: b("onHold"),
            on_release: b("onRelease"),
            retriggerable: b("retriggerable"),
            multi_tap: e.attr("multiTap").and_then(|v| v.parse().ok()).unwrap_or(1),
            multi_tap_block: e.attr("multiTapBlock") != Some("0"),
            press_threshold: f("pressTriggerThreshold", -1.0),
            release_threshold: f("releaseTriggerThreshold", -1.0),
            release_delay: f("releaseTriggerDelay", 0.0),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Action {
    /// Identifiant stable : `carte/action`.
    pub id: String,
    pub name: String,
    pub map: String,
    pub label: String,
    pub description: String,
    pub category: String,
    pub group: String,
    pub mode: String,
    pub toggle: bool,
    /// Libellés des états (ex. « Déployer » / « Rentrer ») pour les bascules.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<String>,
    pub keyboard: Option<String>,
    pub mouse: Option<String>,
    pub joystick: Option<String>,
    pub gamepad: Option<String>,
}

impl Action {
    /// Touche réellement envoyable : clavier en priorité, sinon bouton/molette souris.
    pub fn playable_binding(&self) -> Option<&str> {
        if let Some(k) = self.keyboard.as_deref() {
            return Some(k);
        }
        self.mouse.as_deref().filter(|m| crate::keys::parse(m).is_some())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalogue {
    pub schema: u32,
    /// Empreinte des fichiers sources : le cache est rejeté si elle change.
    pub signature: String,
    pub channel: String,
    pub version: String,
    pub language: String,
    pub modes: HashMap<String, Mode>,
    pub actions: Vec<Action>,
    #[serde(skip)]
    pub(crate) index: HashMap<String, usize>,
}

impl Catalogue {
    pub fn reindex(&mut self) {
        self.index = self.actions.iter().enumerate().map(|(i, a)| (a.id.to_ascii_lowercase(), i)).collect();
    }

    pub fn get(&self, id: &str) -> Option<&Action> {
        self.index.get(&id.to_ascii_lowercase()).map(|&i| &self.actions[i])
    }

    pub fn mode_of(&self, action: &Action) -> Mode {
        self.modes.get(&action.mode).cloned().unwrap_or(Mode { on_press: true, multi_tap: 1, ..Default::default() })
    }
}

// ---------------------------------------------------------------------------
// Profil par défaut
// ---------------------------------------------------------------------------

fn clean_binding(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim).filter(|v| !v.is_empty()).map(str::to_ascii_lowercase)
}

/// Les liaisons sont parfois en attribut, parfois en sous-nœud
/// (`<keyboard><inputdata input="enter"/></keyboard>`).
fn nested_binding(action: &Element, device: &str) -> Option<String> {
    action.children_named(device).find_map(|d| {
        clean_binding(d.attr("input")).or_else(|| d.children_named("inputdata").find_map(|i| clean_binding(i.attr("input"))))
    })
}

fn is_mouse_token(t: &str) -> bool {
    t.starts_with("mouse") || t.starts_with("mwheel") || t.starts_with("maxis")
}

/// Liaison qui relève de la souris (bouton, molette ou axe, avec ou sans modificateur).
/// Le jeu en range parfois dans le champ clavier.
fn is_mouse_only(binding: &str) -> bool {
    binding.split('+').map(str::trim).any(is_mouse_token)
}

/// Range une liaison clavier qui est en fait un bouton/molette souris.
fn normalize_slots(keyboard: &mut Option<String>, mouse: &mut Option<String>) {
    if keyboard.as_deref().is_some_and(|k| k.starts_with("hmd_")) {
        *keyboard = None;
    }
    if keyboard.as_deref().is_some_and(is_mouse_only) {
        *mouse = keyboard.take();
    }
}

fn infer_mode(e: &Element, modes: &[(String, Mode)]) -> String {
    let probe = Mode::from_element(e);
    let (p, h, r, t) = (probe.on_press, probe.on_hold, probe.on_release, probe.retriggerable);
    for (name, m) in modes {
        // Appui + relâchement sans maintien = comportement « maintenu », pas un simple appui.
        if p && r && !h && (name.contains("press") || name.contains("tap")) {
            continue;
        }
        if m.on_press == p && m.on_hold == h && m.on_release == r && m.retriggerable == t {
            return name.clone();
        }
    }
    match (p, h, r) {
        (_, true, _) => "hold",
        (true, false, true) if t => "hold",
        (true, false, true) => "hold_no_retrigger",
        (false, false, true) => "tap",
        _ => "press",
    }
    .to_string()
}

/// Construit la liste brute des actions (libellés encore en clés `@ui_…`).
pub fn parse_profile(root: &Element) -> (Vec<(String, Mode)>, Vec<Action>) {
    let mut modes = Vec::new();
    root.walk(&mut |e| {
        if e.is("ActivationMode")
            && let Some(name) = e.attr_ne("name")
        {
            modes.push((name.to_string(), Mode::from_element(e)));
        }
    });

    let mut actions = Vec::new();
    let mut seen = HashSet::new();
    for map in root.children_named("actionmap") {
        let map_name = map.attr("name").unwrap_or_default();
        if map_name.eq_ignore_ascii_case("debug") {
            continue;
        }
        let group = map.attr_ne("UILabel").unwrap_or(map_name).to_string();
        let category = map.attr_ne("UICategory").unwrap_or(&group).to_string();

        for a in map.children_named("action") {
            let Some(name) = a.attr_ne("name") else { continue };
            let Some(label) = a.attr_ne("UILabel") else { continue };
            if name.to_ascii_lowercase().contains("debug") {
                continue;
            }
            let id = format!("{map_name}/{name}");
            if !seen.insert(id.to_ascii_lowercase()) {
                continue;
            }
            let mode = match a.attr_ne("activationMode") {
                Some(m) => m.to_string(),
                None => infer_mode(a, &modes),
            };
            let mut keyboard = clean_binding(a.attr("keyboard")).or_else(|| nested_binding(a, "keyboard"));
            let mut mouse = clean_binding(a.attr("mouse")).or_else(|| nested_binding(a, "mouse"));
            normalize_slots(&mut keyboard, &mut mouse);

            let states: Vec<String> = a
                .children_named("states")
                .flat_map(|s| s.children_named("state"))
                .filter_map(|s| s.attr_ne("UILabel").map(str::to_string))
                .collect();
            let description = a.attr("UIDescription").unwrap_or_default().to_string();
            let lower = |s: &str| s.to_ascii_lowercase().contains("toggle");
            let toggle = !states.is_empty()
                || lower(name)
                || lower(label)
                || matches!(mode.as_str(), "hold_toggle" | "smart_toggle");

            actions.push(Action {
                id,
                name: name.to_string(),
                map: map_name.to_string(),
                label: label.to_string(),
                description,
                category: category.clone(),
                group: group.clone(),
                mode,
                toggle,
                states,
                keyboard,
                mouse,
                joystick: clean_binding(a.attr("joystick")).or_else(|| nested_binding(a, "joystick")),
                gamepad: clean_binding(a.attr("gamepad")).or_else(|| nested_binding(a, "gamepad")),
            });
        }
    }
    (modes, actions)
}

// ---------------------------------------------------------------------------
// Surcharges du joueur (actionmaps.xml)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct Rebind {
    pub map: String,
    pub action: String,
    pub device: char, // 'k' clavier, 'm' souris, 'j' joystick, 'g' manette
    /// `None` = liaison retirée par le joueur.
    pub input: Option<String>,
    pub mode: Option<String>,
}

pub fn parse_user_rebinds(root: &Element) -> Vec<Rebind> {
    // Plusieurs profils possibles : on prend « default », sinon le premier.
    let profiles: Vec<&Element> = root.children_named("ActionProfiles").collect();
    let profile = profiles
        .iter()
        .copied()
        .find(|p| p.attr("profileName").is_none_or(|n| n.eq_ignore_ascii_case("default")))
        .or(profiles.first().copied())
        .unwrap_or(root);

    let mut out = Vec::new();
    for map in profile.children_named("actionmap") {
        let map_name = map.attr("name").unwrap_or_default();
        for a in map.children_named("action") {
            let Some(name) = a.attr_ne("name") else { continue };
            for r in a.children_named("rebind") {
                // Valeur brute (non rognée) : « kb1_ » signifie « non assigné ».
                let raw = r.attrs.iter().find(|(k, _)| k.eq_ignore_ascii_case("input")).map(|(_, v)| v.as_str());
                let Some(raw) = raw else { continue };
                let Some((prefix, rest)) = raw.split_once('_') else { continue };
                let device = match prefix.get(..2).map(str::to_ascii_lowercase).as_deref() {
                    Some("kb") => 'k',
                    Some("mo") => 'm',
                    Some("js") => 'j',
                    Some("gp") => 'g',
                    _ => continue,
                };
                out.push(Rebind {
                    map: map_name.to_string(),
                    action: name.to_string(),
                    device,
                    input: clean_binding(Some(rest)),
                    mode: r.attr_ne("activationMode").map(str::to_string),
                });
            }
        }
    }
    out
}

pub fn apply_rebinds(actions: &mut [Action], rebinds: &[Rebind]) {
    let mut by_id: HashMap<String, usize> = HashMap::new();
    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, a) in actions.iter().enumerate() {
        by_id.insert(a.id.to_ascii_lowercase(), i);
        by_name.entry(a.name.to_ascii_lowercase()).or_default().push(i);
    }
    for r in rebinds {
        let id = format!("{}/{}", r.map, r.action).to_ascii_lowercase();
        let targets: Vec<usize> = match by_id.get(&id) {
            Some(&i) => vec![i],
            // Carte renommée ou absente : on applique à toutes les actions du même nom.
            None => by_name.get(&r.action.to_ascii_lowercase()).cloned().unwrap_or_default(),
        };
        for i in targets {
            let a = &mut actions[i];
            match r.device {
                'k' => match r.input.as_deref() {
                    Some(v) if is_mouse_only(v) => {
                        a.mouse = Some(v.to_string());
                        a.keyboard = None;
                    }
                    v => a.keyboard = v.map(str::to_string),
                },
                'm' => a.mouse = r.input.clone(),
                'j' => a.joystick = r.input.clone(),
                _ => a.gamepad = r.input.clone(),
            }
            if let Some(m) = &r.mode {
                a.mode = m.clone();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Traduction (global.ini)
// ---------------------------------------------------------------------------

/// Ne garde que les clés utiles (le fichier complet fait plusieurs dizaines de Mo).
pub fn parse_global_ini(text: &str, wanted: &HashSet<String>) -> HashMap<String, String> {
    let mut out = HashMap::with_capacity(wanted.len());
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        // Certaines clés portent un suffixe : « ui_x,P=… ».
        let key = key.trim().trim_start_matches('\u{feff}');
        let key = key.split(',').next().unwrap_or(key).to_ascii_lowercase();
        if wanted.contains(&key) {
            out.insert(key, value.trim().replace("\\n", " "));
        }
    }
    out
}

fn loc_key(s: &str) -> Option<String> {
    s.strip_prefix('@').map(str::to_ascii_lowercase)
}

/// Clés `@…` référencées par les actions.
pub fn wanted_keys(actions: &[Action]) -> HashSet<String> {
    let mut set = HashSet::new();
    for a in actions {
        for s in [&a.label, &a.description, &a.category, &a.group].into_iter().chain(&a.states) {
            if let Some(k) = loc_key(s) {
                set.insert(k);
            }
        }
    }
    set
}

/// « v_toggle_landing_system » → « Toggle landing system » (dernier recours).
fn humanize(name: &str) -> String {
    let words: Vec<&str> = name.split('_').filter(|w| !w.is_empty()).collect();
    let words = match words.first() {
        Some(&"v" | &"pc" | &"ui") if words.len() > 1 => &words[1..],
        _ => &words[..],
    };
    let mut s = words.join(" ");
    if let Some(first) = s.get(..1) {
        s = first.to_uppercase() + &s[1..];
    }
    s
}

/// Texte anglais (minuscules) → traduction, pour les clés présentes dans les
/// deux fichiers (référence anglaise et traduction de la même source).
pub fn table_par_texte(reference: &str, traduction: &str) -> HashMap<String, String> {
    let lire = |t: &str| -> HashMap<String, String> {
        t.lines()
            .filter_map(|l| {
                let (k, v) = l.split_once('=')?;
                let k = k.trim().trim_start_matches('\u{feff}');
                let k = k.split(',').next().unwrap_or(k).to_ascii_lowercase();
                (k.starts_with("ui_") && !v.trim().is_empty()).then(|| (k, v.trim().replace("\\n", " ")))
            })
            .collect()
    };
    let (en, tr) = (lire(reference), lire(traduction));
    en.into_iter()
        .filter_map(|(k, v)| {
            let t = tr.get(&k)?;
            (t != &v).then(|| (v.to_lowercase(), t.clone()))
        })
        .collect()
}

pub fn localize(
    actions: &mut [Action],
    primary: &HashMap<String, String>,
    fallback: &HashMap<String, String>,
    par_texte: &HashMap<String, String>,
) {
    let tr = |s: &str| -> Option<String> {
        let k = loc_key(s)?;
        if let Some(v) = primary.get(&k).filter(|v| !v.is_empty()) {
            return Some(v.clone());
        }
        let anglais = fallback.get(&k).filter(|v| !v.is_empty())?;
        Some(par_texte.get(&anglais.to_lowercase()).cloned().unwrap_or_else(|| anglais.clone()))
    };
    for a in actions {
        a.label = tr(&a.label).unwrap_or_else(|| humanize(&a.name));
        a.description = tr(&a.description).unwrap_or_else(|| if a.description.starts_with('@') { String::new() } else { a.description.clone() });
        a.group = tr(&a.group).unwrap_or_else(|| humanize(&a.map));
        a.category = tr(&a.category).unwrap_or_else(|| a.group.clone());
        for s in &mut a.states {
            *s = tr(s).unwrap_or_else(|| s.trim_start_matches('@').to_string());
        }
    }
}

/// Langue choisie dans user.cfg (`g_language = french_(france)`).
pub fn language_from_user_cfg(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let l = l.trim();
        if l.starts_with("--") || l.starts_with("//") || l.starts_with(';') {
            return None;
        }
        let (k, v) = l.split_once('=')?;
        k.trim().eq_ignore_ascii_case("g_language").then(|| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty())
    })
}

/// Décode un fichier texte en tolérant l'UTF-16 et le BOM UTF-8.
pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u);
    }
    String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse_text;

    const PROFILE: &str = r#"<profile>
      <ActivationModes>
        <ActivationMode name="tap" onPress="0" onHold="0" onRelease="1" releaseTriggerThreshold="0.25" retriggerable="0"/>
        <ActivationMode name="press" onPress="1" onHold="0" onRelease="0" retriggerable="0"/>
        <ActivationMode name="hold" onPress="1" onHold="0" onRelease="1" retriggerable="1"/>
      </ActivationModes>
      <actionmap name="spaceship_general" UILabel="@ui_CG" UICategory="@ui_CC">
        <action name="v_toggle_landing_system" activationMode="tap" keyboard="n" joystick="button12" UILabel="@ui_Gear">
          <states><state name="r" UILabel="@ui_Deploy"/><state name="d" UILabel="@ui_Retract"/></states>
        </action>
        <action name="v_boost" onPress="1" onRelease="1" retriggerable="1" keyboard=" lshift " UILabel="@ui_Boost"/>
        <action name="v_chat" UILabel="@ui_Chat"><keyboard><inputdata input="enter"/></keyboard></action>
        <action name="v_zoom" onPress="1" keyboard="mwheel_up" UILabel="@ui_Zoom"/>
        <action name="v_hidden" keyboard="x"/>
        <action name="v_debug_thing" keyboard="y" UILabel="@ui_D"/>
      </actionmap>
      <actionmap name="debug"><action name="z" keyboard="z" UILabel="@ui_Z"/></actionmap>
    </profile>"#;

    #[test]
    fn lit_le_profil() {
        let (modes, actions) = parse_profile(&parse_text(PROFILE).unwrap());
        assert_eq!(modes.len(), 3);
        let ids: Vec<&str> = actions.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(
            ids,
            ["spaceship_general/v_toggle_landing_system", "spaceship_general/v_boost", "spaceship_general/v_chat", "spaceship_general/v_zoom"]
        );
        let gear = &actions[0];
        assert!(gear.toggle);
        assert_eq!(gear.states, ["@ui_Deploy", "@ui_Retract"]);
        assert_eq!(actions[1].mode, "hold");
        assert_eq!(actions[1].keyboard.as_deref(), Some("lshift"));
        assert_eq!(actions[2].keyboard.as_deref(), Some("enter"));
        assert_eq!(actions[3].mouse.as_deref(), Some("mwheel_up"));
        assert!(actions[3].keyboard.is_none());
    }

    #[test]
    fn surcharges_du_joueur() {
        let (_, mut actions) = parse_profile(&parse_text(PROFILE).unwrap());
        let user = parse_text(
            r#"<ActionMaps><ActionProfiles profileName="default">
              <actionmap name="spaceship_general">
                <action name="v_toggle_landing_system"><rebind input="kb1_lalt+g" activationMode="press"/></action>
                <action name="v_boost"><rebind input="kb1_ "/></action>
                <action name="v_chat"><rebind input="kb1_mouse4"/></action>
              </actionmap></ActionProfiles></ActionMaps>"#,
        )
        .unwrap();
        let rebinds = parse_user_rebinds(&user);
        assert_eq!(rebinds.len(), 3);
        apply_rebinds(&mut actions, &rebinds);
        assert_eq!(actions[0].keyboard.as_deref(), Some("lalt+g"));
        assert_eq!(actions[0].mode, "press");
        assert!(actions[1].keyboard.is_none(), "liaison retirée");
        assert_eq!(actions[2].mouse.as_deref(), Some("mouse4"));
        assert!(actions[2].keyboard.is_none());
    }

    #[test]
    fn traduction() {
        let (_, mut actions) = parse_profile(&parse_text(PROFILE).unwrap());
        let wanted = wanted_keys(&actions);
        let fr = parse_global_ini("ui_gear,P=Train d'atterrissage\nui_deploy=Déployer\nautre=x\n", &wanted);
        let en = parse_global_ini("ui_gear=Landing gear\nui_boost=Boost\nui_cc=Spaceflight\n", &wanted);
        assert!(!fr.contains_key("autre"));
        localize(&mut actions, &fr, &en, &HashMap::new());
        assert_eq!(actions[0].label, "Train d'atterrissage");
        assert_eq!(actions[0].states[0], "Déployer");
        assert_eq!(actions[1].label, "Boost");
        assert_eq!(actions[1].category, "Spaceflight");
        assert_eq!(actions[2].label, "Chat"); // clé absente : nom humanisé
    }

    #[test]
    fn traduction_par_le_texte_anglais() {
        // Clé du jeu (« ui_CIIndustrialModeCycle ») absente de la traduction, qui
        // connaît le même texte sous une autre clé (« ui_CIIndustrialMode »).
        let (_, mut actions) = parse_profile(&parse_text(PROFILE).unwrap());
        actions[0].label = "@ui_CIIndustrialModeCycle".into();
        let wanted = wanted_keys(&actions);
        let en = parse_global_ini("ui_CIIndustrialModeCycle=Cycle Industrial Operator Modes\n", &wanted);
        let table = table_par_texte(
            "ui_CIIndustrialMode,P=Cycle Industrial Operator Modes\nui_x=Same\n",
            "ui_CIIndustrialMode,P=Changer mode opérateur industriel\nui_x=Same\n",
        );
        assert_eq!(table.len(), 1, "les textes identiques ne servent à rien");
        localize(&mut actions, &HashMap::new(), &en, &table);
        assert_eq!(actions[0].label, "Changer mode opérateur industriel");
    }

    #[test]
    fn langue_user_cfg() {
        assert_eq!(language_from_user_cfg("r_x=1\n-- g_language=german\ng_language = french_(france)\n").as_deref(), Some("french_(france)"));
        assert_eq!(language_from_user_cfg("r_x=1"), None);
    }

    /// Profil 4.10.2 réel, si présent (voir PASSERELLE_PROFIL).
    #[test]
    fn profil_reel_si_disponible() {
        let Ok(path) = std::env::var("PASSERELLE_PROFIL") else { return };
        let root = crate::xml::parse_any(&std::fs::read(path).unwrap()).unwrap();
        let (modes, actions) = parse_profile(&root);
        assert!(modes.len() >= 18, "{} modes", modes.len());
        assert!(actions.len() > 500, "{} actions", actions.len());
        let gear = actions.iter().find(|a| a.name == "v_toggle_landing_system").unwrap();
        assert_eq!(gear.keyboard.as_deref(), Some("n"));
        let unknown: HashSet<&str> = actions
            .iter()
            .filter_map(|a| a.keyboard.as_deref())
            .filter(|k| crate::keys::parse(k).is_none())
            .collect();
        assert!(unknown.is_empty(), "touches non reconnues : {unknown:?}");
        // Même résultat en passant par le format binaire.
        let bin = crate::cryxml::tests::encode(&root);
        let (_, again) = parse_profile(&crate::xml::parse_any(&bin).unwrap());
        assert_eq!(again, actions);
    }
}

/// Liste texte de toutes les fonctions (générée à la demande, pas livrée).
/// `PASSERELLE_PROFIL=… PASSERELLE_INI_FR=… PASSERELLE_INI_EN=… PASSERELLE_LISTE=sortie.txt cargo test export_liste`
#[cfg(test)]
mod export {
    use super::*;
    use std::fmt::Write as _;

    /// Touche telle qu'imprimée sur un clavier AZERTY français.
    fn azerty(token: &str) -> String {
        let t = match token {
            "a" => "Q",
            "q" => "A",
            "w" => "Z",
            "z" => "W",
            "m" => ",",
            "semicolon" => "M",
            "comma" => ";",
            "period" => ":",
            "slash" => "!",
            "lbracket" => "^",
            "rbracket" => "$",
            "apostrophe" => "ù",
            "grave" => "²",
            "minus" => ")",
            "equals" => "=",
            "backslash" => "*",
            "oem_102" => "<",
            _ => "",
        };
        if !t.is_empty() {
            return t.to_string();
        }
        crate::keys::display(token)
    }

    fn touche(b: &str) -> String {
        crate::keys::ordered_tokens(b).iter().map(|t| azerty(t)).collect::<Vec<_>>().join(" + ")
    }

    fn mode_fr(m: &str) -> &str {
        match m {
            "press" | "press_quicker" => "appui",
            "tap" => "appui bref",
            "tap_quicker" => "appui très bref",
            "double_tap" | "double_tap_nonblocking" => "double appui",
            "delayed_press" => "appui long 0,25 s",
            "delayed_press_quicker" => "appui long 0,15 s",
            "delayed_press_medium" => "appui long 0,5 s",
            "delayed_press_long" => "appui long 1,5 s",
            "hold" | "hold_no_retrigger" | "all" => "maintenu",
            "delayed_hold" => "maintenu après 0,25 s",
            "delayed_hold_long" => "maintenu après 1,5 s",
            "delayed_hold_no_retrigger" => "maintenu après 0,15 s",
            "hold_toggle" => "bascule appui/relâchement",
            "smart_toggle" => "bascule intelligente",
            other => other,
        }
    }

    fn largeur(s: &str) -> usize {
        s.chars().count()
    }

    #[test]
    fn export_liste() {
        let (Ok(profil), Ok(sortie)) = (std::env::var("PASSERELLE_PROFIL"), std::env::var("PASSERELLE_LISTE")) else { return };
        let root = crate::xml::parse_any(&std::fs::read(profil).unwrap()).unwrap();
        let (_, mut actions) = parse_profile(&root);
        let wanted = wanted_keys(&actions);
        let lire = |var: &str| {
            std::env::var(var).ok().and_then(|p| std::fs::read(p).ok()).map(|b| parse_global_ini(&decode_text(&b), &wanted)).unwrap_or_default()
        };
        let (fr, en) = (lire("PASSERELLE_INI_FR"), lire("PASSERELLE_INI_EN"));
        localize(&mut actions, &fr, &en, &HashMap::new());
        for a in &mut actions {
            for s in [&mut a.label, &mut a.description, &mut a.group, &mut a.category] {
                *s = s.replace("\\n", " ").replace("  ", " ");
            }
        }

        let jouables = actions.iter().filter(|a| a.playable_binding().is_some()).count();
        let bascules = actions.iter().filter(|a| a.toggle).count();
        let mut o = String::new();
        let _ = writeln!(o, "PASSERELLE — FONCTIONS DE STAR CITIZEN DISPONIBLES SUR LE STREAM DECK");
        let _ = writeln!(o, "========================================================================");
        let _ = writeln!(o);
        let _ = writeln!(o, "{} fonctions ({} avec une touche clavier ou souris par défaut, {} bascules).", actions.len(), jouables, bascules);
        let _ = writeln!(o, "Libellés : traduction française de la communauté (Circuspes), sinon anglais.");
        let _ = writeln!(o, "Touches : raccourcis PAR DÉFAUT du jeu, écrits comme sur un clavier AZERTY.");
        let _ = writeln!(o, "Si vous avez changé vos touches en jeu, Passerelle utilise les vôtres.");
        let _ = writeln!(o, "« aucune touche » : assignez-en une dans le jeu pour l'utiliser depuis le Stream Deck.");
        let _ = writeln!(o, "Entre crochets : le rythme que Passerelle reproduit. [B] = utilisable avec l'action Bascule.");
        let _ = writeln!(o);

        let mut groupes: Vec<(String, Vec<&Action>)> = Vec::new();
        for a in &actions {
            let titre = if a.category == a.group { a.group.clone() } else { format!("{} › {}", a.category, a.group) };
            match groupes.iter_mut().find(|(t, _)| *t == titre) {
                Some((_, v)) => v.push(a),
                None => groupes.push((titre, vec![a])),
            }
        }
        let col = actions.iter().map(|a| largeur(&a.label)).max().unwrap_or(40).min(58) + 2;
        for (titre, liste) in &groupes {
            let _ = writeln!(o, "\n■ {}  ({} fonctions)", titre.to_uppercase(), liste.len());
            let _ = writeln!(o, "{}", "─".repeat(78));
            for a in liste {
                let k = match a.playable_binding() {
                    Some(b) => touche(b),
                    None => "aucune touche".into(),
                };
                let pad = col.saturating_sub(largeur(&a.label)).max(2);
                let _ = writeln!(
                    o,
                    "  {}{}{:<24} [{}]{}",
                    a.label,
                    " ".repeat(pad),
                    k,
                    mode_fr(&a.mode),
                    if a.toggle { " [B]" } else { "" }
                );
            }
        }

        let _ = writeln!(o, "\n\n========================================================================");
        let _ = writeln!(o, "TÉLÉMÉTRIE — VALEURS AFFICHABLES (action « Télémétrie », jeu 4.10.3+)");
        let _ = writeln!(o, "========================================================================");
        let mut groupe = "";
        for c in crate::affichage::CHAMPS {
            if c.groupe != groupe {
                groupe = c.groupe;
                let _ = writeln!(o, "\n■ {}", groupe.to_uppercase());
            }
            let _ = writeln!(o, "  {}", c.libelle);
        }
        let _ = writeln!(o, "\nToute autre valeur envoyée par le jeu apparaît aussi dans la liste de l'action.");
        std::fs::write(sortie, o.replace('\n', "\r\n").into_bytes()).unwrap();
    }
}
