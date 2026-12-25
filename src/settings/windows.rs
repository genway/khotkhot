//! Keeps the choices in the registry, under the current user.

use std::ffi::c_void;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR};

/// Tests must not touch the user's choices.
pub const HOME: &str = if cfg!(test) { r"Software\KhotKhot.Test" } else { r"Software\KhotKhot" };
/// The app's earlier name.
const OLD_NAME: &str = "Clackety";
const STARTUP: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether the app starts with Windows.
pub fn starts() -> bool {
    read_text(STARTUP, "KhotKhot").is_some_and(|saved| saved == startup_command())
}

pub fn start(on: bool) {
    if on {
        write_text(STARTUP, "KhotKhot", &startup_command());
    } else {
        remove(STARTUP, "KhotKhot");
    }
}

pub fn is_dark() -> bool {
    read_number(PERSONALIZE, "AppsUseLightTheme") == Some(0)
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

pub fn read_number(path: &str, name: &str) -> Option<u32> {
    let mut bytes = [0; 4];
    read(path, name, RRF_RT_REG_DWORD, &mut bytes)?;
    Some(u32::from_le_bytes(bytes))
}

pub fn read_text(path: &str, name: &str) -> Option<String> {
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

pub fn write_number(path: &str, name: &str, value: u32) {
    write(path, name, REG_DWORD, &value.to_le_bytes());
}

pub fn write_text(path: &str, name: &str, value: &str) {
    let bytes: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    write(path, name, REG_SZ, &bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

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
