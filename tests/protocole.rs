//! Lance le vrai exécutable face à un faux logiciel Stream Deck.

use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

/// Archive ZIP64 au format P4K, entrées stockées (suffisant ici).
fn p4k(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cd = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u64;
        out.extend_from_slice(&0x1403_4b50u32.to_le_bytes());
        out.extend_from_slice(&[0u8; 22]);
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        let mut extra = Vec::new();
        extra.extend_from_slice(&1u16.to_le_bytes());
        extra.extend_from_slice(&24u16.to_le_bytes());
        for v in [data.len() as u64, data.len() as u64, offset] {
            extra.extend_from_slice(&v.to_le_bytes());
        }
        extra.resize(170, 0);
        cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        cd.extend_from_slice(&[0u8; 16]);
        cd.extend_from_slice(&u32::MAX.to_le_bytes());
        cd.extend_from_slice(&u32::MAX.to_le_bytes());
        cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
        cd.extend_from_slice(&(extra.len() as u16).to_le_bytes());
        cd.extend_from_slice(&[0u8; 10]);
        cd.extend_from_slice(&u32::MAX.to_le_bytes());
        cd.extend_from_slice(name.as_bytes());
        cd.extend_from_slice(&extra);
    }
    let cd_offset = out.len() as u64;
    out.extend_from_slice(&cd);
    let z64 = out.len() as u64;
    let n = files.len() as u64;
    out.extend_from_slice(&0x0606_4b50u32.to_le_bytes());
    out.extend_from_slice(&44u64.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);
    for v in [n, n, cd.len() as u64, cd_offset] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&0x0706_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&z64.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&[0xFF; 4]);
    out.extend_from_slice(&[0xFF; 8]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

const PROFILE: &str = r#"<profile><ActivationModes>
  <ActivationMode name="tap" onPress="0" onHold="0" onRelease="1" releaseTriggerThreshold="0.25"/>
  <ActivationMode name="press" onPress="1" onHold="0" onRelease="0"/></ActivationModes>
  <actionmap name="spaceship_movement" UILabel="@ui_CGMove" UICategory="@ui_CCFlight">
    <action name="v_toggle_landing_system" activationMode="tap" keyboard="n" UILabel="@ui_Gear">
      <states><state name="r" UILabel="@ui_Deploy"/><state name="d" UILabel="@ui_Retract"/></states>
    </action>
    <action name="v_view_zoom_in" onPress="1" onHold="1" mouse="mwheel_up" UILabel="@ui_ZoomIn"/>
    <action name="v_view_zoom_out" onPress="1" onHold="1" mouse="mwheel_down" UILabel="@ui_ZoomOut"/>
  </actionmap></profile>"#;

const INI: &str = "ui_Gear=Train d'atterrissage\nui_Deploy=Déployer\nui_Retract=Rentrer\nui_ZoomIn=Zoom avant\nui_ZoomOut=Zoom arrière\nui_CGMove=Mouvement\nui_CCFlight=Vol\n";

struct Deck {
    ws: WebSocket<std::net::TcpStream>,
}

impl Deck {
    fn send(&mut self, v: Value) {
        self.ws.send(Message::text(v.to_string())).unwrap();
    }
    /// Attend un message qui satisfait `pred` (5 s max).
    fn expect(&mut self, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            match self.ws.read() {
                Ok(Message::Text(t)) => {
                    let v: Value = serde_json::from_str(t.as_str()).unwrap();
                    if pred(&v) {
                        return v;
                    }
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => panic!("{what} : connexion perdue ({e})"),
            }
        }
        panic!("{what} : rien reçu");
    }
}

/// Fausse installation dans « Program Files (x86) » (non détectée sous Linux).
fn installation(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("passerelle-{tag}-{}", std::process::id()));
    let live = root.join("Program Files (x86)").join("Roberts Space Industries").join("StarCitizen").join("LIVE");
    std::fs::create_dir_all(&live).unwrap();
    std::fs::write(
        live.join("Data.p4k"),
        p4k(&[
            ("Data\\Libs\\Config\\defaultProfile.xml", PROFILE.as_bytes()),
            ("Data\\Localization\\english\\global.ini", INI.as_bytes()),
        ]),
    )
    .unwrap();
    (root, live)
}

fn lancer(appdata: &std::path::Path) -> (std::process::Child, Deck) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let child = Command::new(env!("CARGO_BIN_EXE_passerelle"))
        .args(["-port", &port.to_string(), "-pluginUUID", "TEST", "-registerEvent", "registerPlugin", "-info", "{}"])
        .env("APPDATA", appdata)
        .env("PASSERELLE_HORS_LIGNE", "1")
        .env("LOCALAPPDATA", appdata)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let (stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    (child, Deck { ws: tungstenite::accept(stream).unwrap() })
}

/// Jeu introuvable : on choisit Data.p4k depuis la page d'une simple touche.
#[test]
fn choix_du_data_p4k_depuis_une_page() {
    let (root, live) = installation("choix");
    let appdata = root.join("appdata");
    std::fs::create_dir_all(&appdata).unwrap();
    let (mut child, mut deck) = lancer(&appdata);
    deck.expect("enregistrement", |v| v["event"] == "registerPlugin");
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.fonction", "context": "F1",
        "payload": {"controller": "Keypad", "settings": {"fonction": "spaceship_movement/v_toggle_landing_system"}}}));
    deck.send(json!({"event": "sendToPlugin", "context": "F1", "payload": {"event": "pret"}}));
    let st = deck.expect("statut en erreur", |v| v["payload"]["statut"]["etat"] == "erreur");
    assert!(st["payload"]["statut"]["message"].as_str().unwrap().contains("Data.p4k"));

    deck.send(json!({"event": "sendToPlugin", "context": "F1",
        "payload": {"event": "chemin", "chemin": live.join("Data.p4k")}}));
    deck.expect("titre une fois le jeu lu", |v| v["event"] == "setTitle" && v["payload"]["title"] == "Train\nd'atterrissage");
    let cfg = std::fs::read_to_string(appdata.join("Passerelle").join("config.json")).unwrap();
    assert!(cfg.contains("LIVE") && cfg.contains("Program Files (x86)"), "{cfg}");
    deck.ws.close(None).ok();
    let _ = child.wait();
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn dialogue_avec_le_stream_deck() {
    let root = std::env::temp_dir().join(format!("passerelle-proto-{}", std::process::id()));
    let live = root.join("StarCitizen").join("LIVE");
    std::fs::create_dir_all(&live).unwrap();
    std::fs::write(
        live.join("Data.p4k"),
        p4k(&[
            ("Data\\Libs\\Config\\defaultProfile.xml", PROFILE.as_bytes()),
            ("Data\\Localization\\english\\global.ini", INI.as_bytes()),
        ]),
    )
    .unwrap();
    let appdata = root.join("appdata");
    std::fs::create_dir_all(appdata.join("Passerelle")).unwrap();
    std::fs::write(
        appdata.join("Passerelle").join("config.json"),
        json!({"chemins": [["LIVE", live.join("Data.p4k")]]}).to_string(),
    )
    .unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_passerelle"))
        .args(["-port", &port.to_string(), "-pluginUUID", "TEST", "-registerEvent", "registerPlugin", "-info", "{}"])
        .env("APPDATA", &appdata)
        .env("PASSERELLE_HORS_LIGNE", "1")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();

    let (stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    let mut deck = Deck { ws: tungstenite::accept(stream).unwrap() };

    let reg = deck.expect("enregistrement", |v| v["event"] == "registerPlugin");
    assert_eq!(reg["uuid"], "TEST");

    // Touche « Bascule » : titre = état traduit, une fois le jeu lu.
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.bascule", "context": "B1",
        "payload": {"controller": "Keypad", "settings": {"fonction": "spaceship_movement/v_toggle_landing_system"}}}));
    deck.expect("titre de la bascule", |v| v["event"] == "setTitle" && v["context"] == "B1" && v["payload"]["title"] == "Déployer");

    // Appui court : l'état passe à 1 et le titre devient « Rentrer ».
    deck.send(json!({"event": "keyDown", "context": "B1", "payload": {}}));
    deck.send(json!({"event": "keyUp", "context": "B1", "payload": {}}));
    deck.expect("état 1", |v| v["event"] == "setState" && v["context"] == "B1" && v["payload"]["state"] == 1);
    deck.expect("titre Rentrer", |v| v["event"] == "setTitle" && v["payload"]["title"] == "Rentrer");

    // Molette du Galleon / Stream Deck + : écran mis à jour.
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.molette", "context": "M1",
        "payload": {"controller": "Encoder", "settings": {"gauche": "spaceship_movement/v_view_zoom_out", "droite": "spaceship_movement/v_view_zoom_in", "nom": "Zoom"}}}));
    let fb = deck.expect("écran de la molette", |v| v["event"] == "setFeedback" && v["context"] == "M1");
    assert_eq!(fb["payload"]["titre"], "Zoom");
    assert_eq!(fb["payload"]["gauche"], "◀ Zoom arrière");
    assert_eq!(fb["payload"]["droite"], "Zoom avant ▶");
    deck.send(json!({"event": "dialRotate", "context": "M1", "payload": {"ticks": 3}}));

    // Fonction sur une molette : libellé + touche à l'écran.
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.fonction", "context": "F1",
        "payload": {"controller": "Encoder", "settings": {"fonction": "spaceship_movement/v_toggle_landing_system"}}}));
    let fb = deck.expect("écran de la fonction", |v| v["event"] == "setFeedback" && v["context"] == "F1");
    assert_eq!(fb["payload"]["titre"], "Train d'atterrissage");
    assert_eq!(fb["payload"]["touche"], "N");

    // Page de réglage : la liste des fonctions arrive.
    deck.send(json!({"event": "sendToPlugin", "context": "F1", "payload": {"event": "pret"}}));
    let cat = deck.expect("catalogue", |v| v["payload"]["event"] == "catalogue");
    assert_eq!(cat["payload"]["statut"]["etat"], "pret");
    let groupes = cat["payload"]["groupes"].as_array().unwrap();
    assert_eq!(groupes[0]["g"], "Vol › Mouvement");
    assert_eq!(groupes[0]["a"][0]["l"], "Train d'atterrissage");
    assert_eq!(groupes[0]["a"][2]["k"], "Molette ↓");

    // Panneau : installations et réglages.
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.panneau", "context": "P1",
        "payload": {"controller": "Keypad", "settings": {}}}));
    deck.send(json!({"event": "propertyInspectorDidAppear", "context": "P1"}));
    let pan = deck.expect("panneau", |v| v["payload"]["event"] == "panneau");
    assert_eq!(pan["payload"]["installations"][0]["channel"], "LIVE");
    assert_eq!(pan["payload"]["config"]["duree_appui_ms"], 60);

    // Molette sur l'autre calque du Galleon : jamais « willAppear », mais sa page s'ouvre.
    deck.send(json!({"event": "propertyInspectorDidAppear", "action": "org.illama.passerelle.molette", "context": "CACHEE", "device": "D"}));
    deck.send(json!({"event": "sendToPlugin", "action": "org.illama.passerelle.molette", "context": "CACHEE", "payload": {"event": "pret"}}));
    let cat = deck.expect("page d'une molette non affichée", |v| v["context"] == "CACHEE" && v["payload"]["event"] == "catalogue");
    assert_eq!(cat["payload"]["statut"]["etat"], "pret");

    // Fonction inconnue : alerte sur la touche.
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.fonction", "context": "F2",
        "payload": {"controller": "Keypad", "settings": {"fonction": "nulle/part"}}}));
    deck.send(json!({"event": "keyDown", "context": "F2", "payload": {}}));
    deck.expect("alerte", |v| v["event"] == "showAlert" && v["context"] == "F2");

    deck.ws.close(None).ok();
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        let _ = deck.ws.read();
    }
    assert!(child.try_wait().unwrap().is_some(), "le plugin doit s'arrêter quand le Stream Deck ferme");
    let log = std::fs::read_to_string(appdata.join("Passerelle").join("passerelle.log")).unwrap();
    assert!(log.contains("3 fonctions"), "{log}");
    std::fs::remove_dir_all(root).ok();
}

// ---------------------------------------------------------------------------
// Télémétrie : faux Star Citizen (serveur gRPC sur HTTP/2) + faux Stream Deck
// ---------------------------------------------------------------------------

fn pb_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}
fn pb_bytes(out: &mut Vec<u8>, num: u64, b: &[u8]) {
    pb_varint(out, (num << 3) | 2);
    pb_varint(out, b.len() as u64);
    out.extend_from_slice(b);
}
fn pb_f32(out: &mut Vec<u8>, num: u64, v: f32) {
    pb_varint(out, (num << 3) | 5);
    out.extend_from_slice(&v.to_le_bytes());
}

/// Trame : santé 87/100 et boucliers du vaisseau à 75 %.
fn trame() -> Vec<u8> {
    let mut gauge = Vec::new();
    pb_f32(&mut gauge, 1, 87.0);
    pb_f32(&mut gauge, 2, 100.0);
    let mut vitals = Vec::new();
    pb_bytes(&mut vitals, 1, &gauge);
    let mut actor = Vec::new();
    pb_bytes(&mut actor, 1, &vitals);
    let mut shields = Vec::new();
    pb_f32(&mut shields, 1, 0.75);
    let mut state = Vec::new();
    pb_bytes(&mut state, 10, &shields);
    let mut vehicle = Vec::new();
    pb_bytes(&mut vehicle, 2, &state);
    let mut root = Vec::new();
    pb_bytes(&mut root, 3, &vehicle);
    pb_bytes(&mut root, 6, &actor);
    root
}

fn h2_frame(out: &mut Vec<u8>, kind: u8, flags: u8, stream: u32, payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes()[1..]);
    out.push(kind);
    out.push(flags);
    out.extend_from_slice(&stream.to_be_bytes());
    out.extend_from_slice(payload);
}

/// Faux jeu : accepte une connexion et diffuse `trame()` toutes les 100 ms
/// pendant `duree`, puis coupe.
fn faux_jeu(duree: Duration) -> u16 {
    use std::io::{Read, Write};
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut pre = [0u8; 24];
        c.read_exact(&mut pre).unwrap();
        loop {
            let mut h = [0u8; 9];
            c.read_exact(&mut h).unwrap();
            let len = u32::from_be_bytes([0, h[0], h[1], h[2]]) as usize;
            let mut p = vec![0u8; len];
            c.read_exact(&mut p).unwrap();
            if h[3] == 0 && h[4] & 1 != 0 {
                break;
            }
        }
        let mut out = Vec::new();
        h2_frame(&mut out, 4, 0, 0, &[]);
        h2_frame(&mut out, 1, 4, 1, &[0x88]);
        c.write_all(&out).unwrap();
        let fin = Instant::now() + duree;
        while Instant::now() < fin {
            let m = trame();
            let mut grpc = vec![0];
            grpc.extend_from_slice(&(m.len() as u32).to_be_bytes());
            grpc.extend_from_slice(&m);
            let mut out = Vec::new();
            h2_frame(&mut out, 0, 0, 1, &grpc);
            if c.write_all(&out).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut out = Vec::new();
        h2_frame(&mut out, 7, 0, 0, &[0; 8]); // GOAWAY : le jeu se ferme
        let _ = c.write_all(&out);
    });
    port
}

fn decode_url(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn telemetrie_du_jeu_sur_touches_et_molettes() {
    let jeu = faux_jeu(Duration::from_secs(2));
    let root = std::env::temp_dir().join(format!("passerelle-tele-{}", std::process::id()));
    let appdata = root.join("appdata");
    std::fs::create_dir_all(appdata.join("Passerelle")).unwrap();
    std::fs::write(appdata.join("Passerelle").join("config.json"), json!({"telemetrie_port": jeu}).to_string()).unwrap();
    let (mut child, mut deck) = lancer(&appdata);
    deck.expect("enregistrement", |v| v["event"] == "registerPlugin");

    // Touche : santé en jauge.
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.telemetrie", "context": "T1",
        "payload": {"controller": "Keypad", "settings": {"champ": "actor.vitals.health.current"}}}));
    let img = deck.expect("jauge de santé", |v| {
        v["event"] == "setImage" && v["context"] == "T1" && decode_url(v["payload"]["image"].as_str().unwrap_or("")).contains(">87<")
    });
    let svg = decode_url(img["payload"]["image"].as_str().unwrap());
    assert!(svg.contains("Santé") && svg.contains("stroke-dasharray"), "{svg}");

    // Molette du Galleon : boucliers sur l'écran.
    deck.send(json!({"event": "willAppear", "action": "org.illama.passerelle.telemetrie", "context": "T2",
        "payload": {"controller": "Encoder", "settings": {"champ": "vehicle.state.shields.level", "titre": "Boucliers"}}}));
    let fb = deck.expect("boucliers sur l'écran", |v| v["event"] == "setFeedback" && v["context"] == "T2" && v["payload"]["valeur"]["value"] == "75\u{202F}%");
    assert_eq!(fb["payload"]["barre"]["value"], 75.0);
    assert_eq!(fb["payload"]["titre"], "Boucliers");

    // Page de réglage : liste des valeurs avec la valeur en direct.
    deck.send(json!({"event": "sendToPlugin", "action": "org.illama.passerelle.telemetrie", "context": "T1", "payload": {"event": "pret"}}));
    let pi = deck.expect("page télémétrie", |v| v["payload"]["event"] == "telemetrie" && v["payload"]["etat"] == "connecte");
    let perso = &pi["payload"]["champs"][0];
    assert_eq!(perso["g"], "Personnage");
    assert_eq!(perso["a"][0]["k"], "87");

    // Le jeu se ferme : la touche l'indique.
    deck.expect("jeu fermé", |v| {
        v["event"] == "setImage" && v["context"] == "T1" && decode_url(v["payload"]["image"].as_str().unwrap_or("")).contains("Hors jeu")
    });

    deck.ws.close(None).ok();
    let _ = child.wait();
    std::fs::remove_dir_all(root).ok();
}
