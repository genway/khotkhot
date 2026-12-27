//! Looks once a second for reasons to be quiet: a microphone in use, playing music, or an output without headphones.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::thread::{self, Thread};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

#[cfg_attr(windows, path = "watch/windows.rs")]
#[cfg_attr(unix, path = "watch/unix.rs")]
mod answers;

use answers::{microphone_in_use, music_plays, no_headphones};

/// Sent to the window when a reason comes or goes.
pub const CHANGED: u32 = WM_APP + 9;

/// The reasons, each with a bit of its own.
pub const CALL: u32 = 1;
pub const MUSIC: u32 = 2;
pub const SPEAKERS: u32 = 4;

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
    answers::prepare();
    loop {
        let wanted = WANTED.load(Relaxed);
        if wanted == 0 {
            thread::park();
            continue;
        }
        let ask = |reason, check: fn() -> Option<bool>| if wanted & reason != 0 && check() == Some(true) { reason } else { 0 };
        let found = ask(CALL, microphone_in_use) | ask(MUSIC, music_plays) | ask(SPEAKERS, no_headphones);
        if FOUND.swap(found & WANTED.load(Relaxed), Relaxed) != found {
            let _ = unsafe { PostMessageW(HWND(window as _), CHANGED, WPARAM(0), LPARAM(0)) };
        }
        thread::park_timeout(Duration::from_secs(1));
    }
}
