//! Passes keys and the mouse, in all programs, on to the app's window.

use crate::keys;
use port::os;
use port::Heard;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sent to the window with the scan code and whether the key went down.
pub const KEY: u32 = WM_APP + 8;
/// Sent to the window with twice the mouse button's number, plus 1 when it went down, and the place on the screen.
/// The numbers are left, right, middle, back, forward, and a step of the wheel away from the hand or toward it.
pub const CLICK: u32 = WM_APP + 10;
/// Sent to the window after the mouse moved. No second one is sent before `seen_move`.
pub const MOVE: u32 = WM_APP + 12;
/// The longest time that keys stay locked.
const LOCK_MS: u32 = 60_000;
/// No hand turns a wheel by two steps within this time, but a wheel that spins freely does.
const STEP_MS: u32 = 15;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static MOUSE: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);
static STEPPED: AtomicU32 = AtomicU32::new(0);
static LOCKED: AtomicU32 = AtomicU32::new(0);

pub fn start(window: HWND) {
    WINDOW.store(window.0 as isize, Relaxed);
    os::hear(heard);
}

/// Why no keys arrive, if that is so.
pub fn trouble() -> Option<&'static str> {
    os::trouble()
}

/// Starts or stops listening to the mouse buttons and the wheel, and to movements with `follow`.
pub fn hear_mouse(on: bool, follow: bool) {
    MOUSE.store(on || follow, Relaxed);
    os::follow_mouse(follow);
}

pub fn seen_move() {
    MOVED.store(false, Relaxed);
}

/// Holds back every key for a while, so that the keyboard can be wiped.
pub fn lock(on: bool) {
    // 0 means unlocked.
    let before = LOCKED.swap(if on { port::now().wrapping_add(LOCK_MS).max(1) } else { 0 }, Relaxed);
    if on || before != 0 {
        os::hold_keys(on);
    }
}

/// The seconds until the keys unlock, or 0.
pub fn locked() -> u32 {
    let until = LOCKED.load(Relaxed);
    if until == 0 { 0 } else { until.saturating_sub(port::now()).div_ceil(1000) }
}

fn post(message: u32, wparam: usize, lparam: isize) {
    let _ = unsafe { PostMessageW(HWND(WINDOW.load(Relaxed) as _), message, WPARAM(wparam), LPARAM(lparam)) };
}

/// Notices Alt and Shift with a key, where the system does not do so itself.
fn watch_shortcuts(what: Heard) {
    static HELD: AtomicU32 = AtomicU32::new(0);
    let Heard::Key(scan, down) = what else { return };
    let bit = match scan {
        0x38 | 0x138 => 1,
        0x2A | 0x36 => 2,
        // Ctrl or the Super key make it another shortcut.
        0x1D | 0x11D | 0x15B | 0x15C => 4,
        _ => {
            static LAST: AtomicU32 = AtomicU32::new(0);
            let again = LAST.swap(if down { scan as u32 } else { 0 }, Relaxed) == scan as u32;
            if let Some(id) = port::shortcut_of(scan).filter(|_| down && !again && HELD.load(Relaxed) == 3) {
                post(WM_HOTKEY, id, 0);
            }
            return;
        }
    };
    if down { HELD.fetch_or(bit, Relaxed) } else { HELD.fetch_and(!bit, Relaxed) };
}

fn heard(what: Heard) {
    let click = |button: usize| {
        let mut at = POINT::default();
        let _ = unsafe { GetCursorPos(&mut at) };
        post(CLICK, button, at.x as u32 as isize | (at.y as isize) << 32);
    };
    if !os::grabs() {
        watch_shortcuts(what);
    }
    match what {
        Heard::Key(_, true) if locked() > 0 => {}
        Heard::Key(scan, down) => post(KEY, scan as usize, down as isize),
        Heard::Button(button, down) if MOUSE.load(Relaxed) => click(button as usize * 2 + down as usize),
        Heard::Wheel(away) if MOUSE.load(Relaxed) => {
            let now = port::now();
            if now.wrapping_sub(STEPPED.swap(now, Relaxed)) >= STEP_MS {
                click(if away { 11 } else { 13 });
            }
        }
        Heard::Moved if !MOVED.swap(true, Relaxed) => post(MOVE, 0, 0),
        _ => {}
    }
}

/// What a key writes in the layout that is in use.
pub fn typed(key: u16, shift: bool) -> Option<String> {
    os::typed(key, shift)
}

/// The name of a key that writes nothing and that packs do not know.
pub fn given_name(key: u16) -> String {
    let name = match key {
        0x45 => "Num",
        0x46 => "Scroll",
        0x137 => "Print",
        0x135 => "/",
        0x5B..=0x5D | 0x64..=0x6E => "F13+",
        _ => keys::name(key).unwrap_or("Key"),
    };
    name.into()
}

/// Whether a modifier is really down: Ctrl, Shift, Alt or the Super key, counted from 0.
pub fn is_down(modifier: usize) -> bool {
    os::modifiers().is_none_or(|down| down[modifier])
}
