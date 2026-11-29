//! Langue de l'interface : français, ou anglais pour toute autre langue de
//! l'application Stream Deck. Les textes sont écrits en français dans le code
//! et traduits au moment de l'affichage.

use std::sync::atomic::{AtomicBool, Ordering};

static ANGLAIS: AtomicBool = AtomicBool::new(false);

/// Lit `application.language` dans l'argument `-info` du logiciel Stream Deck.
pub fn init(info_json: &str) {
    let langue = serde_json::from_str::<serde_json::Value>(info_json)
        .ok()
        .and_then(|v| v["application"]["language"].as_str().map(str::to_string))
        .unwrap_or_else(|| "fr".into());
    ANGLAIS.store(!langue.starts_with("fr"), Ordering::Relaxed);
}

pub fn anglais() -> bool {
    #[cfg(test)]
    if let Some(v) = FORCE.with(|f| f.get()) {
        return v;
    }
    ANGLAIS.load(Ordering::Relaxed)
}

#[cfg(test)]
thread_local!(static FORCE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) });

/// Langue imposée pour le fil de test courant seulement.
#[cfg(test)]
pub fn forcer(anglais: bool) {
    FORCE.with(|f| f.set(Some(anglais)));
}

/// Texte traduit si l'interface est en anglais (inchangé sinon, ou s'il est inconnu).
pub fn t(fr: &str) -> String {
    if !anglais() {
        return fr.to_string();
    }
    if let Some(n) = fr.strip_prefix("Pavé ") {
        return format!("Num {n}");
    }
    en(fr).map_or_else(|| fr.to_string(), str::to_string)
}

fn en(fr: &str) -> Option<&'static str> {
    Some(match fr {
        // États et messages des touches
        "Choisir" => "Choose",
        "Introuvable" => "Not found",
        "Non assignée" => "Unbound",
        "Molette" => "Dial",
        "Lecture…" => "Reading…",
        "Erreur" => "Error",
        "Télémétrie" => "Telemetry",
        "Hors jeu" => "No game",
        "Non fourni" => "Not provided",
        "Hors vaisseau" => "Not aboard",
        "Hors pilotage" => "Not piloting",
        "Hors tourelle" => "Not in turret",
        "Attention" => "Caution",
        "ALERTE" => "WARNING",
        "Oui" => "Yes",
        "Non" => "No",
        "Autres valeurs reçues du jeu" => "Other values sent by the game",
        "Manette" => "Gamepad",
        // Événements
        "Événement" => "Event",
        "Dernier événement (mort, à terre, siège…)" => "Last event (death, downed, seat…)",
        "Mort" => "Dead",
        "À terre" => "Downed",
        "Apparition" => "Spawned",
        "Réapparition" => "Respawned",
        "Debout" => "Standing",
        // Groupes
        "Personnage" => "Character",
        "Environnement" => "Environment",
        "Vaisseau" => "Ship",
        "Vol" => "Flight",
        "Aides de vol" => "Flight assists",
        "Alimentation" => "Power",
        "Voyants d'alerte" => "Warning lights",
        "Armes" => "Weapons",
        "Événements" => "Events",
        // Personnage
        "Santé" => "Health",
        "Oxygène" => "Oxygen",
        "Faim" => "Hunger",
        "Soif" => "Thirst",
        "Temp. corps" => "Body temp.",
        "Température corporelle" => "Body temperature",
        "Pouls" => "Heart rate",
        "Rythme cardiaque" => "Heart rate",
        "Intoxication" => "Intoxication",
        "Niveau d'intoxication" => "Intoxication level",
        "Gravité" => "Gravity",
        "Gravité locale" => "Local gravity",
        "Pression" => "Pressure",
        "Pression ambiante" => "Ambient pressure",
        "Posture" => "Stance",
        "Posture (à pied, EVA, assis)" => "Stance (on foot, EVA, seated)",
        "À pied" => "On foot",
        "Assis" => "Seated",
        "Rôle" => "Role",
        "Rôle à bord" => "Crew role",
        "Pilote" => "Pilot",
        "Tireur" => "Gunner",
        "Équipage" => "Crew",
        "Siège" => "Seat",
        "Siège occupé" => "Current seat",
        "Solde aUEC" => "aUEC balance",
        // Environnement
        "Radiation" => "Radiation",
        "Radiation ambiante" => "Ambient radiation",
        "Temp. ext." => "Ext. temp.",
        "Température extérieure" => "External temperature",
        "Air" => "Air",
        "Atmosphère respirable" => "Breathable atmosphere",
        "Respirable" => "Breathable",
        "Toxique" => "Toxic",
        // Vaisseau
        "Nom du vaisseau" => "Ship name",
        "Modèle" => "Model",
        "Modèle du vaisseau" => "Ship model",
        "Constructeur" => "Manufacturer",
        "Type" => "Type",
        "Type de véhicule" => "Vehicle type",
        "Terrestre" => "Ground",
        "Gravlev" => "Gravlev",
        "Bateau" => "Boat",
        "Coque" => "Hull",
        "Intégrité de la coque" => "Hull integrity",
        "Boucliers" => "Shields",
        "Boucliers (global)" => "Shields (overall)",
        "Bouclier 1" => "Shield 1",
        "Bouclier 2" => "Shield 2",
        "Bouclier 3" => "Shield 3",
        "Bouclier 4" => "Shield 4",
        "Bouclier, face 1" => "Shield, face 1",
        "Bouclier, face 2" => "Shield, face 2",
        "Bouclier, face 3" => "Shield, face 3",
        "Bouclier, face 4" => "Shield, face 4",
        "Mode" => "Mode",
        "Mode maître (NAV / SCM)" => "Master mode (NAV / SCM)",
        "Furtif" => "Stealth",
        "Quantum" => "Quantum",
        "Saut quantique prêt" => "Quantum drive spooled",
        "Prêt" => "Ready",
        "Lumières" => "Lights",
        "Allumées" => "On",
        "Éteintes" => "Off",
        "Portes" => "Doors",
        "Ouvertes" => "Open",
        "Fermées" => "Closed",
        "Verrou" => "Lock",
        "Verrouillage des portes" => "Door lock",
        "Verrouillé" => "Locked",
        "Ouvert" => "Unlocked",
        // Vol
        "Vitesse" => "Speed",
        "Hydrogène" => "Hydrogen",
        "Carburant hydrogène" => "Hydrogen fuel",
        "Carburant quantique" => "Quantum fuel",
        "Accélération (G)" => "G-force",
        "Boost" => "Boost",
        "Réserve de boost" => "Boost reserve",
        "Boost enclenché" => "Boost engaged",
        "Réserve de boost critique" => "Boost reserve critical",
        "Actif" => "Active",
        "Critique" => "Critical",
        "Altitude" => "Altitude",
        "Alt. radar" => "Radar alt.",
        "Altitude radar (sol)" => "Radar altitude (ground)",
        "V. vert." => "Vert. speed",
        "Vitesse verticale" => "Vertical speed",
        "Densité" => "Density",
        "Densité atmosphérique" => "Atmospheric density",
        "Cap" => "Heading",
        "Posé" => "Landed",
        "Posé au sol" => "Landed",
        "En vol" => "Flying",
        "Train" => "Gear",
        "Train d'atterrissage" => "Landing gear",
        "Rentré" => "Retracted",
        "Sortie…" => "Deploying…",
        "Sorti" => "Deployed",
        "Rentrée…" => "Retracting…",
        "Config." => "Config.",
        "Transformation (ailes…)" => "Transformation (wings…)",
        // Aides de vol
        "Couplé" => "Coupled",
        "Mode couplé" => "Coupled mode",
        "Découplé" => "Decoupled",
        "ESP (précision de visée)" => "ESP (precision aiming)",
        "Comp. grav." => "Grav. comp.",
        "Compensation de gravité" => "Gravity compensation",
        "Croisière" => "Cruise",
        "Mode croisière" => "Cruise mode",
        "Limiteur" => "Limiter",
        "Limiteur de vitesse" => "Speed limiter",
        "Assist." => "Assist",
        "Assistance de proximité" => "Proximity assist",
        "Atterr." => "Landing",
        "Assistance à l'atterrissage" => "Landing assist",
        "Stabilité" => "Stability",
        "Vent" => "Wind",
        "Compensation du vent" => "Wind compensation",
        "IFCS (contrôle de vol)" => "IFCS (flight control)",
        "Coupé" => "Off",
        "Trajectoire" => "Trajectory",
        "Prédiction de trajectoire" => "Course prediction",
        "Vision" => "Vision",
        "Amplification de lumière" => "Light amplification",
        // Alimentation
        "Centrales" => "Power plants",
        "Centrales électriques" => "Power plants",
        "Moteurs" => "Engines",
        "Refroid." => "Coolers",
        "Refroidisseurs" => "Coolers",
        "Survie" => "Life support",
        "Support de vie" => "Life support",
        "Générateurs de gravité" => "Gravity generators",
        "Capteurs" => "Sensors",
        "Gén. bouc." => "Shield gen.",
        "Générateurs de boucliers" => "Shield generators",
        "Émet. bouc." => "Shield emit.",
        "Émetteurs de boucliers" => "Shield emitters",
        "Marche" => "On",
        "Arrêt" => "Off",
        // Voyants
        "Alim." => "Power",
        "Voyant alimentation" => "Power warning",
        "Voyant armes" => "Weapons warning",
        "Propuls." => "Thrusters",
        "Voyant propulseurs" => "Thrusters warning",
        "Voyant boucliers" => "Shields warning",
        "Voyant refroidissement" => "Cooling warning",
        "Voyant moteur quantique" => "Quantum drive warning",
        "Radar" => "Radar",
        "Voyant radar" => "Radar warning",
        "Proximité" => "Proximity",
        "Voyant proximité" => "Proximity warning",
        "Impact" => "Hit",
        "Voyant impact" => "Hit warning",
        "Missile" => "Missile",
        "Alerte missile" => "Missile warning",
        // Armes
        "Préréglage" => "Preset",
        "Préréglage d'armes" => "Weapon preset",
        "Armes prêtes" => "Weapons ready",
        "Armes prêtes à tirer (sur le total)" => "Weapons ready to fire (of total)",
        "Armes alim." => "Weapons pwr.",
        "Armes alimentées (sur le total)" => "Powered weapons (of total)",
        "Leurres" => "Decoys",
        "Leurres restants" => "Decoys left",
        "Brouilleurs" => "Noise",
        "Brouilleurs restants" => "Noise countermeasures left",
        "Cardans" => "Gimbals",
        "Cardans verrouillés" => "Gimbals locked",
        "Verrouillés" => "Locked",
        "Libres" => "Free",
        "Tir alterné" => "Staggered fire",
        // Touches
        "Maj G" => "L-Shift",
        "Maj D" => "R-Shift",
        "Ctrl G" => "L-Ctrl",
        "Ctrl D" => "R-Ctrl",
        "Échap" => "Esc",
        "Espace" => "Space",
        "Entrée" => "Enter",
        "Retour arr." => "Backspace",
        "Verr. Maj" => "Caps Lock",
        "Verr. Num" => "Num Lock",
        "Arrêt défil" => "Scroll Lock",
        "Impr. écran" => "Print Screen",
        "Début" => "Home",
        "Fin" => "End",
        "Page ↑" => "Page Up",
        "Page ↓" => "Page Down",
        "Inser" => "Ins",
        "Suppr" => "Del",
        "Clic gauche" => "Left click",
        "Clic droit" => "Right click",
        "Clic molette" => "Middle click",
        "Souris 4" => "Mouse 4",
        "Souris 5" => "Mouse 5",
        "Clic G+D" => "Left+Right click",
        "Molette ↑" => "Wheel ↑",
        "Molette ↓" => "Wheel ↓",
        "Win G" => "L-Win",
        "Win D" => "R-Win",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque texte du catalogue de télémétrie et des touches a sa traduction.
    #[test]
    fn tout_est_traduit() {
        let mut manquants = Vec::new();
        for c in crate::affichage::CHAMPS {
            for s in [c.court, c.libelle, c.groupe] {
                if en(s).is_none() && !s.is_ascii() {
                    manquants.push(s);
                }
            }
        }
        assert!(manquants.is_empty(), "sans traduction : {manquants:?}");
    }

    #[test]
    fn interface_en_anglais() {
        use crate::affichage::{Reglages, rendu, nombre};
        use crate::proto::Val;
        forcer(true);
        let snap = crate::telemetrie::Snapshot {
            connected: true,
            values: [("vehicle.state.shields.level".to_string(), Val::Num(0.3)), ("actor.state.uec_balance".to_string(), Val::Num(646685.0))]
                .into_iter()
                .collect(),
            events: vec![],
        };
        let r = |c| Reglages { chemin: c, titre: None, alerte_sous: None, alerte_sur: None, alerte_si: None };
        let b = rendu(&r("vehicle.state.shields.level"), Some(&snap));
        assert_eq!((b.titre.as_str(), b.valeur.as_str()), ("Shields", "30%"));
        assert_eq!(rendu(&r("actor.state.uec_balance"), Some(&snap)).valeur, "646,685");
        assert_eq!(rendu(&r("vehicle.state.health"), Some(&snap)).valeur, "Not provided");
        assert_eq!(nombre(-1.5, 1), "-1.5");
        assert_eq!(crate::keys::display("lshift+np_7"), "L-Shift + Num 7");
        forcer(false);
        assert_eq!(crate::keys::display("lshift+np_7"), "Maj G + Pavé 7");
    }
}
