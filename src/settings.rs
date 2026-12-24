//! Saved choices, kept in the registry under the current user.

use crate::corners;
use crate::dials::Dials;
use crate::ui::{THEMES, Theme};
use std::ffi::c_void;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR};

/// Tests must not touch the user's choices.
const HOME: &str = if cfg!(test) { r"Software\KhotKhot.Test" } else { r"Software\KhotKhot" };
/// The app's earlier name.
const OLD_NAME: &str = "Clackety";
const STARTUP: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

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

/// In the order of `Flag`. The settings page shows six under Sound, six under App and the rest under Extras.
#[rustfmt::skip]
pub const CHOICES: [Choice; 16] = [
    choice(Flag::Stereo, "Stereo", true, "Stereo", "Wide sound that fills both speakers"),
    choice(Flag::Room, "Room", true, "Room sound", "The soft echo of a real desk and room"),
    choice(Flag::Follow, "Follow", true, "Follow key position", "Left keys play left, right keys play right"),
    choice(Flag::Vary, "Vary", false, "Vary every press", "Each press sounds a little different"),
    choice(Flag::Release, "Release", true, "Key release sounds", "The second click when a key comes back up"),
    choice(Flag::Even, "Even", true, "Even loudness", "Makes all keyboards about equally loud"),
    choice(Flag::Startup, "", false, "Start with Windows", "Opens quietly in the tray"),
    choice(Flag::Minimize, "MinimizeToTray", true, "Minimize to the tray", "Leaves the taskbar free"),
    choice(Flag::Close, "CloseToTray", true, "Keep running when closed", "Quit from the tray icon instead"),
    choice(Flag::Shortcut, "Shortcut", true, "Keyboard shortcuts", "Alt+Shift+K turns sounds on or off, Alt+Shift+PgUp or PgDn changes the sound"),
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

impl Settings {
    pub fn load() -> Settings {
        let flags = std::array::from_fn(|i| match CHOICES[i].flag {
            Flag::Startup => read_text(STARTUP, "KhotKhot").is_some_and(|saved| saved == startup_command()),
            _ => read_number(HOME, CHOICES[i].key).map_or(CHOICES[i].default, |value| value != 0),
        });
        let list = |name| -> Vec<String> {
            let text = read_text(HOME, name).unwrap_or_default();
            text.split('|').filter(|name| !name.is_empty()).map(str::to_owned).collect()
        };
        Settings {
            flags,
            voice: read_text(HOME, "Voice").unwrap_or(crate::pack::FIRST.into()),
            volume: read_number(HOME, "Volume").unwrap_or(55).min(200),
            paused: read_number(HOME, "Paused").unwrap_or(0) != 0,
            theme: read_number(HOME, "Theme").unwrap_or(0).min(THEMES.len() as u32),
            backdrop: read_number(HOME, "Backdrop").unwrap_or(0).min(3),
            tint: read_number(HOME, "Tint").unwrap_or(70).clamp(LEAST_TINT, 100),
            corners: read_number(HOME, "Corners").unwrap_or(0).min(corners::LARGEST),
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
            Flag::Startup if on => write_text(STARTUP, "KhotKhot", &startup_command()),
            Flag::Startup => remove(STARTUP, "KhotKhot"),
            _ => write_number(HOME, CHOICES[flag as usize].key, on as u32),
        }
    }

    /// Saves everything except the flags, which `set` saves one at a time.
    pub fn save(&self) {
        write_text(HOME, "Voice", &self.voice);
        write_number(HOME, "Volume", self.volume);
        write_number(HOME, "Paused", self.paused as u32);
        write_number(HOME, "Theme", self.theme);
        write_number(HOME, "Backdrop", self.backdrop);
        write_number(HOME, "Tint", self.tint);
        write_number(HOME, "Corners", self.corners);
        write_number(HOME, "Updates", self.updates as u32);
        self.dials.save(|name, value| write_number(HOME, name, value));
        write_text(HOME, "Favorites", &self.favorites.join("|"));
        // File names cannot contain a pipe.
        write_text(HOME, "QuietApps", &self.quiet.join("|"));
    }

    pub fn look(&self) -> &'static Theme {
        let look = match self.theme {
            0 => (read_number(PERSONALIZE, "AppsUseLightTheme") == Some(0)) as usize,
            theme => theme as usize - 1,
        };
        &THEMES[look].1
    }
}

/// On the first start under the new name, brings along the choices that were saved under the old one.
pub fn adopt() {
    if copy_choices(&format!(r"Software\{OLD_NAME}"), HOME) && read_text(STARTUP, OLD_NAME).is_some() {
        // Both apps would start with Windows, and every key would sound twice.
        remove(STARTUP, OLD_NAME);
        write_text(STARTUP, "KhotKhot", &startup_command());
    }
}

/// Leaves the old choices in place. Returns false, and changes nothing, when there are new ones already.
fn copy_choices(from: &str, to: &str) -> bool {
    let (mut home, mut state) = (HKEY::default(), REG_CREATE_KEY_DISPOSITION::default());
    unsafe {
        let (path, class, options) = (HSTRING::from(to), PCWSTR::null(), REG_OPTION_NON_VOLATILE);
        let opened = RegCreateKeyExW(HKEY_CURRENT_USER, &path, 0, class, options, KEY_ALL_ACCESS, None, &mut home, Some(&mut state));
        let new = opened.is_ok() && state == REG_CREATED_NEW_KEY;
        if new {
            let _ = RegCopyTreeW(HKEY_CURRENT_USER, &HSTRING::from(from), home);
        }
        let _ = RegCloseKey(home);
        new
    }
}

/// Windows has one switch for every see-through window.
pub fn transparency() -> bool {
    read_number(PERSONALIZE, "EnableTransparency") != Some(0)
}

fn startup_command() -> String {
    format!("\"{}\" --tray", std::env::current_exe().unwrap_or_default().display())
}

fn read(path: &str, name: &str, kind: REG_ROUTINE_FLAGS, to: &mut [u8]) -> Option<usize> {
    let mut size = to.len() as u32;
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    let data = to.as_mut_ptr() as *mut c_void;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &path, &name, kind, None, Some(data), Some(&mut size)) }.ok().ok()?;
    Some(size as usize)
}

fn read_number(path: &str, name: &str) -> Option<u32> {
    let mut bytes = [0; 4];
    read(path, name, RRF_RT_REG_DWORD, &mut bytes)?;
    Some(u32::from_le_bytes(bytes))
}

fn read_text(path: &str, name: &str) -> Option<String> {
    let mut bytes = [0; 4096];
    let size = read(path, name, RRF_RT_REG_SZ, &mut bytes)?;
    let units: Vec<u16> = bytes[..size].chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
    Some(String::from_utf16_lossy(units.strip_suffix(&[0]).unwrap_or(&units)))
}

fn write(path: &str, name: &str, kind: REG_VALUE_TYPE, bytes: &[u8]) {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    let data = Some(bytes.as_ptr() as *const c_void);
    // A failed save only loses a preference.
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &path, PCWSTR(name.as_ptr()), kind.0, data, bytes.len() as u32) };
}

fn remove(path: &str, name: &str) {
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name)) };
}

fn write_number(path: &str, name: &str, value: u32) {
    write(path, name, REG_DWORD, &value.to_le_bytes());
}

fn write_text(path: &str, name: &str, value: &str) {
    let bytes: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    write(path, name, REG_SZ, &bytes);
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

    #[test]
    fn choices_move_to_the_new_name_once() {
        let (old, new) = (r"Software\KhotKhot.Test.Old", r"Software\KhotKhot.Test.New");
        let clear = || [old, new].map(|path| unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(path)) });
        let _ = clear();
        write_text(old, "Favorites", "topre|rainy-75");
        write_number(old, "Volume", 44);
        assert!(copy_choices(old, new));
        assert_eq!((read_text(new, "Favorites").as_deref(), read_number(new, "Volume")), (Some("topre|rainy-75"), Some(44)));
        // Later starts keep what changed since, and the old choices stay as they were.
        write_number(new, "Volume", 80);
        assert!(!copy_choices(old, new));
        assert_eq!((read_number(new, "Volume"), read_number(old, "Volume")), (Some(80), Some(44)));
        let _ = clear();
        // Someone new to the app has nothing to bring.
        assert!(copy_choices(old, new) && read_number(new, "Volume").is_none());
        let _ = clear();
    }
}
