//! Envoi des entrées au système (SendInput, en scancodes) et lecture de la
//! disposition du clavier pour l'affichage.

use crate::keys::{Key, MouseButton};

/// Destination des entrées simulées (remplaçable dans les tests).
pub trait Sink: Send {
    fn key(&mut self, key: Key, down: bool);
    fn button(&mut self, button: MouseButton, down: bool);
    fn wheel(&mut self, delta: i32);
}

pub struct SystemSink;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::mem::size_of;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, WHEEL_DELTA};

    fn send(input: INPUT) {
        // SAFETY : un seul INPUT valide, taille correcte.
        unsafe {
            SendInput(1, &input, size_of::<INPUT>() as i32);
        }
    }

    pub fn key(key: Key, down: bool) {
        let up = if down { 0 } else { KEYEVENTF_KEYUP };
        let ki = if key.is_pause() {
            KEYBDINPUT { wVk: VK_PAUSE, wScan: 0, dwFlags: up, time: 0, dwExtraInfo: 0 }
        } else {
            let ext = if key.extended() { KEYEVENTF_EXTENDEDKEY } else { 0 };
            KEYBDINPUT { wVk: 0, wScan: key.scancode(), dwFlags: KEYEVENTF_SCANCODE | ext | up, time: 0, dwExtraInfo: 0 }
        };
        send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
    }

    fn mouse(flags: u32, data: i32) {
        let mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 };
        send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } });
    }

    pub fn button(b: MouseButton, down: bool) {
        let (flags, data) = match (b, down) {
            (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
            (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
            (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
            (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
            (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
            (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
            (MouseButton::X1, true) => (MOUSEEVENTF_XDOWN, 1),
            (MouseButton::X1, false) => (MOUSEEVENTF_XUP, 1),
            (MouseButton::X2, true) => (MOUSEEVENTF_XDOWN, 2),
            (MouseButton::X2, false) => (MOUSEEVENTF_XUP, 2),
        };
        mouse(flags, data);
    }

    pub fn wheel(delta: i32) {
        mouse(MOUSEEVENTF_WHEEL, delta * WHEEL_DELTA as i32);
    }

    pub fn layout_char(key: Key) -> Option<String> {
        // SAFETY : appels Win32 sans pointeur conservé.
        unsafe {
            let hwnd = GetForegroundWindow();
            let tid = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
            let hkl = GetKeyboardLayout(tid);
            let scan = key.scancode() as u32 | if key.extended() { 0xE000 } else { 0 };
            let vk = MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, hkl);
            if vk == 0 {
                return None;
            }
            let ch = MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR, hkl) & 0x7FFF;
            char::from_u32(ch).filter(|c| !c.is_control()).map(|c| c.to_uppercase().collect())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn key(_: Key, _: bool) {}
    pub fn button(_: MouseButton, _: bool) {}
    pub fn wheel(_: i32) {}
    pub fn layout_char(_: Key) -> Option<String> {
        None
    }
}

impl Sink for SystemSink {
    fn key(&mut self, key: Key, down: bool) {
        imp::key(key, down)
    }
    fn button(&mut self, button: MouseButton, down: bool) {
        imp::button(button, down)
    }
    fn wheel(&mut self, delta: i32) {
        imp::wheel(delta)
    }
}

/// Caractère produit par une touche avec la disposition active (« Q » pour
/// la touche « a » de Star Citizen sur un clavier AZERTY).
pub fn layout_char(key: Key) -> Option<String> {
    // Les chiffres restent des chiffres (sur AZERTY la touche « 1 » donne « & »).
    if (0x02..=0x0B).contains(&key.dik) {
        return Some(if key.dik == 0x0B { "0".into() } else { (key.dik - 1).to_string() });
    }
    imp::layout_char(key)
}
