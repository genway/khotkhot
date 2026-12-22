//! Looks once a second for reasons to be quiet: a microphone in use, playing music, or an output without headphones.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::thread::{self, Thread};
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Players,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{GUID, Result};

/// Sent to the window when a reason comes or goes.
pub const CHANGED: u32 = WM_APP + 9;

/// The reasons, each with a bit of its own.
pub const CALL: u32 = 1;
pub const MUSIC: u32 = 2;
pub const SPEAKERS: u32 = 4;

/// `PKEY_AudioEndpoint_FormFactor`
const FORM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };

/// The reasons that the user asked about, and those that are true now.
static WANTED: AtomicU32 = AtomicU32::new(0);
static FOUND: AtomicU32 = AtomicU32::new(0);
static THREAD: OnceLock<Thread> = OnceLock::new();

pub fn found(reason: u32) -> bool {
    FOUND.load(Relaxed) & reason != 0
}

/// The thread sleeps until a reason is wanted, because most people want none.
pub fn want(window: HWND, reason: u32, on: bool) {
    if !on {
        WANTED.fetch_and(!reason, Relaxed);
        FOUND.fetch_and(!reason, Relaxed);
        return;
    }
    WANTED.fetch_or(reason, Relaxed);
    let window = window.0 as isize;
    THREAD.get_or_init(|| thread::spawn(move || look(window)).thread().clone()).unpark();
}

fn look(window: isize) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    loop {
        let wanted = WANTED.load(Relaxed);
        if wanted == 0 {
            thread::park();
            continue;
        }
        let ask = |reason, check: fn() -> Result<bool>| if wanted & reason != 0 && check().unwrap_or(false) { reason } else { 0 };
        let found = ask(CALL, microphone_in_use) | ask(MUSIC, music_plays) | ask(SPEAKERS, no_headphones);
        if FOUND.swap(found & WANTED.load(Relaxed), Relaxed) != found {
            let _ = unsafe { PostMessageW(HWND(window as _), CHANGED, WPARAM(0), LPARAM(0)) };
        }
        thread::park_timeout(Duration::from_secs(1));
    }
}

fn devices() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn microphone_in_use() -> Result<bool> {
    unsafe {
        let microphones = devices()?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..microphones.GetCount()? {
            let manager: IAudioSessionManager2 = microphones.Item(i)?.Activate(CLSCTX_ALL, None)?;
            let users = manager.GetSessionEnumerator()?;
            for i in 0..users.GetCount()? {
                if users.GetSession(i)?.GetState()? == AudioSessionStateActive {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// Asks the players that Windows shows beside its volume. Browsers are among them.
fn music_plays() -> Result<bool> {
    for player in Players::RequestAsync()?.get()?.GetSessions()? {
        if player.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing {
            return Ok(true);
        }
    }
    Ok(false)
}

fn no_headphones() -> Result<bool> {
    let form = unsafe {
        let output = devices()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
        u32::try_from(&output.OpenPropertyStore(STGM_READ)?.GetValue(&FORM)?)?
    };
    Ok(![Headphones.0 as u32, Headset.0 as u32].contains(&form))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_answers_every_question() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // A computer without sound has nothing to ask.
        if unsafe { devices().unwrap().GetDefaultAudioEndpoint(eRender, eConsole) }.is_ok() {
            no_headphones().unwrap();
        }
        microphone_in_use().unwrap();
        music_plays().unwrap();
    }
}
