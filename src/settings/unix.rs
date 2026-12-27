//! Keeps the choices in one file, in the user's folder for settings.

use serde_json::{Map, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

/// Tests must not touch the user's choices.
pub const HOME: &str = if cfg!(test) { "khotkhot-test" } else { "khotkhot" };

/// Nothing had another name here.
pub fn adopt() {}

pub fn transparency() -> bool {
    true
}

pub fn is_dark() -> bool {
    port::os::is_dark()
}

/// Whether the app starts with the desktop.
pub fn starts() -> bool {
    // A sandbox cannot look, so it remembers.
    !cfg!(test) && port::os::starts().unwrap_or_else(|| read_number(HOME, "Startup") == Some(1))
}

pub fn start(on: bool) {
    write_number(HOME, "Startup", on as u32);
    if !cfg!(test) {
        port::os::start(on);
    }
}

fn file(home: &str) -> PathBuf {
    port::os::settings().join(home).join("settings.json")
}

/// The choices, read from the file once.
fn choices(home: &str) -> MutexGuard<'static, Option<Map<String, Value>>> {
    static CHOICES: Mutex<Option<Map<String, Value>>> = Mutex::new(None);
    let mut choices = CHOICES.lock().unwrap_or_else(|broken| broken.into_inner());
    choices.get_or_insert_with(|| fs::read(file(home)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default());
    choices
}

pub fn read_number(home: &str, name: &str) -> Option<u32> {
    choices(home).as_ref()?.get(name)?.as_u64()?.try_into().ok()
}

pub fn read_text(home: &str, name: &str) -> Option<String> {
    choices(home).as_ref()?.get(name)?.as_str().map(str::to_owned)
}

fn write(home: &str, name: &str, value: Value) {
    let mut choices = choices(home);
    let Some(choices) = choices.as_mut().filter(|choices| choices.get(name) != Some(&value)) else { return };
    choices.insert(name.into(), value);
    // First beside the file, so that a crash cannot leave half of it. A failed save only loses a preference.
    let file = file(home);
    let new = file.with_extension("new");
    let _ = file.parent().map(fs::create_dir_all);
    let text = serde_json::to_vec_pretty(choices).unwrap_or_default();
    let _ = fs::write(&new, text).and_then(|()| fs::rename(&new, &file));
}

pub fn write_number(home: &str, name: &str, value: u32) {
    write(home, name, value.into());
}

pub fn write_text(home: &str, name: &str, value: &str) {
    write(home, name, value.into());
}
