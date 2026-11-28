//! Son de clic (wav ou mp3) via MCI, sur un fil dédié pour ne jamais bloquer.

use std::sync::mpsc::{Sender, channel};

#[derive(Clone)]
pub struct Son {
    tx: Sender<String>,
}

impl Son {
    pub fn start() -> Self {
        let (tx, rx) = channel::<String>();
        std::thread::Builder::new()
            .name("passerelle-son".into())
            .spawn(move || {
                let mut ouverts: Vec<String> = Vec::new();
                for path in rx {
                    imp::play(&path, &mut ouverts);
                }
            })
            .expect("fil du son");
        Self { tx }
    }

    pub fn play(&self, path: &str) {
        if !path.trim().is_empty() {
            let _ = self.tx.send(path.to_string());
        }
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Media::Multimedia::mciSendStringW;

    fn mci(cmd: &str) -> u32 {
        let w: Vec<u16> = cmd.encode_utf16().chain(Some(0)).collect();
        // SAFETY : chaîne terminée par zéro, pas de tampon de retour.
        unsafe { mciSendStringW(w.as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut()) }
    }

    /// Chaque fichier est ouvert une fois (alias son0, son1…) puis rejoué.
    pub fn play(path: &str, ouverts: &mut Vec<String>) {
        if !std::path::Path::new(path).is_file() {
            return;
        }
        let idx = match ouverts.iter().position(|p| p == path) {
            Some(i) => i,
            None => {
                if ouverts.len() >= 16 {
                    for i in 0..ouverts.len() {
                        mci(&format!("close son{i}"));
                    }
                    ouverts.clear();
                }
                let i = ouverts.len();
                if mci(&format!("open \"{path}\" type mpegvideo alias son{i}")) != 0 {
                    return;
                }
                ouverts.push(path.to_string());
                i
            }
        };
        mci(&format!("play son{idx} from 0"));
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn play(_: &str, _: &mut Vec<String>) {}
}
