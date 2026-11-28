//! Construction du catalogue à partir d'une installation, avec cache disque.
//!
//! Lire Data.p4k (plus de 100 Go) n'est nécessaire qu'après une mise à jour
//! du jeu : le résultat est mis en cache et réutilisé tant que l'archive,
//! le profil du joueur et la langue ne changent pas.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::catalogue::{self, Catalogue, SCHEMA};
use crate::install::{Install, mtime};
use crate::p4k::P4k;
use crate::xml;

const PROFILE_PATH: &str = "Data/Libs/Config/defaultProfile.xml";

fn ini_path(lang: &str) -> String {
    format!("Data/Localization/{lang}/global.ini")
}

/// Fichier de traduction posé par le joueur (traductions communautaires).
fn local_ini(install: &Install, lang: &str) -> PathBuf {
    install.dir.join("data").join("Localization").join(lang).join("global.ini")
}

pub fn language(install: &Install, wanted: &str) -> String {
    if wanted != "auto" {
        return wanted.to_ascii_lowercase();
    }
    std::fs::read(install.user_cfg())
        .ok()
        .and_then(|b| catalogue::language_from_user_cfg(&catalogue::decode_text(&b)))
        .unwrap_or_else(|| "english".into())
}

/// Empreinte des sources : taille et date de Data.p4k, dates du profil
/// joueur et de la traduction locale.
pub fn signature(install: &Install, lang: &str) -> String {
    let size = std::fs::metadata(&install.p4k).map_or(0, |m| m.len());
    let maps = install.actionmaps().map_or(0, |p| mtime(&p));
    format!(
        "{SCHEMA}|{size}|{}|{maps}|{lang}|{}",
        mtime(&install.p4k),
        mtime(&local_ini(install, lang))
    )
}

fn cache_path(dir: &Path, install: &Install) -> PathBuf {
    dir.join(format!("catalogue-{}.json", install.channel.to_ascii_lowercase()))
}

pub struct Loaded {
    pub catalogue: Catalogue,
    pub from_cache: bool,
    pub millis: u128,
}

pub fn load(install: &Install, wanted_lang: &str, cache_dir: &Path) -> io::Result<Loaded> {
    let start = Instant::now();
    let lang = language(install, wanted_lang);
    let sig = signature(install, &lang);
    let cache = cache_path(cache_dir, install);

    if let Ok(text) = std::fs::read_to_string(&cache)
        && let Ok(mut c) = serde_json::from_str::<Catalogue>(&text)
        && c.schema == SCHEMA
        && c.signature == sig
    {
        c.reindex();
        return Ok(Loaded { catalogue: c, from_cache: true, millis: start.elapsed().as_millis() });
    }

    let mut c = build(install, &lang)?;
    c.signature = sig;
    if let Ok(text) = serde_json::to_string(&c) {
        let tmp = cache.with_extension("tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(tmp, &cache);
        }
    }
    Ok(Loaded { catalogue: c, from_cache: false, millis: start.elapsed().as_millis() })
}

fn build(install: &Install, lang: &str) -> io::Result<Catalogue> {
    let mut archive = P4k::open(&install.p4k)?;
    let lang_ini = ini_path(lang);
    let en_ini = ini_path("english");
    // Si la langue est l'anglais, une seule recherche suffit (indice 1 = indice 2).
    let mut found = archive.find(&[PROFILE_PATH, &lang_ini, &en_ini])?;
    if lang == "english" {
        found[2] = found[1].clone();
    }

    let profile_entry = found[0]
        .as_ref()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "defaultProfile.xml absent de Data.p4k"))?;
    let root = xml::parse_any(&archive.read(profile_entry)?)?;
    let (modes, mut actions) = catalogue::parse_profile(&root);
    if actions.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "aucune action dans defaultProfile.xml"));
    }

    if let Some(path) = install.actionmaps() {
        match std::fs::read(&path).map(|b| xml::parse_text(&catalogue::decode_text(&b))) {
            Ok(Ok(user)) => catalogue::apply_rebinds(&mut actions, &catalogue::parse_user_rebinds(&user)),
            Ok(Err(e)) | Err(e) => crate::log!("actionmaps.xml illisible : {e}"),
        }
    }

    // Traduction : fichier local du joueur, sinon l'archive ; l'anglais complète les trous.
    let wanted = catalogue::wanted_keys(&actions);
    let mut read_ini = |idx: usize| -> Option<String> {
        let e = found[idx].as_ref()?;
        archive.read(e).ok().map(|b| catalogue::decode_text(&b))
    };
    let english = read_ini(2).map(|t| catalogue::parse_global_ini(&t, &wanted)).unwrap_or_default();
    let primary: HashMap<String, String> = if lang == "english" {
        HashMap::new()
    } else {
        std::fs::read(local_ini(install, lang))
            .ok()
            .map(|b| catalogue::decode_text(&b))
            .or_else(|| read_ini(1))
            .map(|t| catalogue::parse_global_ini(&t, &wanted))
            .unwrap_or_default()
    };
    catalogue::localize(&mut actions, &primary, &english);

    let mut c = Catalogue {
        schema: SCHEMA,
        channel: install.channel.clone(),
        version: install.version.clone(),
        language: lang.to_string(),
        modes: modes.into_iter().collect(),
        actions,
        ..Default::default()
    };
    c.reindex();
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Installation complète simulée : Data.p4k (zstd + AES), profil joueur,
    /// user.cfg en français, traduction communautaire posée par le joueur.
    #[test]
    fn bout_en_bout() {
        let profile_xml = match std::env::var("PASSERELLE_PROFIL") {
            Ok(p) => std::fs::read_to_string(p).unwrap(),
            Err(_) => r#"<profile><ActivationModes>
                <ActivationMode name="tap" onPress="0" onHold="0" onRelease="1" releaseTriggerThreshold="0.25"/>
                <ActivationMode name="press" onPress="1" onHold="0" onRelease="0"/></ActivationModes>
                <actionmap name="spaceship_movement" UILabel="@ui_CGSpaceFlightCockpit" UICategory="@ui_CCSpaceFlight">
                <action name="v_toggle_landing_system" activationMode="tap" keyboard="n" UILabel="@ui_CIToggleLandingSystem"/>
                <action name="v_toggle_qdrive_engagement" activationMode="press" keyboard="b" UILabel="@ui_CIToggleQuantum"/>
                </actionmap></profile>"#
                .to_string(),
        };
        let tree = xml::parse_text(&profile_xml).unwrap();
        let binary = crate::cryxml::tests::encode(&tree);
        let en = b"ui_CIToggleLandingSystem=Landing System (Toggle)\nui_CCSpaceFlight=Flight\n".to_vec();
        let fr_p4k = "ui_CIToggleLandingSystem=Train (archive)\n".as_bytes().to_vec();

        let root = std::env::temp_dir().join(format!("passerelle-e2e-{}", std::process::id()));
        let live = root.join("StarCitizen").join("LIVE");
        let prof = live.join("user/client/0/Profiles/default");
        let loc = live.join("data/Localization/french_(france)");
        std::fs::create_dir_all(&prof).unwrap();
        std::fs::create_dir_all(&loc).unwrap();
        let archive = crate::p4k::tests::build_zip64(&[
            ("Data\\Objects\\autre.xml", b"rien".to_vec(), false, false),
            ("Data\\Libs\\Config\\defaultProfile.xml", binary, true, true),
            ("Data\\Localization\\english\\global.ini", en, true, false),
            ("Data\\Localization\\french_(france)\\global.ini", fr_p4k, true, true),
        ]);
        std::fs::write(live.join("Data.p4k"), archive).unwrap();
        std::fs::write(live.join("user.cfg"), "g_language = french_(france)\n").unwrap();
        // Traduction communautaire en UTF-8 avec BOM : prioritaire sur l'archive.
        std::fs::write(loc.join("global.ini"), "\u{feff}ui_CIToggleLandingSystem=Train d'atterrissage\n").unwrap();
        std::fs::write(
            prof.join("actionmaps.xml"),
            r#"<ActionMaps><ActionProfiles profileName="default"><actionmap name="spaceship_movement">
               <action name="v_toggle_landing_system"><rebind input="kb1_lalt+n"/></action>
               </actionmap></ActionProfiles></ActionMaps>"#,
        )
        .unwrap();

        let inst = Install::from_channel_dir("LIVE", live.clone()).unwrap();
        let cache = root.join("cache");
        std::fs::create_dir_all(&cache).unwrap();

        let first = load(&inst, "auto", &cache).unwrap();
        assert!(!first.from_cache);
        let c = &first.catalogue;
        assert_eq!(c.language, "french_(france)");
        let gear = c.get("spaceship_movement/v_toggle_landing_system").expect("train trouvé");
        assert_eq!(gear.label, "Train d'atterrissage");
        assert_eq!(gear.keyboard.as_deref(), Some("lalt+n"));
        eprintln!("{} fonctions lues en {} ms", c.actions.len(), first.millis);

        // Second chargement : servi par le cache.
        let second = load(&inst, "auto", &cache).unwrap();
        assert!(second.from_cache);
        assert_eq!(second.catalogue.actions, c.actions);
        assert!(second.catalogue.get("SPACESHIP_MOVEMENT/v_toggle_landing_system").is_some());

        // Profil joueur modifié : le cache est invalidé.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        std::fs::write(
            prof.join("actionmaps.xml"),
            r#"<ActionMaps><ActionProfiles><actionmap name="spaceship_movement">
               <action name="v_toggle_landing_system"><rebind input="kb1_g"/></action>
               </actionmap></ActionProfiles></ActionMaps>"#,
        )
        .unwrap();
        let third = load(&inst, "auto", &cache).unwrap();
        assert!(!third.from_cache);
        assert_eq!(third.catalogue.get("spaceship_movement/v_toggle_landing_system").unwrap().keyboard.as_deref(), Some("g"));

        // Langue imposée : anglais.
        let en = load(&inst, "english", &cache).unwrap();
        assert_eq!(en.catalogue.get("spaceship_movement/v_toggle_landing_system").unwrap().label, "Landing System (Toggle)");
        std::fs::remove_dir_all(root).ok();
    }
}
