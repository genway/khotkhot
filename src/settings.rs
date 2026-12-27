//! Saved choices.

use crate::corners;
use crate::dials::Dials;
use crate::keys::MAC;
use crate::ui::{KEYBOARDS, LOOKS, THEMES, Theme};

#[cfg_attr(windows, path = "settings/windows.rs")]
#[cfg_attr(unix, path = "settings/unix.rs")]
mod store;

pub use store::{adopt, transparency};
use store::{HOME, read_number, read_text, write_number, write_text};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flag {
    Stereo,
    Room,
    Follow,
    Vary,
    Release,
    Even,
    Startup,
    Minimize,
    Close,
    Shortcut,
    Ding,
    Passwords,
    Mouse,
    Headphones,
    Calls,
    Music,
}

pub struct Choice {
    pub flag: Flag,
    /// Registry value name.
    key: &'static str,
    default: bool,
    pub title: &'static str,
    pub detail: &'static str,
}

const fn choice(flag: Flag, key: &'static str, default: bool, title: &'static str, detail: &'static str) -> Choice {
    Choice { flag, key, default, title, detail }
}

/// In the order of `Flag`. `SWITCHES` says where the settings show them.
#[rustfmt::skip]
pub const CHOICES: [Choice; 16] = [
    choice(Flag::Stereo, "Stereo", false, "Stereo", "Wide sound that fills both speakers"),
    choice(Flag::Room, "Room", false, "Room sound", "The soft echo of a real desk and room"),
    choice(Flag::Follow, "Follow", true, "Follow key position", "Left keys play left, right keys play right"),
    choice(Flag::Vary, "Vary", false, "Vary every press", "Each press sounds a little different"),
    choice(Flag::Release, "Release", true, "Key release sounds", "The second click when a key comes back up"),
    choice(Flag::Even, "Even", false, "Even loudness", "Makes all keyboards about equally loud"),
    choice(Flag::Startup, "", false, if cfg!(windows) { "Start with Windows" } else { "Start at sign-in" }, if MAC { "Opens quietly in the menu bar" } else { "Opens quietly in the tray" }),
    choice(Flag::Minimize, "MinimizeToTray", true, if MAC { "Minimize to the menu bar" } else { "Minimize to the tray" }, if MAC { "Leaves the Dock free" } else { "Leaves the taskbar free" }),
    choice(Flag::Close, "CloseToTray", true, "Keep running when closed", if MAC { "Quit from the icon in the menu bar instead" } else { "Quit from the tray icon instead" }),
    choice(Flag::Shortcut, "Shortcut", true, "Keyboard shortcuts", if MAC { "⌥⇧K turns sounds on or off, ⌥⇧ with Page Up or Down changes the sound" } else { "Alt+Shift+K turns sounds on or off, Alt+Shift+PgUp or PgDn changes them" }),
    choice(Flag::Ding, "MuteDing", true, "Mute the Windows error sound", "No ding when there is nowhere to type"),
    choice(Flag::Passwords, "Passwords", false, "Quiet in password fields", "Stays silent while you type a password"),
    choice(Flag::Mouse, "Mouse", false, "Mouse sounds", "Buttons and wheel, from their place on the screen"),
    choice(Flag::Headphones, "Headphones", false, "Only with headphones", "Silent while the sound goes to speakers"),
    choice(Flag::Calls, "Calls", false, "Quiet during calls", "Silent while an app uses the microphone"),
    choice(Flag::Music, "Music", false, "Quiet while music plays", "Silent during songs and videos, also in a browser"),
];

pub struct Settings {
    flags: [bool; CHOICES.len()],
    pub voice: String,
    pub volume: u32,
    pub paused: bool,
    /// 0 follows Windows. The rest count `THEMES` from 1.
    pub theme: u32,
    /// One of the looks of the page of keys.
    pub look: u32,
    /// One of `KEYBOARDS`.
    pub keyboard: u32,
    /// The size of the window, in percent.
    pub size: u32,
    /// What is behind the window's colors: 0 is nothing, then Mica, Mica Alt and Acrylic.
    pub backdrop: u32,
    /// How much of the theme's color covers the backdrop, in percent.
    pub tint: u32,
    /// The radius of the screen's corners. 0 leaves them as they are.
    pub corners: u32,
    /// Lowercase program file names, such as `game.exe`.
    pub quiet: Vec<String>,
    /// Ids of keyboards.
    pub favorites: Vec<String>,
    /// How keys and the mouse are shown on the screen.
    pub dials: Dials,
    /// Whether new versions install themselves.
    pub updates: bool,
}

/// A thinner tint would make text hard to read.
pub const LEAST_TINT: u32 = 40;

/// A smaller window, in percent, would be hard to read.
pub const SMALLEST: u32 = 80;

impl Settings {
    pub fn load() -> Settings {
        // These were on before version 1.2.0, which saved no look. Whoever used one of those keeps the sound they know.
        if read_number(HOME, "Volume").is_some() && read_number(HOME, "Look").is_none() {
            for flag in [Flag::Stereo, Flag::Room, Flag::Even].map(|flag| CHOICES[flag as usize].key) {
                if read_number(HOME, flag).is_none() {
                    write_number(HOME, flag, 1);
                }
            }
        }
        let flags = std::array::from_fn(|i| match CHOICES[i].flag {
            Flag::Startup => store::starts(),
            _ => read_number(HOME, CHOICES[i].key).map_or(CHOICES[i].default, |value| value != 0),
        });
        let list = |name| -> Vec<String> {
            let text = read_text(HOME, name).unwrap_or_default();
            text.split('|').filter(|name| !name.is_empty()).map(str::to_owned).collect()
        };
        Settings {
            flags,
            voice: read_text(HOME, "Voice").unwrap_or(crate::pack::FIRST.into()),
            volume: read_number(HOME, "Volume").unwrap_or(50).min(200),
            paused: read_number(HOME, "Paused").unwrap_or(0) != 0,
            theme: read_number(HOME, "Theme").unwrap_or(0).min(THEMES.len() as u32),
            keyboard: read_number(HOME, "Keyboard").unwrap_or(1).min(KEYBOARDS.len() as u32 - 1),
            look: read_number(HOME, "Look").unwrap_or(1).min(LOOKS.len() as u32 - 1),
            size: read_number(HOME, "Size").unwrap_or(120).clamp(SMALLEST, 300),
            backdrop: read_number(HOME, "Backdrop").unwrap_or(0).min(3),
            tint: read_number(HOME, "Tint").unwrap_or(LEAST_TINT).clamp(LEAST_TINT, 100),
            corners: read_number(HOME, "Corners").unwrap_or(10).min(corners::LARGEST),
            quiet: list("QuietApps"),
            favorites: list("Favorites"),
            dials: Dials::load(|name| read_number(HOME, name)),
            updates: read_number(HOME, "Updates").unwrap_or(0) != 0,
        }
    }

    pub fn get(&self, flag: Flag) -> bool {
        self.flags[flag as usize]
    }

    pub fn set(&mut self, flag: Flag, on: bool) {
        self.flags[flag as usize] = on;
        match flag {
            Flag::Startup => store::start(on),
            _ => write_number(HOME, CHOICES[flag as usize].key, on as u32),
        }
    }

    /// Saves everything except the flags, which `set` saves one at a time.
    pub fn save(&self) {
        write_text(HOME, "Voice", &self.voice);
        write_number(HOME, "Volume", self.volume);
        write_number(HOME, "Paused", self.paused as u32);
        write_number(HOME, "Theme", self.theme);
        write_number(HOME, "Look", self.look);
        write_number(HOME, "Keyboard", self.keyboard);
        write_number(HOME, "Size", self.size);
        write_number(HOME, "Backdrop", self.backdrop);
        write_number(HOME, "Tint", self.tint);
        write_number(HOME, "Corners", self.corners);
        write_number(HOME, "Updates", self.updates as u32);
        self.dials.save(|name, value| write_number(HOME, name, value));
        write_text(HOME, "Favorites", &self.favorites.join("|"));
        // File names cannot contain a pipe.
        write_text(HOME, "QuietApps", &self.quiet.join("|"));
    }

    pub fn colors(&self) -> &'static Theme {
        let theme = match self.theme {
            0 => store::is_dark() as usize,
            theme => theme as usize - 1,
        };
        &THEMES[theme].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_follow_the_order_of_flags() {
        for (i, choice) in CHOICES.iter().enumerate() {
            assert_eq!(choice.flag as usize, i);
        }
    }
}
