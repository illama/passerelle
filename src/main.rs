//! Passerelle — plugin Stream Deck pour Star Citizen.
//!
//! Lancé par l'application Stream Deck avec :
//! `-port <p> -pluginUUID <uuid> -registerEvent <évènement> -info <json>`.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod affichage;
mod catalogue;
mod charge;
mod config;
mod cryxml;
mod engine;
mod i18n;
mod input;
mod install;
mod journal;
mod keys;
mod p4k;
mod plugin;
mod proto;
mod son;
mod telemetrie;
mod xml;

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc::channel;
use std::time::Duration;

use tungstenite::{Message, WebSocket};

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a.eq_ignore_ascii_case(name)).and_then(|i| args.get(i + 1)).cloned()
}

/// Outil en ligne de commande : `passerelle --lire <Data.p4k>` affiche le
/// résumé du catalogue (utile pour vérifier une nouvelle version du jeu).
fn diagnostic(p4k: &str) -> i32 {
    let path = std::path::PathBuf::from(p4k);
    let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let channel = dir.file_name().map(|n| n.to_string_lossy().to_uppercase()).unwrap_or_default();
    let Some(inst) = install::Install::from_channel_dir(&channel, dir) else {
        eprintln!("Data.p4k introuvable : {p4k}");
        return 1;
    };
    let tmp = std::env::temp_dir();
    match charge::load(&inst, "auto", &tmp) {
        Ok(l) => {
            let c = &l.catalogue;
            println!("{} {} — {} fonctions, {} modes, langue {}, {} ms", inst.channel, inst.version, c.actions.len(), c.modes.len(), c.language, l.millis);
            for a in c.actions.iter().take(15) {
                println!("  {:<45} {:<22} {}", a.id, a.mode, a.playable_binding().map(keys::display).unwrap_or_default());
            }
            0
        }
        Err(e) => {
            eprintln!("Erreur : {e}");
            1
        }
    }
}

/// `passerelle --telemetrie [StarCitizen.exe] [port]` : se connecte à la
/// télémétrie du jeu pendant 10 s et affiche ce qu'elle envoie.
fn diagnostic_telemetrie(args: &[String]) -> i32 {
    let exe = args.iter().find(|a| a.to_ascii_lowercase().ends_with(".exe") && !a.to_ascii_lowercase().ends_with("passerelle.exe"));
    let port = args.iter().filter_map(|a| a.parse::<u16>().ok()).next().unwrap_or(telemetrie::DEFAULT_PORT);
    let (schema, source) = telemetrie::load_schema(exe.map(std::path::Path::new), &std::env::temp_dir());
    println!("Schéma : {source}");
    println!("Connexion à 127.0.0.1:{port}…");
    let fin = std::time::Instant::now() + Duration::from_secs(10);
    let mut fusion = telemetrie::Fusion::default();
    let mut n = 0;
    let r = telemetrie::stream(port, Duration::from_secs(2), |m| {
        fusion.push(&schema, m, std::time::Instant::now());
        n += 1;
    }, || std::time::Instant::now() > fin);
    if let Err(e) = r {
        println!("Échec : {e}");
        if e.kind() == ErrorKind::ConnectionRefused {
            println!("Le jeu n'écoute pas : lancez-le après `setx GRPC_CLIENT_SERVER_ENABLED true` (4.10.3)");
            println!("ou avec `server.game.telemetry.enabled = 1` dans user.cfg (5.0), lanceur RSI fermé puis relancé.");
        }
        return 1;
    }
    let snap = fusion.snapshot(std::time::Instant::now());
    println!("{n} messages reçus, {} valeurs :", snap.values.len());
    let mut cles: Vec<_> = snap.values.iter().collect();
    cles.sort_by(|a, b| a.0.cmp(b.0));
    for (k, v) in cles {
        println!("  {k:<70} {v:?}");
    }
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(p) = arg(&args, "--lire") {
        std::process::exit(diagnostic(&p));
    }
    if args.iter().any(|a| a == "--telemetrie") {
        std::process::exit(diagnostic_telemetrie(&args));
    }

    journal::init();
    i18n::init(&arg(&args, "-info").unwrap_or_default());
    let (Some(port), Some(uuid), Some(register)) = (arg(&args, "-port"), arg(&args, "-pluginUUID"), arg(&args, "-registerEvent")) else {
        log!("Arguments Stream Deck manquants : {args:?}");
        eprintln!("Passerelle se lance depuis l'application Stream Deck (ou : passerelle --lire <Data.p4k>).");
        std::process::exit(2);
    };
    log!("Démarrage de Passerelle {}", env!("CARGO_PKG_VERSION"));

    let stream = match TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap_or(0))) {
        Ok(s) => s,
        Err(e) => {
            log!("Connexion au Stream Deck impossible : {e}");
            std::process::exit(1);
        }
    };
    let _ = stream.set_nodelay(true);
    let mut ws: WebSocket<TcpStream> = match tungstenite::client(format!("ws://127.0.0.1:{port}"), stream) {
        Ok((ws, _)) => ws,
        Err(e) => {
            log!("Poignée de main WebSocket échouée : {e}");
            std::process::exit(1);
        }
    };
    // Lecture non bloquante : on alterne lecture des événements et envoi des réponses.
    let _ = ws.get_mut().set_read_timeout(Some(Duration::from_millis(10)));
    let _ = ws.send(Message::text(serde_json::json!({"event": register, "uuid": uuid}).to_string()));

    let engine = engine::Engine::start(input::SystemSink, 60);
    let son = son::Son::start();
    let (tx, rx) = channel();
    let tele = telemetrie::Controle::new();
    telemetrie::start(tele.clone(), config::data_dir(), tx.clone());
    let mut plugin = plugin::Plugin::new(engine, son, tx.clone(), tele);
    plugin.start_loading();

    // Surveillance légère (quelques `stat` toutes les 3 s) du profil et de l'archive.
    std::thread::Builder::new()
        .name("passerelle-veille".into())
        .spawn(move || {
            while tx.send(plugin::Internal::Tick).is_ok() {
                std::thread::sleep(Duration::from_secs(3));
            }
        })
        .expect("fil de veille");

    loop {
        match ws.read() {
            Ok(Message::Text(t)) => plugin.on_message(t.as_str()),
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => {
                log!("Connexion fermée : {e}");
                break;
            }
        }
        while let Ok(msg) = rx.try_recv() {
            plugin.on_internal(msg);
        }
        for msg in plugin.out.drain(..) {
            if let Err(e) = ws.send(Message::text(msg)) {
                log!("Envoi impossible : {e}");
            }
        }
    }
    plugin.shutdown();
    std::thread::sleep(Duration::from_millis(100));
    log!("Arrêt");
}
