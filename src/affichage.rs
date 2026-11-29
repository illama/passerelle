//! Valeurs de télémétrie : catalogue en français et dessin des touches.

use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::proto::Val;
use crate::telemetrie::Snapshot;

#[derive(Debug, Clone, Copy)]
pub enum Fmt {
    /// Jauge current/max : la valeur affichée est current, la barre suit le pourcentage.
    Jauge,
    /// Nombre 0..1 affiché en pourcentage.
    Pct,
    /// Nombre avec unité, décimales et facteur.
    Num(&'static str, u8, f64),
    /// Distance en mètres (passe en km au-delà de 10 km).
    Metres,
    /// Booléen : texte si vrai, texte si faux.
    Oui(&'static str, &'static str),
    /// Énumération : (valeur du jeu, texte).
    Choix(&'static [(&'static str, &'static str)]),
    /// Voyant d'alerte du vaisseau.
    Voyant,
    Texte,
}

pub struct Champ {
    pub chemin: &'static str,
    pub court: &'static str,
    pub libelle: &'static str,
    pub groupe: &'static str,
    pub fmt: Fmt,
}

const DEPLOIEMENT: &[(&str, &str)] =
    &[("RETRACTED", "Rentré"), ("DEPLOYING", "Sortie…"), ("DEPLOYED", "Sorti"), ("RETRACTING", "Rentrée…")];

macro_rules! c {
    ($chemin:expr, $court:expr, $libelle:expr, $groupe:expr, $fmt:expr) => {
        Champ { chemin: $chemin, court: $court, libelle: $libelle, groupe: $groupe, fmt: $fmt }
    };
}

const P: &str = "Personnage";
const E: &str = "Environnement";
const V: &str = "Vaisseau";
const VOL: &str = "Vol";
const AIDES: &str = "Aides de vol";
const ALIM: &str = "Alimentation";
const ALERTES: &str = "Voyants d'alerte";
const ARMES: &str = "Armes";
const EVT: &str = "Événements";

pub const EVENEMENT: &str = "evenement.dernier";

pub static CHAMPS: &[Champ] = &[
    c!("actor.vitals.health.current", "Santé", "Santé", P, Fmt::Jauge),
    c!("actor.vitals.oxygen.current", "Oxygène", "Oxygène", P, Fmt::Jauge),
    c!("actor.vitals.hunger.current", "Faim", "Faim", P, Fmt::Jauge),
    c!("actor.vitals.thirst.current", "Soif", "Soif", P, Fmt::Jauge),
    c!("actor.vitals.body_temperature.current", "Temp. corps", "Température corporelle", P, Fmt::Jauge),
    c!("actor.vitals.heart_rate", "Pouls", "Rythme cardiaque", P, Fmt::Num("bpm", 0, 1.0)),
    c!("actor.vitals.intoxication_level", "Intoxication", "Niveau d'intoxication", P, Fmt::Num("", 0, 1.0)),
    c!("actor.vitals.gravity", "Gravité", "Gravité locale", P, Fmt::Num("g", 2, 1.0 / 9.81)),
    c!("actor.vitals.pressure", "Pression", "Pression ambiante", P, Fmt::Num("", 2, 1.0)),
    c!("actor.state.locomotion", "Posture", "Posture (à pied, EVA, assis)", P, Fmt::Choix(&[("ON_FOOT", "À pied"), ("EVA", "EVA"), ("SEATED", "Assis")])),
    c!("actor.state.crew_role", "Rôle", "Rôle à bord", P, Fmt::Choix(&[("PILOT", "Pilote"), ("GUNNER", "Tireur"), ("CREW", "Équipage")])),
    c!("actor.state.seat_name", "Siège", "Siège occupé", P, Fmt::Texte),
    c!("actor.state.uec_balance", "aUEC", "Solde aUEC", P, Fmt::Num("", 0, 1.0)),
    c!("actor.environment.ambient_radiation_rate", "Radiation", "Radiation ambiante", E, Fmt::Num("", 3, 1.0)),
    c!("actor.environment.external_temperature", "Temp. ext.", "Température extérieure", E, Fmt::Num("°C", 0, 1.0)),
    c!("actor.environment.breathable_atmosphere", "Air", "Atmosphère respirable", E, Fmt::Oui("Respirable", "Toxique")),
    c!("vehicle.state.name", "Vaisseau", "Nom du vaisseau", V, Fmt::Texte),
    c!("vehicle.state.class_name", "Modèle", "Modèle du vaisseau", V, Fmt::Texte),
    c!("vehicle.state.manufacturer", "Constructeur", "Constructeur", V, Fmt::Texte),
    c!("vehicle.state.type", "Type", "Type de véhicule", V, Fmt::Choix(&[("SPACESHIP", "Vaisseau"), ("GROUND", "Terrestre"), ("GRAVLEV", "Gravlev"), ("BOAT", "Bateau")])),
    c!("vehicle.state.health", "Coque", "Intégrité de la coque", V, Fmt::Pct),
    c!("vehicle.state.shields.level", "Boucliers", "Boucliers (global)", V, Fmt::Pct),
    c!("vehicle.state.shields.faces.0", "Bouclier 1", "Bouclier, face 1", V, Fmt::Pct),
    c!("vehicle.state.shields.faces.1", "Bouclier 2", "Bouclier, face 2", V, Fmt::Pct),
    c!("vehicle.state.shields.faces.2", "Bouclier 3", "Bouclier, face 3", V, Fmt::Pct),
    c!("vehicle.state.shields.faces.3", "Bouclier 4", "Bouclier, face 4", V, Fmt::Pct),
    c!("vehicle.state.master_mode.mode", "Mode", "Mode maître (NAV / SCM)", V, Fmt::Choix(&[("NAVIGATION", "NAV"), ("SCM", "SCM"), ("STEALTH", "Furtif")])),
    c!("vehicle.state.master_mode.spooled", "Quantum", "Saut quantique prêt", V, Fmt::Oui("Prêt", "—")),
    c!("vehicle.state.lights_enabled", "Lumières", "Lumières", V, Fmt::Oui("Allumées", "Éteintes")),
    c!("vehicle.state.doors.open_state", "Portes", "Portes", V, Fmt::Choix(&[("OPENED", "Ouvertes"), ("CLOSED", "Fermées")])),
    c!("vehicle.state.doors.lock_state", "Verrou", "Verrouillage des portes", V, Fmt::Choix(&[("LOCKED", "Verrouillé"), ("UNLOCKED", "Ouvert")])),
    c!("vehicle.state.flight.instruments.speed", "Vitesse", "Vitesse", VOL, Fmt::Num("m/s", 0, 1.0)),
    c!("vehicle.state.flight.instruments.hydrogen_fuel", "Hydrogène", "Carburant hydrogène", VOL, Fmt::Pct),
    c!("vehicle.state.flight.instruments.quantum_fuel", "Quantum", "Carburant quantique", VOL, Fmt::Pct),
    c!("vehicle.state.flight.instruments.g_meter.current", "G", "Accélération (G)", VOL, Fmt::Num("G", 1, 1.0)),
    c!("vehicle.state.flight.instruments.boost.reserves", "Boost", "Réserve de boost", VOL, Fmt::Pct),
    c!("vehicle.state.flight.instruments.boost.engaged", "Boost", "Boost enclenché", VOL, Fmt::Oui("Actif", "—")),
    c!("vehicle.state.flight.instruments.boost.critical", "Boost", "Réserve de boost critique", VOL, Fmt::Oui("Critique", "OK")),
    c!("vehicle.state.flight.instruments.altitude", "Altitude", "Altitude", VOL, Fmt::Metres),
    c!("vehicle.state.flight.instruments.radar_altitude", "Alt. radar", "Altitude radar (sol)", VOL, Fmt::Metres),
    c!("vehicle.state.flight.instruments.vertical_speed_indicator", "V. vert.", "Vitesse verticale", VOL, Fmt::Num("m/s", 1, 1.0)),
    c!("vehicle.state.flight.instruments.atmospheric_density", "Densité", "Densité atmosphérique", VOL, Fmt::Num("", 2, 1.0)),
    c!("vehicle.state.flight.instruments.heading", "Cap", "Cap", VOL, Fmt::Num("°", 0, 1.0)),
    c!("vehicle.state.flight.state.is_landed", "Posé", "Posé au sol", VOL, Fmt::Oui("Posé", "En vol")),
    c!("vehicle.state.flight.state.gear", "Train", "Train d'atterrissage", VOL, Fmt::Choix(DEPLOIEMENT)),
    c!("vehicle.state.flight.state.vtol", "VTOL", "VTOL", VOL, Fmt::Choix(DEPLOIEMENT)),
    c!("vehicle.state.flight.state.transformation", "Config.", "Transformation (ailes…)", VOL, Fmt::Choix(DEPLOIEMENT)),
    c!("vehicle.state.flight.settings.ifcs_coupled.enabled", "Couplé", "Mode couplé", AIDES, Fmt::Oui("Couplé", "Découplé")),
    c!("vehicle.state.flight.settings.ifcs_esp.enabled", "ESP", "ESP (précision de visée)", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_gravity_compensation.enabled", "Comp. grav.", "Compensation de gravité", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_g_safe.enabled", "G-safe", "G-safe", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_cruise_mode.enabled", "Croisière", "Mode croisière", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_speed_limiter.enabled", "Limiteur", "Limiteur de vitesse", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_proximity_assist.enabled", "Assist.", "Assistance de proximité", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_proximity_assist_landing.enabled", "Atterr.", "Assistance à l'atterrissage", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_stability.enabled", "Stabilité", "Stabilité", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_wind_compensation.enabled", "Vent", "Compensation du vent", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.ifcs_core.enabled", "IFCS", "IFCS (contrôle de vol)", AIDES, Fmt::Oui("Actif", "Coupé")),
    c!("vehicle.state.flight.settings.course_prediction", "Trajectoire", "Prédiction de trajectoire", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.flight.settings.flight_light_amplification", "Vision", "Amplification de lumière", AIDES, Fmt::Oui("Oui", "Non")),
    c!("vehicle.state.power.powerplants", "Centrales", "Centrales électriques", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.engines", "Moteurs", "Moteurs", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.weapons", "Armes", "Armes", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.coolers", "Refroid.", "Refroidisseurs", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.life_support", "Survie", "Support de vie", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.gravity_generators", "Gravité", "Générateurs de gravité", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.sensors", "Capteurs", "Capteurs", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.shield_generators", "Gén. bouc.", "Générateurs de boucliers", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.power.shield_emitters", "Émet. bouc.", "Émetteurs de boucliers", ALIM, Fmt::Oui("Marche", "Arrêt")),
    c!("vehicle.state.annunciators.pwr", "Alim.", "Voyant alimentation", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.wpn", "Armes", "Voyant armes", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.thr", "Propuls.", "Voyant propulseurs", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.shld", "Boucliers", "Voyant boucliers", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.cool", "Refroid.", "Voyant refroidissement", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.qdrv", "Quantum", "Voyant moteur quantique", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.radr", "Radar", "Voyant radar", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.prox", "Proximité", "Voyant proximité", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.hit", "Impact", "Voyant impact", ALERTES, Fmt::Voyant),
    c!("vehicle.state.annunciators.misl", "Missile", "Alerte missile", ALERTES, Fmt::Voyant),
    c!("weapons.preset_name", "Préréglage", "Préréglage d'armes", ARMES, Fmt::Texte),
    c!("weapons.pretes", "Armes prêtes", "Armes prêtes à tirer (sur le total)", ARMES, Fmt::Texte),
    c!("weapons.alimentees", "Armes alim.", "Armes alimentées (sur le total)", ARMES, Fmt::Texte),
    c!("weapons.countermeasures.DECOY.amount", "Leurres", "Leurres restants", ARMES, Fmt::Num("", 0, 1.0)),
    c!("weapons.countermeasures.NOISE.amount", "Brouilleurs", "Brouilleurs restants", ARMES, Fmt::Num("", 0, 1.0)),
    c!("weapons.settings.gimbals_locked", "Cardans", "Cardans verrouillés", ARMES, Fmt::Oui("Verrouillés", "Libres")),
    c!("weapons.settings.staggered_fire", "Tir alterné", "Tir alterné", ARMES, Fmt::Oui("Oui", "Non")),
    c!(EVENEMENT, "Événement", "Dernier événement (mort, à terre, siège…)", EVT, Fmt::Texte),
];

pub fn champ(chemin: &str) -> Option<&'static Champ> {
    CHAMPS.iter().find(|c| c.chemin == chemin)
}

fn evenement_fr(e: &str) -> &str {
    match e {
        "ACTOR_DEAD" => "Mort",
        "ACTOR_DOWNED" => "À terre",
        "ACTOR_SPAWN" => "Apparition",
        "ACTOR_RESPAWN" => "Réapparition",
        "ACTOR_ENTER_SEAT" => "Assis",
        "ACTOR_LEAVE_SEAT" => "Debout",
        other => other,
    }
}

/// Niveau de couleur d'une touche.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Niveau {
    Absent,
    Normal,
    Bon,
    Attention,
    Alerte,
    Eteint,
}

impl Niveau {
    fn couleur(self) -> &'static str {
        match self {
            Niveau::Absent | Niveau::Eteint => "#5a6678",
            Niveau::Normal => "#3fd0ff",
            Niveau::Bon => "#4fe08a",
            Niveau::Attention => "#ffb547",
            Niveau::Alerte => "#ff5a4f",
        }
    }
}

/// Ce qu'il faut afficher pour une valeur.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendu {
    pub titre: String,
    pub valeur: String,
    /// 0..100 si la valeur se prête à une jauge.
    pub pourcent: Option<f64>,
    pub niveau: Niveau,
    pub clignote: bool,
}

/// Formatage d'un nombre à la française (espace fine pour les milliers, virgule).
pub fn nombre(v: f64, dec: u8) -> String {
    let (milliers, virgule, moins) = if crate::i18n::anglais() { (',', '.', '-') } else { ('\u{202F}', ',', '−') };
    let s = format!("{:.*}", dec as usize, v.abs());
    let (ent, frac) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let mut out = String::new();
    for (i, ch) in ent.chars().enumerate() {
        if i > 0 && (ent.len() - i) % 3 == 0 {
            out.push(milliers);
        }
        out.push(ch);
    }
    if !frac.is_empty() {
        out.push(virgule);
        out.push_str(frac);
    }
    if v < 0.0 && out.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.insert(0, moins);
    }
    out
}

/// Réglages d'une touche de télémétrie.
pub struct Reglages<'a> {
    pub chemin: &'a str,
    pub titre: Option<&'a str>,
    pub alerte_sous: Option<f64>,
    pub alerte_sur: Option<f64>,
    /// "vrai" / "faux" : alerte quand le booléen vaut ça.
    pub alerte_si: Option<&'a str>,
}

impl<'a> Reglages<'a> {
    pub fn depuis(s: &'a Value) -> Self {
        let num = |k: &str| match &s[k] {
            Value::Number(n) => n.as_f64(),
            Value::String(t) => t.replace(',', ".").trim().parse().ok(),
            _ => None,
        };
        Self {
            chemin: s["champ"].as_str().unwrap_or_default(),
            titre: s["titre"].as_str().filter(|t| !t.trim().is_empty()),
            alerte_sous: num("alerteSous"),
            alerte_sur: num("alerteSur"),
            alerte_si: s["alerteSi"].as_str().filter(|t| !t.is_empty()),
        }
    }
}

/// Rendu dans la langue de l'interface.
pub fn rendu(r: &Reglages, snap: Option<&Snapshot>) -> Rendu {
    let mut x = rendu_fr(r, snap);
    x.titre = crate::i18n::t(&x.titre);
    x.valeur = crate::i18n::t(&x.valeur);
    if crate::i18n::anglais() {
        x.valeur = x.valeur.replace("\u{202F}%", "%");
    }
    x
}

fn rendu_fr(r: &Reglages, snap: Option<&Snapshot>) -> Rendu {
    let c = champ(r.chemin);
    let titre = r
        .titre
        .map(str::to_string)
        .or_else(|| c.map(|c| c.court.to_string()))
        .unwrap_or_else(|| r.chemin.rsplit('.').next().unwrap_or("?").replace('_', " "));
    let absent = |titre| Rendu { titre, valeur: "—".into(), pourcent: None, niveau: Niveau::Absent, clignote: false };

    if r.chemin.is_empty() {
        return Rendu { valeur: "Choisir".into(), ..absent("Télémétrie".into()) };
    }
    let Some(snap) = snap.filter(|s| s.connected) else { return absent(titre) };

    if r.chemin == EVENEMENT {
        return match snap.events.last() {
            Some((e, _)) => {
                let grave = matches!(e.as_str(), "ACTOR_DEAD" | "ACTOR_DOWNED");
                Rendu {
                    titre,
                    valeur: evenement_fr(e).to_string(),
                    pourcent: None,
                    niveau: if grave { Niveau::Alerte } else { Niveau::Normal },
                    clignote: grave,
                }
            }
            None => absent(titre),
        };
    }
    let Some((chemin_reel, v)) = snap.trouver(r.chemin) else {
        // Le jeu n'envoie le vaisseau, les armes et la tourelle qu'une fois assis au poste.
        // Si la partie est bien reçue mais pas la valeur, c'est la version du jeu qui
        // ne la fournit pas (coque et boucliers arrivent en 5.0).
        let racine = r.chemin.split('.').next().unwrap_or_default();
        let partie_recue = snap.values.keys().any(|k| k.split('.').next() == Some(racine));
        let raison = if partie_recue && r.chemin != EVENEMENT {
            "Non fourni"
        } else if r.chemin.starts_with("vehicle.") {
            "Hors vaisseau"
        } else if r.chemin.starts_with("weapons.") {
            "Hors pilotage"
        } else if r.chemin.starts_with("turret.") {
            "Hors tourelle"
        } else {
            "—"
        };
        return Rendu { valeur: raison.into(), ..absent(titre) };
    };
    let fmt = c.map_or(
        match v {
            Val::Bool(_) => Fmt::Oui("Oui", "Non"),
            Val::Num(_) => Fmt::Num("", 2, 1.0),
            Val::Text(_) => Fmt::Texte,
        },
        |c| c.fmt,
    );

    let mut out = Rendu { titre, valeur: String::new(), pourcent: None, niveau: Niveau::Normal, clignote: false };
    // Valeur comparée aux seuils : pourcentage pour les jauges, sinon la valeur affichée.
    let mut mesure: Option<f64> = None;
    match (fmt, v) {
        (Fmt::Jauge, Val::Num(n)) => {
            let base = chemin_reel.trim_end_matches(".current");
            let p = snap.get(&format!("{base}.percent")).and_then(Val::num);
            out.valeur = nombre(*n, 0);
            out.pourcent = p;
            mesure = p.or(Some(*n));
        }
        (Fmt::Pct, Val::Num(n)) => {
            let p = (n * 100.0).clamp(0.0, 100.0);
            out.valeur = format!("{}\u{202F}%", nombre(p, 0));
            out.pourcent = Some(p);
            mesure = Some(p);
        }
        (Fmt::Num(unite, dec, facteur), Val::Num(n)) => {
            let x = n * facteur;
            out.valeur = if unite.is_empty() { nombre(x, dec) } else { format!("{}\u{202F}{unite}", nombre(x, dec)) };
            mesure = Some(x);
        }
        (Fmt::Metres, Val::Num(n)) => {
            out.valeur = if n.abs() >= 10_000.0 { format!("{}\u{202F}km", nombre(n / 1000.0, 1)) } else { format!("{}\u{202F}m", nombre(*n, 0)) };
            mesure = Some(*n);
        }
        (Fmt::Oui(vrai, faux), Val::Bool(b)) => {
            out.valeur = if *b { vrai } else { faux }.to_string();
            out.niveau = if *b { Niveau::Bon } else { Niveau::Eteint };
            if let Some(si) = r.alerte_si
                && (si == "vrai") == *b
            {
                out.niveau = Niveau::Alerte;
                out.clignote = true;
            }
            return out;
        }
        (Fmt::Choix(table), Val::Text(t)) => {
            out.valeur = table.iter().find(|(k, _)| k == t).map_or_else(|| t.replace('_', " ").to_lowercase(), |(_, v)| v.to_string());
            if matches!(t.as_str(), "DEPLOYING" | "RETRACTING") {
                out.niveau = Niveau::Attention;
            }
        }
        (Fmt::Voyant, Val::Text(t)) => {
            let (txt, niv, cl) = match t.as_str() {
                "NOMINAL" => ("OK", Niveau::Bon, false),
                "OFF" | "UNSPECIFIED" => ("—", Niveau::Eteint, false),
                "MINOR_FLASHING" => ("Attention", Niveau::Attention, true),
                "MINOR_ON" => ("Attention", Niveau::Attention, false),
                "MAJOR_FLASHING" => ("ALERTE", Niveau::Alerte, true),
                "MAJOR_ON" => ("ALERTE", Niveau::Alerte, false),
                other => (other, Niveau::Normal, false),
            };
            out.valeur = txt.to_string();
            out.niveau = niv;
            out.clignote = cl;
            return out;
        }
        (_, Val::Text(t)) => out.valeur = if t.is_empty() { "—".into() } else { lisible(t) },
        (_, Val::Bool(b)) => out.valeur = if *b { "Oui" } else { "Non" }.into(),
        (_, Val::Num(n)) => {
            out.valeur = nombre(*n, 2);
            mesure = Some(*n);
        }
    }
    if let Some(m) = mesure {
        if r.alerte_sous.is_some_and(|s| m < s) || r.alerte_sur.is_some_and(|s| m > s) {
            out.niveau = Niveau::Alerte;
            out.clignote = true;
        } else if out.pourcent.is_some() && r.alerte_sous.is_none() && r.alerte_sur.is_none() {
            // Sans seuil choisi : jauges orange sous 25 %, rouge sous 10 %.
            let p = out.pourcent.unwrap_or(100.0);
            out.niveau = if p < 10.0 { Niveau::Alerte } else if p < 25.0 { Niveau::Attention } else { Niveau::Normal };
        }
    }
    out
}

/// Nom interne du jeu → nom lisible :
/// « RSI_Constellation_Andromeda_GS_960858779408 » → « RSI Constellation Andromeda GS ».
pub fn lisible(t: &str) -> String {
    let mut parts: Vec<&str> = t.split('_').filter(|p| !p.is_empty()).collect();
    // Identifiant d'instance en fin de nom.
    while parts.len() > 1 && parts.last().is_some_and(|p| p.len() >= 6 && p.chars().all(|c| c.is_ascii_digit())) {
        parts.pop();
    }
    // Suffixes techniques des sièges et objets.
    parts.retain(|p| !matches!(*p, "SCItem" | "SeatDashboard"));
    parts.join(" ")
}

fn echapper(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Image SVG 144×144 de la touche. `phase` alterne pour le clignotement.
pub fn svg(r: &Rendu, phase: bool) -> String {
    let eteint = r.clignote && phase;
    let col = if eteint { "#2a3444" } else { r.niveau.couleur() };
    let mut s = String::with_capacity(1500);
    let _ = write!(s, r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 144 144"><rect width="144" height="144" fill="#0a1422"/>"##);
    if r.niveau == Niveau::Alerte && !eteint {
        let _ = write!(s, r##"<rect width="144" height="144" fill="#36202a"/>"##);
    }
    let _ = write!(
        s,
        r##"<path d="M10 34V14q0-4 4-4h20M110 10h20q4 0 4 4v20M134 110v20q0 4-4 4h-20M34 134H14q-4 0-4-4v-20" fill="none" stroke="{col}" stroke-width="5" stroke-linecap="round" stroke-opacity=".8"/>"##
    );
    let valeur = echapper(&r.valeur);
    let taille = match r.valeur.chars().count() {
        0..=4 => 40,
        5..=6 => 32,
        7..=8 => 26,
        9..=10 => 21,
        _ => 17,
    };
    let titre = echapper(&r.titre);
    let taille_titre = match r.titre.chars().count() {
        0..=9 => 18,
        10..=11 => 16,
        12..=13 => 14,
        _ => 12,
    };
    if let Some(p) = r.pourcent {
        // Jauge circulaire de 270° : fond, puis portion remplie.
        let longueur = 2.0 * std::f64::consts::PI * 46.0 * 0.75;
        let rempli = longueur * (p / 100.0).clamp(0.0, 1.0);
        let _ = write!(
            s,
            r##"<g transform="rotate(135 72 70)" fill="none" stroke-width="9" stroke-linecap="round"><circle cx="72" cy="70" r="46" stroke="#1d2a3a" stroke-dasharray="{longueur:.1} 999"/><circle cx="72" cy="70" r="46" stroke="{col}" stroke-dasharray="{rempli:.1} 999"/></g>"##
        );
        let t = match r.valeur.chars().count() {
            0..=3 => 30,
            4 => 25,
            _ => 21,
        };
        let _ = write!(
            s,
            r##"<text x="72" y="{y}" text-anchor="middle" font-family="Segoe UI,Arial,sans-serif" font-size="{t}" font-weight="700" fill="#fff">{valeur}</text><text x="72" y="126" text-anchor="middle" font-family="Segoe UI,Arial,sans-serif" font-size="{tt}" fill="#9fb8d0">{titre}</text>"##,
            y = 70 + t / 3,
            tt = taille_titre.min(17)
        );
    } else {
        let _ = write!(
            s,
            r##"<text x="72" y="44" text-anchor="middle" font-family="Segoe UI,Arial,sans-serif" font-size="{taille_titre}" fill="#9fb8d0">{titre}</text><text x="72" y="{y}" text-anchor="middle" font-family="Segoe UI,Arial,sans-serif" font-size="{taille}" font-weight="700" fill="{fill}">{valeur}</text>"##,
            y = 88 + taille / 4,
            fill = if matches!(r.niveau, Niveau::Normal) { "#ffffff" } else { col }
        );
        if r.niveau != Niveau::Normal && r.niveau != Niveau::Absent {
            let _ = write!(s, r##"<rect x="52" y="116" width="40" height="7" rx="3.5" fill="{col}"/>"##);
        }
    }
    s.push_str("</svg>");
    s
}

pub fn data_url(svg: &str) -> String {
    let mut out = String::from("data:image/svg+xml;charset=utf8,");
    for b in svg.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b' ' | b'-' | b'.' | b'_' | b'=' | b'/' | b':' | b',' | b'(' | b')' => out.push(b as char),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// Écran d'une molette (Galleon 100 SD, Stream Deck +).
pub fn feedback(r: &Rendu, phase: bool) -> Value {
    let eteint = r.clignote && phase;
    let col = if eteint { "#2a3444" } else { r.niveau.couleur() };
    json!({
        "titre": r.titre,
        "valeur": {
            "value": r.valeur,
            "color": if r.niveau == Niveau::Normal { "#ffffff" } else { col },
            "font": {"size": match r.valeur.chars().count() { 0..=7 => 30, 8..=10 => 24, _ => 19 }, "weight": 700},
        },
        "barre": {"value": r.pourcent.unwrap_or(0.0).round(), "bar_fill_c": col, "opacity": if r.pourcent.is_some() { 1.0 } else { 0.0 }},
    })
}

/// Liste pour la page de réglage : catalogue + valeurs reçues non répertoriées.
pub fn liste_pour_pi(snap: Option<&Snapshot>) -> Value {
    let mut groupes: Vec<(&str, Vec<Value>)> = Vec::new();
    for c in CHAMPS {
        let actuelle = snap.map(|s| rendu(&Reglages { chemin: c.chemin, titre: None, alerte_sous: None, alerte_sur: None, alerte_si: None }, Some(s)).valeur);
        let item = json!({"id": c.chemin, "l": crate::i18n::t(c.libelle), "k": actuelle.filter(|v| v != "—").unwrap_or_default(), "b": matches!(c.fmt, Fmt::Oui(..))});
        match groupes.iter_mut().find(|(g, _)| *g == c.groupe) {
            Some((_, v)) => v.push(item),
            None => groupes.push((c.groupe, vec![item])),
        }
    }
    let mut autres: Vec<Value> = Vec::new();
    if let Some(s) = snap {
        let mut cles: Vec<&String> = s.values.keys().filter(|k| champ(k).is_none()).collect();
        cles.sort();
        for k in cles {
            let v = match &s.values[k] {
                Val::Num(n) => nombre(*n, 2),
                Val::Bool(b) => if *b { "oui" } else { "non" }.into(),
                Val::Text(t) => t.clone(),
            };
            autres.push(json!({"id": k, "l": k, "k": v, "b": matches!(s.values[k], Val::Bool(_))}));
        }
    }
    let mut out: Vec<Value> = groupes.into_iter().map(|(g, a)| json!({"g": crate::i18n::t(g), "a": a})).collect();
    if !autres.is_empty() {
        out.push(json!({"g": crate::i18n::t("Autres valeurs reçues du jeu"), "a": autres}));
    }
    Value::from(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn snap(vals: &[(&str, Val)]) -> Snapshot {
        Snapshot { connected: true, values: vals.iter().map(|(k, v)| (k.to_string(), v.clone())).collect::<HashMap<_, _>>(), events: vec![] }
    }
    fn reg(chemin: &str) -> Reglages<'_> {
        Reglages { chemin, titre: None, alerte_sous: None, alerte_sur: None, alerte_si: None }
    }

    #[test]
    fn formats() {
        assert_eq!(nombre(1234567.0, 0), "1\u{202F}234\u{202F}567");
        assert_eq!(nombre(-0.5, 2), "−0,50");
        assert_eq!(nombre(-0.0001, 1), "0,0");
        let s = snap(&[
            ("vehicle.state.shields.level", Val::Num(0.42)),
            ("actor.vitals.health.current", Val::Num(8.0)),
            ("actor.vitals.health.percent", Val::Num(8.0)),
            ("vehicle.state.flight.instruments.altitude", Val::Num(15300.0)),
            ("vehicle.state.flight.state.gear", Val::Text("DEPLOYING".into())),
            ("vehicle.state.annunciators.misl", Val::Text("MAJOR_FLASHING".into())),
            ("actor.vitals.gravity", Val::Num(9.81)),
        ]);
        let b = rendu(&reg("vehicle.state.shields.level"), Some(&s));
        assert_eq!((b.valeur.as_str(), b.pourcent), ("42\u{202F}%", Some(42.0)));
        let h = rendu(&reg("actor.vitals.health.current"), Some(&s));
        assert_eq!(h.niveau, Niveau::Alerte, "santé sous 10 %");
        assert_eq!(rendu(&reg("vehicle.state.flight.instruments.altitude"), Some(&s)).valeur, "15,3\u{202F}km");
        let g = rendu(&reg("vehicle.state.flight.state.gear"), Some(&s));
        assert_eq!((g.valeur.as_str(), g.niveau), ("Sortie…", Niveau::Attention));
        let m = rendu(&reg("vehicle.state.annunciators.misl"), Some(&s));
        assert!(m.clignote && m.niveau == Niveau::Alerte);
        assert_eq!(rendu(&reg("actor.vitals.gravity"), Some(&s)).valeur, "1,00\u{202F}g");
        // Organisation différente (autre version du jeu) : retrouvé par la fin du chemin.
        let autre = snap(&[("vehicle.shields.level", Val::Num(0.3))]);
        assert_eq!(rendu(&reg("vehicle.state.shields.level"), Some(&autre)).valeur, "30\u{202F}%");
        let a_pied = snap(&[("actor.vitals.health.current", Val::Num(100.0))]);
        assert_eq!(rendu(&reg("vehicle.state.name"), Some(&a_pied)).valeur, "Hors vaisseau");
        assert_eq!(rendu(&reg("weapons.preset_name"), Some(&a_pied)).valeur, "Hors pilotage");
        assert_eq!(rendu(&reg("actor.vitals.oxygen.current"), Some(&s)).valeur, "Non fourni");
        assert_eq!(rendu(&reg("vehicle.state.name"), None).niveau, Niveau::Absent);
    }

    #[test]
    fn valeurs_reelles_4_10_3() {
        // Extrait du diagnostic d'un Constellation Andromeda en 4.10.3 : pas de coque ni de boucliers.
        let s = snap(&[
            ("vehicle.state.name", Val::Text("RSI_Constellation_Andromeda_GS_960858779408".into())),
            ("vehicle.state.flight.state.gear", Val::Text("DEPLOYED".into())),
            ("actor.state.seat_name", Val::Text("RSI_Constellation_GS_Pilot_SCItem_SeatDashboard_960858779459".into())),
        ]);
        assert_eq!(rendu(&reg("vehicle.state.name"), Some(&s)).valeur, "RSI Constellation Andromeda GS");
        assert_eq!(rendu(&reg("actor.state.seat_name"), Some(&s)).valeur, "RSI Constellation GS Pilot");
        assert_eq!(rendu(&reg("vehicle.state.shields.level"), Some(&s)).valeur, "Non fourni");
        assert_eq!(rendu(&reg("vehicle.state.health"), Some(&s)).valeur, "Non fourni");
        assert_eq!(rendu(&reg("weapons.preset_name"), Some(&s)).valeur, "Hors pilotage");
    }

    #[test]
    fn seuils() {
        let s = snap(&[("actor.environment.ambient_radiation_rate", Val::Num(0.8)), ("actor.environment.breathable_atmosphere", Val::Bool(false))]);
        let mut r = reg("actor.environment.ambient_radiation_rate");
        assert_eq!(rendu(&r, Some(&s)).niveau, Niveau::Normal);
        r.alerte_sur = Some(0.5);
        assert_eq!(rendu(&r, Some(&s)).niveau, Niveau::Alerte);
        let mut a = reg("actor.environment.breathable_atmosphere");
        a.alerte_si = Some("faux");
        let x = rendu(&a, Some(&s));
        assert_eq!((x.valeur.as_str(), x.niveau), ("Toxique", Niveau::Alerte));
    }

    #[test]
    fn image_svg_valide() {
        let s = snap(&[("vehicle.state.health", Val::Num(0.66))]);
        let r = rendu(&reg("vehicle.state.health"), Some(&s));
        let img = svg(&r, false);
        assert!(crate::xml::parse_text(&img).is_ok(), "{img}");
        let url = data_url(&img);
        assert!(url.starts_with("data:image/svg+xml") && !url.contains('#') && !url.contains('"'));
        let r = Rendu { titre: "<&>".into(), valeur: "\"x\"".into(), pourcent: None, niveau: Niveau::Alerte, clignote: true };
        assert!(crate::xml::parse_text(&svg(&r, true)).is_ok());
    }
}

#[cfg(test)]
mod apercu {
    use super::*;
    /// `PASSERELLE_APERCU=<dossier> cargo test apercu` : écrit des touches d'exemple.
    /// `PASSERELLE_APERCU_EN=<dossier> cargo test apercu_anglais` : touches en anglais
    /// (valeurs d'une vraie partie en 4.10.3), pour les visuels du Marketplace.
    #[test]
    fn apercu_anglais() {
        let Ok(dir) = std::env::var("PASSERELLE_APERCU_EN") else { return };
        crate::i18n::forcer(true);
        let mut snap = crate::telemetrie::tests::snapshot_reel();
        snap.values.insert("actor.environment.ambient_radiation_rate".into(), crate::proto::Val::Num(0.82));
        snap.values.insert("vehicle.state.annunciators.misl".into(), crate::proto::Val::Text("MAJOR_ON".into()));
        snap.values.insert("vehicle.state.flight.instruments.speed".into(), crate::proto::Val::Num(1215.0));
        snap.values.insert("vehicle.state.flight.instruments.quantum_fuel".into(), crate::proto::Val::Num(0.18));
        let ex: &[(&str, Option<f64>)] = &[
            ("actor.vitals.health.current", None),
            ("vehicle.state.flight.instruments.hydrogen_fuel", None),
            ("vehicle.state.flight.instruments.quantum_fuel", None),
            ("actor.environment.ambient_radiation_rate", Some(0.5)),
            ("vehicle.state.annunciators.misl", None),
            ("weapons.countermeasures.DECOY.amount", None),
            ("vehicle.state.flight.state.gear", None),
            ("vehicle.state.flight.settings.ifcs_coupled.enabled", None),
            ("actor.state.uec_balance", None),
            ("vehicle.state.flight.instruments.speed", None),
            ("actor.vitals.thirst.current", None),
            ("weapons.pretes", None),
        ];
        let mut ecran = Vec::new();
        for (i, (chemin, sur)) in ex.iter().enumerate() {
            let r = rendu(&Reglages { chemin, titre: None, alerte_sous: None, alerte_sur: *sur, alerte_si: None }, Some(&snap));
            std::fs::write(format!("{dir}/tele{i:02}.svg"), svg(&r, false)).unwrap();
            ecran.push(feedback(&r, false));
        }
        std::fs::write(format!("{dir}/ecrans.json"), serde_json::Value::from(ecran).to_string()).unwrap();
    }

    #[test]
    fn apercu() {
        let Ok(dir) = std::env::var("PASSERELLE_APERCU") else { return };
        let ex = [
            Rendu { titre: "Santé".into(), valeur: "87".into(), pourcent: Some(87.0), niveau: Niveau::Normal, clignote: false },
            Rendu { titre: "Boucliers".into(), valeur: "18\u{202F}%".into(), pourcent: Some(18.0), niveau: Niveau::Attention, clignote: false },
            Rendu { titre: "Radiation".into(), valeur: "0,842".into(), pourcent: None, niveau: Niveau::Alerte, clignote: true },
            Rendu { titre: "Train".into(), valeur: "Sorti".into(), pourcent: None, niveau: Niveau::Normal, clignote: false },
            Rendu { titre: "Missile".into(), valeur: "ALERTE".into(), pourcent: None, niveau: Niveau::Alerte, clignote: false },
            Rendu { titre: "Vaisseau".into(), valeur: "AEGS Gladius".into(), pourcent: None, niveau: Niveau::Normal, clignote: false },
            Rendu { titre: "Couplé".into(), valeur: "Couplé".into(), pourcent: None, niveau: Niveau::Bon, clignote: false },
            Rendu { titre: "aUEC".into(), valeur: nombre(1254300.0, 0), pourcent: None, niveau: Niveau::Normal, clignote: false },
        ];
        for (i, r) in ex.iter().enumerate() {
            std::fs::write(format!("{dir}/t{i}.svg"), svg(r, false)).unwrap();
        }
    }
}
