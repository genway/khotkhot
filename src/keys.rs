//! Turns physical key events into presses and releases.

use crate::pack::Pack;
use crate::ui;
use std::collections::HashMap;
use std::sync::Arc;

/// Pack key names by scan code. Bit 8 marks extended keys.
#[rustfmt::skip]
const SCAN_CODES: [&str; 69] = [
    "", "esc", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "backspace",
    "tab", "q", "w", "e", "r", "t", "y", "u", "i", "o", "p", "[", "]", "enter",
    "ctrlLeft", "a", "s", "d", "f", "g", "h", "j", "k", "l", ";", "'", "`",
    "shiftLeft", "\\", "z", "x", "c", "v", "b", "n", "m", ",", ".", "/", "shiftRight",
    "*", "optionLeft", "space", "capsLock", "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10",
];
#[rustfmt::skip]
const EXTRA_CODES: [(u16, &str); 18] = [
    (0x4E, "+"), (0x57, "f11"), (0x58, "f12"), (0x11C, "enter"), (0x138, "optionRight"),
    (0x147, "home"), (0x148, "arrUp"), (0x149, "pgUp"), (0x14B, "arrLeft"), (0x14D, "arrRight"),
    (0x14F, "end"), (0x150, "arrDown"), (0x151, "pgDn"), (0x15B, "command"), (0x15C, "commandRight"),
    (0x11D, "ctrlRight"), (0x153, "delete"), (0x163, "fn"),
];

/// Keys have other names, places and signs on a Mac.
pub const MAC: bool = cfg!(target_os = "macos");
/// The names of Ctrl and of the key with the sign of the system.
pub const CTRL: &str = if MAC { "control" } else { "Ctrl" };
/// The key that begins most shortcuts, and its name.
pub const LEAD: (&str, &str) = if MAC { ("command", SYSTEM) } else { ("ctrlLeft", CTRL) };
pub const SYSTEM: &str = if MAC { "command" } else if cfg!(windows) { "Win" } else { "Super" };

/// What the knob on many keyboards sends for each step that it turns, and what volume keys send.
pub const VOLUME_DOWN: u16 = 0x12E;
pub const VOLUME_UP: u16 = 0x130;

/// The pack's name for a scan code, or None for its default sound.
pub fn name(scan: u16) -> Option<&'static str> {
    match SCAN_CODES.get(scan as usize) {
        Some(&name) if scan > 0 => Some(name),
        _ => EXTRA_CODES.iter().find(|(code, _)| *code == scan).map(|(_, name)| *name),
    }
}

pub fn scan(name: &str) -> u16 {
    let main = SCAN_CODES.iter().position(|key| *key == name).map(|i| i as u16);
    main.or_else(|| EXTRA_CODES.iter().find(|(_, key)| *key == name).map(|(code, _)| *code)).expect("known key")
}

/// Left to right position of a key, from -1 to 1. Letters, digits, Enter, Backspace, Tab and Space are as in src/audio.ts,
/// which centers all other keys. Here those follow their place on the drawn keyboard, on the scale from Q to P.
pub fn position(scan: u16) -> f32 {
    match name(scan) {
        Some("enter" | "backspace") => 1.0,
        Some("tab") => -1.0,
        Some("space") => 0.0,
        name => ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"]
            .iter()
            .find_map(|row| Some((2.0 * row.find(name?)? as f32 - row.len() as f32 + 1.0) / 10.0))
            .unwrap_or_else(|| place(scan)),
    }
}

fn place(scan: u16) -> f32 {
    let center = |scan| ui::key_area(0, scan).map(|area| area.x + area.w / 2.0);
    match (center(scan), center(self::scan("q")), center(self::scan("p"))) {
        (Some(x), Some(q), Some(p)) => ((x - q) / (p - q) * 1.8 - 0.9).clamp(-1.0, 1.0),
        // The key beside the left Shift of European keyboards.
        _ if scan == 0x56 => -1.0,
        // The number pad and the keys beside it.
        _ => 1.0,
    }
}

struct Held {
    pack: Arc<Pack>,
    time: u32,
}

/// Tracks held keys so that repeats are silent and every release matches its press.
#[derive(Default)]
pub struct Typist {
    held: HashMap<u16, Held>,
}

impl Typist {
    /// Returns the pack to play. `pack` is None while sounds are off.
    pub fn key(&mut self, scan: u16, down: bool, time: u32, pack: Option<&Arc<Pack>>) -> Option<Arc<Pack>> {
        if !down {
            // A key held across a pack change keeps its original release sound.
            return self.held.remove(&scan).filter(|_| pack.is_some()).map(|held| held.pack);
        }
        if let Some(held) = self.held.get_mut(&scan) {
            // Auto-repeat arrives at least once a second. A longer gap means the release
            // was lost, for example when Win+L or a UAC prompt took the keyboard.
            if time.wrapping_sub(held.time) < 1100 {
                held.time = time;
                return None;
            }
        }
        let pack = pack?;
        self.held.insert(scan, Held { pack: pack.clone(), time });
        Some(pack.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_are_silent_and_lost_releases_recover() {
        let pack = Arc::new(Pack::load("topre"));
        let mut typist = Typist::default();
        let mut key = |scan, down, time, on: bool| typist.key(scan, down, time, on.then_some(&pack)).is_some();
        assert!(key(0x1E, true, 0, true));
        assert!(!key(0x1E, true, 500, true) && !key(0x1E, true, 530, true), "repeat");
        assert!(key(0x1E, false, 600, true));
        assert!(!key(0x1E, false, 610, true), "stray release");
        assert!(key(0x26, true, u32::MAX - 100, true));
        assert!(key(0x26, true, 2000, true), "lost release, across the clock wrapping");
        assert!(!key(0x26, false, 2100, false) && !key(0x26, true, 2200, false), "paused");
        assert!(key(0x26, true, 2300, true), "resumed");
    }

    #[test]
    fn scan_codes_match_pack_names() {
        let names = [name(0x11C), name(0x35), name(0x44), name(0x152), name(0)];
        assert_eq!(names, [Some("enter"), Some("/"), Some("f10"), None, None]);
        assert_eq!((scan("space"), scan("arrUp")), (0x39, 0x148));
    }

    /// What https://clackety.dev plays in the left and right channel for each key, measured on 2026-12-22, before its width of 0.6.
    #[test]
    fn keys_sound_from_where_the_website_plays_them() {
        #[rustfmt::skip]
        let website = [
            ("1", -0.9), ("2", -0.7), ("3", -0.5), ("4", -0.3), ("5", -0.1), ("6", 0.1), ("7", 0.3), ("8", 0.5), ("9", 0.7), ("0", 0.9),
            ("q", -0.9), ("w", -0.7), ("e", -0.5), ("r", -0.3), ("t", -0.1), ("y", 0.1), ("u", 0.3), ("i", 0.5), ("o", 0.7), ("p", 0.9),
            ("a", -0.8), ("s", -0.6), ("d", -0.4), ("f", -0.2), ("g", 0.0), ("h", 0.2), ("j", 0.4), ("k", 0.6), ("l", 0.8),
            ("z", -0.6), ("x", -0.4), ("c", -0.2), ("v", 0.0), ("b", 0.2), ("n", 0.4), ("m", 0.6),
            ("tab", -1.0), ("backspace", 1.0), ("enter", 1.0), ("space", 0.0),
        ];
        for (key, side) in website {
            assert!((position(scan(key)) - side).abs() < 1e-6, "{key}: {}", position(scan(key)));
        }
        let front = if MAC { "fn ctrlLeft optionLeft command space commandRight" } else { "command optionLeft space optionRight fn ctrlRight" };
        for row in ["esc f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12", "shiftLeft , . / shiftRight arrUp", front] {
            let sides: Vec<f32> = row.split(' ').map(|key| position(scan(key))).collect();
            assert!(sides.is_sorted() && sides[0] < -0.8 && (sides[sides.len() - 1] == 1.0 || MAC), "{row}: {sides:?}");
        }
        assert_eq!([0x4D, 0x11C, 0x153, 0x56].map(position), [1.0, 1.0, 1.0, -1.0], "keys that are not drawn");
    }
}
