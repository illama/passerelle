//! Noms de touches Star Citizen → codes physiques (scancodes DirectInput).
//!
//! Star Citizen nomme les touches selon leur position sur un clavier QWERTY :
//! « a » est la touche à droite de Tab, donc « Q » sur un clavier AZERTY.
//! On envoie des scancodes : la position physique est respectée quelle que
//! soit la disposition du clavier, et l'affichage utilise la disposition active.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    /// Code DirectInput : scancode, bit 0x80 = touche étendue (préfixe E0).
    pub dik: u8,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Key {
    pub fn scancode(self) -> u16 {
        (self.dik & 0x7F) as u16
    }
    pub fn extended(self) -> bool {
        self.dik & 0x80 != 0
    }
    /// Pause n'a pas de scancode simple : elle passe par son code virtuel.
    pub fn is_pause(self) -> bool {
        self.dik == DIK_PAUSE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Input {
    Keys { mods: Vec<Key>, keys: Vec<Key> },
    Mouse { mods: Vec<Key>, buttons: Vec<MouseButton> },
    /// Un cran de molette : +1 vers le haut, -1 vers le bas.
    Wheel { mods: Vec<Key>, delta: i32 },
}

impl Input {
    pub fn is_wheel(&self) -> bool {
        matches!(self, Input::Wheel { .. })
    }
}

const DIK_PAUSE: u8 = 0xC5;

const MODIFIERS: &[(&str, u8)] =
    &[("lshift", 0x2A), ("rshift", 0x36), ("lctrl", 0x1D), ("rctrl", 0x9D), ("lalt", 0x38), ("ralt", 0xB8)];

const KEYS: &[(&str, u8)] = &[
    ("escape", 0x01), ("1", 0x02), ("2", 0x03), ("3", 0x04), ("4", 0x05), ("5", 0x06), ("6", 0x07),
    ("7", 0x08), ("8", 0x09), ("9", 0x0A), ("0", 0x0B), ("minus", 0x0C), ("equals", 0x0D),
    ("backspace", 0x0E), ("tab", 0x0F), ("q", 0x10), ("w", 0x11), ("e", 0x12), ("r", 0x13),
    ("t", 0x14), ("y", 0x15), ("u", 0x16), ("i", 0x17), ("o", 0x18), ("p", 0x19),
    ("lbracket", 0x1A), ("rbracket", 0x1B), ("enter", 0x1C), ("a", 0x1E), ("s", 0x1F), ("d", 0x20),
    ("f", 0x21), ("g", 0x22), ("h", 0x23), ("j", 0x24), ("k", 0x25), ("l", 0x26),
    ("semicolon", 0x27), ("apostrophe", 0x28), ("grave", 0x29), ("backslash", 0x2B), ("z", 0x2C),
    ("x", 0x2D), ("c", 0x2E), ("v", 0x2F), ("b", 0x30), ("n", 0x31), ("m", 0x32), ("comma", 0x33),
    ("period", 0x34), ("slash", 0x35), ("np_multiply", 0x37), ("space", 0x39), ("capslock", 0x3A),
    ("f1", 0x3B), ("f2", 0x3C), ("f3", 0x3D), ("f4", 0x3E), ("f5", 0x3F), ("f6", 0x40),
    ("f7", 0x41), ("f8", 0x42), ("f9", 0x43), ("f10", 0x44), ("numlock", 0x45),
    ("scrolllock", 0x46), ("np_7", 0x47), ("np_8", 0x48), ("np_9", 0x49), ("np_subtract", 0x4A),
    ("np_4", 0x4B), ("np_5", 0x4C), ("np_6", 0x4D), ("np_add", 0x4E), ("np_1", 0x4F),
    ("np_2", 0x50), ("np_3", 0x51), ("np_0", 0x52), ("np_period", 0x53), ("oem_102", 0x56),
    ("f11", 0x57), ("f12", 0x58), ("f13", 0x64), ("f14", 0x65), ("f15", 0x66), ("colon", 0x92),
    ("underline", 0x93), ("np_enter", 0x9C), ("np_divide", 0xB5), ("print", 0xB7),
    ("pause", DIK_PAUSE), ("home", 0xC7), ("up", 0xC8), ("pgup", 0xC9), ("left", 0xCB),
    ("right", 0xCD), ("end", 0xCF), ("down", 0xD0), ("pgdn", 0xD1), ("insert", 0xD2),
    ("delete", 0xD3), ("lwin", 0xDB), ("rwin", 0xDC), ("apps", 0xDD),
];

fn lookup(table: &[(&str, u8)], token: &str) -> Option<Key> {
    table.iter().find(|(n, _)| *n == token).map(|&(_, dik)| Key { dik })
}

fn mouse_buttons(token: &str) -> Option<Vec<MouseButton>> {
    use MouseButton::*;
    Some(match token {
        "mouse1" | "lmb" => vec![Left],
        "mouse2" | "rmb" => vec![Right],
        "mouse3" | "mmb" => vec![Middle],
        "mouse4" => vec![X1],
        "mouse5" => vec![X2],
        "mouse1_2" => vec![Left, Right],
        _ => return None,
    })
}

/// Analyse une liaison (« lalt+n », « mwheel_up », « lctrl+mouse1 »…).
/// Renvoie `None` si un élément ne peut pas être simulé (axe, joystick, mouse6…).
pub fn parse(binding: &str) -> Option<Input> {
    let binding = binding.trim().to_ascii_lowercase();
    if binding.is_empty() {
        return None;
    }
    let mut mods = Vec::new();
    let mut keys = Vec::new();
    let mut buttons = Vec::new();
    let mut wheel = 0;
    for token in binding.split('+').map(str::trim).filter(|t| !t.is_empty()) {
        if let Some(k) = lookup(MODIFIERS, token) {
            mods.push(k);
        } else if let Some(b) = mouse_buttons(token) {
            buttons.extend(b);
        } else if token == "mwheel_up" {
            wheel = 1;
        } else if token == "mwheel_down" {
            wheel = -1;
        } else {
            let k = lookup(KEYS, token)?;
            keys.push(k);
        }
    }
    match (keys.is_empty(), buttons.is_empty(), wheel) {
        (true, true, 0) => {
            // Liaison faite uniquement de modificateurs : le dernier sert de touche.
            let last = mods.pop()?;
            Some(Input::Keys { mods, keys: vec![last] })
        }
        (false, true, 0) => Some(Input::Keys { mods, keys }),
        (true, false, 0) => Some(Input::Mouse { mods, buttons }),
        (true, true, d) => Some(Input::Wheel { mods, delta: d }),
        _ => None, // mélange touche + souris : non géré
    }
}

// ---------------------------------------------------------------------------
// Affichage
// ---------------------------------------------------------------------------

fn fixed_name(token: &str) -> Option<&'static str> {
    Some(match token {
        "lshift" => "Maj G",
        "rshift" => "Maj D",
        "lctrl" => "Ctrl G",
        "rctrl" => "Ctrl D",
        "lalt" => "Alt",
        "ralt" => "Alt Gr",
        "escape" => "Échap",
        "space" => "Espace",
        "enter" => "Entrée",
        "tab" => "Tab",
        "backspace" => "Retour arr.",
        "capslock" => "Verr. Maj",
        "numlock" => "Verr. Num",
        "scrolllock" => "Arrêt défil",
        "print" => "Impr. écran",
        "pause" => "Pause",
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        "home" => "Début",
        "end" => "Fin",
        "pgup" => "Page ↑",
        "pgdn" => "Page ↓",
        "insert" => "Inser",
        "delete" => "Suppr",
        "np_enter" => "Pavé Entrée",
        "np_add" => "Pavé +",
        "np_subtract" => "Pavé −",
        "np_multiply" => "Pavé ×",
        "np_divide" => "Pavé ÷",
        "np_period" => "Pavé .",
        "mouse1" | "lmb" => "Clic gauche",
        "mouse2" | "rmb" => "Clic droit",
        "mouse3" | "mmb" => "Clic molette",
        "mouse4" => "Souris 4",
        "mouse5" => "Souris 5",
        "mouse1_2" => "Clic G+D",
        "mwheel_up" => "Molette ↑",
        "mwheel_down" => "Molette ↓",
        "lwin" => "Win G",
        "rwin" => "Win D",
        "apps" => "Menu",
        _ => return None,
    })
}

fn token_display(token: &str) -> String {
    if let Some(n) = fixed_name(token) {
        return crate::i18n::t(n);
    }
    if let Some(n) = token.strip_prefix("np_") {
        return crate::i18n::t(&format!("Pavé {n}"));
    }
    if let Some(k) = lookup(KEYS, token)
        && let Some(c) = crate::input::layout_char(k)
    {
        return c;
    }
    // Disposition inconnue : caractères d'un clavier QWERTY.
    let qwerty = match token {
        "minus" => "-",
        "equals" => "=",
        "lbracket" => "[",
        "rbracket" => "]",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        "oem_102" => "<",
        _ => "",
    };
    if !qwerty.is_empty() {
        return qwerty.to_string();
    }
    token.to_uppercase()
}

/// Libellé lisible d'une liaison, selon la disposition du clavier actif.
pub fn display(binding: &str) -> String {
    ordered_tokens(binding).iter().map(|t| token_display(t)).collect::<Vec<_>>().join(" + ")
}

/// Éléments d'une liaison, modificateurs en tête (« u+lshift » → « lshift », « u »).
pub fn ordered_tokens(binding: &str) -> Vec<String> {
    let mut t: Vec<String> =
        binding.trim().to_ascii_lowercase().split('+').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    t.sort_by_key(|x| lookup(MODIFIERS, x).is_none());
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyse_les_liaisons() {
        assert_eq!(parse("n"), Some(Input::Keys { mods: vec![], keys: vec![Key { dik: 0x31 }] }));
        let Some(Input::Keys { mods, keys }) = parse("lalt+rctrl+up") else { panic!() };
        assert_eq!(mods, [Key { dik: 0x38 }, Key { dik: 0x9D }]);
        assert!(keys[0].extended());
        assert_eq!(keys[0].scancode(), 0x48);
        assert_eq!(parse("lshift"), Some(Input::Keys { mods: vec![], keys: vec![Key { dik: 0x2A }] }));
        assert_eq!(parse("mwheel_down"), Some(Input::Wheel { mods: vec![], delta: -1 }));
        assert_eq!(
            parse("lctrl+mouse1_2"),
            Some(Input::Mouse { mods: vec![Key { dik: 0x1D }], buttons: vec![MouseButton::Left, MouseButton::Right] })
        );
        assert_eq!(parse("maxis_x"), None);
        assert_eq!(parse("mouse7"), None);
        assert_eq!(parse("button12"), None);
        assert_eq!(parse(" "), None);
    }

    #[test]
    fn affichage() {
        assert_eq!(display("lalt+np_7"), "Alt + Pavé 7");
        assert_eq!(display("mwheel_up"), "Molette ↑");
        assert_eq!(display("u+lshift"), "Maj G + U");
    }
}
