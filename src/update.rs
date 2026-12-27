//! Looks for a newer version on GitHub, checks the download, and puts it in the place of this one.
//! Nothing here runs unless the user presses the button or turns on automatic updates.

use crate::library::{bring, folder};
use std::env::current_exe;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io, thread};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Sent to the window when `state` changes.
pub const CHANGED: u32 = WM_APP + 13;
/// How often automatic updates look at the time, in milliseconds.
pub const TICK: u32 = 60_000;
/// The user is away after this time without the keyboard and the mouse, in milliseconds.
#[cfg(windows)]
const AWAY: u32 = 120_000;

const LATEST: &str = "https://api.github.com/repos/genway/khotkhot/releases/latest";
const FILES: &str = "https://github.com/genway/khotkhot/releases/download";
pub const PAGE: &str = "https://github.com/genway/khotkhot/releases/latest";
const NAME: &str = if cfg!(all(windows, target_arch = "aarch64")) { "KhotKhot-arm64.exe" } else { "KhotKhot.exe" };

/// This copy has sounds from `sounds/private`. The release does not have them, so it must not replace this copy.
/// Neither does it replace what the package manager of a Linux system or the user of a Mac has put in its place.
pub const OWN: bool = cfg!(unix) || option_env!("KHOTKHOT_OWN").is_some();

pub const OFFLINE: &str = "GitHub did not answer. Check your connection.";
pub const BROKEN: &str = "The download was not complete. Please try again.";
pub const LOCKED: &str = "KhotKhot cannot change its folder. Get the new version yourself.";

#[derive(Clone, PartialEq, Debug)]
pub struct Release {
    pub version: String,
    pub size: u64,
    /// SHA-256, in lowercase.
    digest: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Rest,
    Looking,
    Newest,
    Found(Release),
    Bringing(Release),
    /// The new version has the place of this one, and waits for a restart.
    Ready(Release),
    Failed(&'static str),
}

static STATE: Mutex<State> = Mutex::new(State::Rest);

pub fn state() -> State {
    STATE.lock().unwrap_or_else(|broken| broken.into_inner()).clone()
}

fn change(window: isize, to: State) {
    *STATE.lock().unwrap_or_else(|broken| broken.into_inner()) = to;
    let _ = unsafe { PostMessageW(HWND(window as _), CHANGED, WPARAM(0), LPARAM(0)) };
}

/// Asks GitHub for the newest version.
pub fn look(window: HWND) {
    if matches!(state(), State::Looking | State::Bringing(_) | State::Ready(_)) {
        return;
    }
    let window = window.0 as isize;
    change(window, State::Looking);
    thread::spawn(move || {
        let file = folder("Downloads").join("latest.json");
        // The time keeps Windows from answering with an earlier download.
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let answer = bring(&format!("{LATEST}?{now}"), &file).then(|| fs::read(&file).ok()).flatten();
        let _ = fs::remove_file(file);
        change(window, match answer.and_then(|answer| read(&answer)) {
            Some(release) if is_newer(&release.version, env!("CARGO_PKG_VERSION")) => State::Found(release),
            Some(_) => State::Newest,
            None => State::Failed(OFFLINE),
        });
    });
}

/// Downloads the version that was found, and swaps the files once every byte is right.
pub fn install(window: HWND) {
    let State::Found(release) = state() else { return };
    if OWN {
        return;
    }
    let window = window.0 as isize;
    change(window, State::Bringing(release.clone()));
    thread::spawn(move || {
        let Ok(exe) = current_exe() else { return change(window, State::Failed(LOCKED)) };
        let (new, old) = (exe.with_extension("update-new"), exe.with_extension("update-old"));
        // Before the download, because it is large.
        let result = if fs::write(&new, []).is_err() {
            Err(LOCKED)
        } else if !bring(&format!("{FILES}/v{}/{NAME}", release.version), &new) {
            Err(OFFLINE)
        } else if !fs::read(&new).is_ok_and(|bytes| sha256(&bytes).as_ref() == Some(&release.digest)) {
            Err(BROKEN)
        } else {
            swap(&new, &exe, &old).map_err(|_| LOCKED)
        };
        let _ = fs::remove_file(&new);
        change(window, result.map_or_else(State::Failed, |()| State::Ready(release)));
    });
}

/// Windows lets a running program be renamed, but not overwritten.
fn swap(new: &Path, exe: &Path, old: &Path) -> io::Result<()> {
    let _ = fs::remove_file(old);
    fs::rename(exe, old)?;
    fs::rename(new, exe).inspect_err(|_| _ = fs::rename(old, exe))
}

/// Removes what the last update left. The earlier version may need a moment to end.
pub fn clean() {
    let Ok(old) = current_exe().map(|exe| exe.with_extension("update-old")) else { return };
    if old.exists() {
        thread::spawn(move || (0..40).any(|_| {
            thread::sleep(Duration::from_millis(250));
            fs::remove_file(&old).is_ok()
        }));
    }
}

static RESTART: AtomicU8 = AtomicU8::new(0);

/// The new version starts once this one has ended, in the tray or with its window.
pub fn restart_later(quietly: bool) {
    RESTART.store(if quietly { 1 } else { 2 }, Relaxed);
}

/// Starts the new version, if that is why this one ended.
pub fn restart() {
    let how: &[&str] = match RESTART.load(Relaxed) {
        1 => &["--tray", "--updated"],
        2 => &["--about"],
        _ => return,
    };
    let Ok(exe) = current_exe() else { return };
    if Command::new(&exe).args(how).spawn().is_err() {
        // Better the earlier version than none.
        let old = exe.with_extension("update-old");
        if old.exists() && fs::remove_file(&exe).is_ok() && fs::rename(old, &exe).is_ok() {
            let _ = Command::new(exe).arg("--tray").spawn();
        }
    }
}

#[cfg(windows)]
pub fn is_away() -> bool {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { GetLastInputInfo(&mut last).as_bool() && GetTickCount().wrapping_sub(last.dwTime) >= AWAY }
}

/// Only matters for a copy that replaces itself.
#[cfg(unix)]
pub fn is_away() -> bool {
    false
}

/// Reads GitHub's answer. Only a version made of three numbers becomes part of an address.
fn read(answer: &[u8]) -> Option<Release> {
    let answer: serde_json::Value = serde_json::from_slice(answer).ok()?;
    let version = answer["tag_name"].as_str()?.strip_prefix('v')?;
    numbers(version)?;
    let file = answer["assets"].as_array()?.iter().find(|file| file["name"] == NAME)?;
    let digest = file["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let whole = digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
    whole.then_some(Release { version: version.into(), size: file["size"].as_u64()?, digest })
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit()).then(|| part.parse().ok()).flatten();
    version.split('.').map(digits).collect::<Option<Vec<u32>>>()?.try_into().ok()
}

fn is_newer(version: &str, than: &str) -> bool {
    numbers(version) > numbers(than)
}

#[cfg(unix)]
fn sha256(_: &[u8]) -> Option<String> {
    None
}

#[cfg(windows)]
fn sha256(bytes: &[u8]) -> Option<String> {
    use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut hash = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash) }.ok().ok()?;
    Some(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_and_newer_releases_count() {
        let digest = "BA7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        #[cfg(windows)]
        assert_eq!(sha256(b"abc").unwrap(), digest.to_lowercase());
        let answer = |tag: &str, name: &str, digest: &str| {
            read(format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"LICENSES.txt"}},{{"name":"{name}","size":7,"digest":"{digest}"}}]}}"#).as_bytes())
        };
        let good = format!("sha256:{digest}");
        let release = answer("v1.10.0", NAME, &good).unwrap();
        assert_eq!((release.version.as_str(), release.size, release.digest), ("1.10.0", 7, digest.to_lowercase()));
        for (tag, name, digest) in [
            ("1.10.0", NAME, good.as_str()),
            ("v1.10", NAME, &good),
            ("v1.10.0-beta", NAME, &good),
            ("v1.+1.0", NAME, &good),
            ("v1.0.0/../../x", NAME, &good),
            ("v1.10.0", "Other.exe", &good),
            ("v1.10.0", NAME, "sha256:12"),
            ("v1.10.0", NAME, ""),
        ] {
            assert_eq!(answer(tag, name, digest), None, "{tag} {name} {digest}");
        }
        assert!(read(b"not found").is_none());
        assert!(is_newer("1.10.0", "1.9.9") && is_newer("2.0.0", "1.9.9"));
        assert!(!is_newer("1.9.9", "1.9.9") && !is_newer("0.7.0", "1.0.0"));
    }

    #[test]
    fn a_failed_swap_keeps_the_app() {
        let home = std::env::temp_dir().join(format!("KhotKhot swap {}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let [new, exe, old] = ["new", "exe", "old"].map(|name| home.join(name));
        fs::write(&exe, "one").unwrap();
        fs::write(&old, "zero").unwrap();
        assert!(swap(&new, &exe, &old).is_err());
        assert!(fs::read(&exe).unwrap() == b"one" && !old.exists());
        fs::write(&new, "two").unwrap();
        swap(&new, &exe, &old).unwrap();
        assert!(fs::read(&exe).unwrap() == b"two" && fs::read(&old).unwrap() == b"one" && !new.exists());
        fs::remove_dir_all(home).unwrap();
    }
}
