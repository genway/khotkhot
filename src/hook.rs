//! Hears each key before other programs do. Bangla keyboards such as Avro, and key remappers, swallow the real key and
//! type something else in its place, often with extra Backspaces. Raw Input reports only what they typed.

use crate::keys;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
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
const RENEW: u32 = WM_APP;
/// Programs answer a real key within this time.
const ANSWER_MS: u32 = 500;
/// No hand turns a wheel by two steps within this time, but a wheel that spins freely does.
const STEP_MS: u32 = 15;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// When the last real key moved.
static REAL: AtomicU32 = AtomicU32::new(0);
static MOUSE: AtomicBool = AtomicBool::new(false);
static FOLLOW: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);
/// How far the wheel turned since its last step, and when that was.
static TURNED: AtomicI32 = AtomicI32::new(0);
static STEPPED: AtomicU32 = AtomicU32::new(0);
/// When the keys unlock, or 0. The hook itself reads the time, so that nothing else can leave them locked.
static LOCKED: AtomicU32 = AtomicU32::new(0);

/// Windows waits for the hook at every key, so it has a thread that does nothing else.
pub fn start(window: HWND) {
    WINDOW.store(window.0 as isize, Relaxed);
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let hook = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), GetModuleHandleW(None).unwrap_or_default(), 0).ok();
        // Windows waits for this one at every movement of the mouse, so it exists only when needed.
        let mouse = || {
            let module = GetModuleHandleW(None).unwrap_or_default();
            MOUSE.load(Relaxed).then(|| SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), module, 0).ok()).flatten()
        };
        let mut current = [hook(), mouse()];
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.message == RENEW {
                for old in std::mem::replace(&mut current, [hook(), mouse()]).into_iter().flatten() {
                    let _ = UnhookWindowsHookEx(old);
                }
            }
        }
    });
}

/// The newest hook hears a key first. Another program may have added its own since.
pub fn renew() {
    let _ = unsafe { PostThreadMessageW(THREAD.load(Relaxed), RENEW, WPARAM(0), LPARAM(0)) };
}

/// Starts or stops listening to the mouse buttons and the wheel, and to movements with `follow`.
pub fn hear_mouse(on: bool, follow: bool) {
    FOLLOW.store(follow, Relaxed);
    MOUSE.store(on || follow, Relaxed);
    renew();
}

pub fn seen_move() {
    MOVED.store(false, Relaxed);
}

/// Holds back every key for a while, so that the keyboard can be wiped.
pub fn lock(on: bool) {
    // 0 means unlocked.
    LOCKED.store(if on { unsafe { GetTickCount() }.wrapping_add(LOCK_MS).max(1) } else { 0 }, Relaxed);
    renew();
}

/// The seconds until the keys unlock, or 0.
pub fn locked() -> u32 {
    left(LOCKED.load(Relaxed), unsafe { GetTickCount() }).div_ceil(1000)
}

fn left(until: u32, now: u32) -> u32 {
    // The clock starts again at 0 after 49 days.
    if until == 0 { 0 } else { (until.wrapping_sub(now) as i32).max(0) as u32 }
}

unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code != HC_ACTION as i32 {
            return CallNextHookEx(None, code, wparam, lparam);
        }
        let mouse = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let detail = (mouse.mouseData >> 16) as u16;
        let button = match wparam.0 as u32 {
            WM_LBUTTONUP => 0,
            WM_LBUTTONDOWN => 1,
            WM_RBUTTONUP => 2,
            WM_RBUTTONDOWN => 3,
            WM_MBUTTONUP => 4,
            WM_MBUTTONDOWN => 5,
            WM_XBUTTONUP if detail == XBUTTON1 => 6,
            WM_XBUTTONDOWN if detail == XBUTTON1 => 7,
            WM_XBUTTONUP if detail == XBUTTON2 => 8,
            WM_XBUTTONDOWN if detail == XBUTTON2 => 9,
            WM_MOUSEWHEEL if step(detail as i16 as i32, mouse.time) => if detail as i16 > 0 { 11 } else { 13 },
            WM_MOUSEMOVE if FOLLOW.load(Relaxed) && !MOVED.swap(true, Relaxed) => {
                let _ = PostMessageW(HWND(WINDOW.load(Relaxed) as _), MOVE, WPARAM(0), LPARAM(0));
                return CallNextHookEx(None, code, wparam, lparam);
            }
            _ => return CallNextHookEx(None, code, wparam, lparam),
        };
        let place = mouse.pt.x as u32 as isize | (mouse.pt.y as isize) << 32;
        let _ = PostMessageW(HWND(WINDOW.load(Relaxed) as _), CLICK, WPARAM(button), LPARAM(place));
        CallNextHookEx(None, code, wparam, lparam)
    }
}

/// Whether the wheel came to its next step. Touchpads and fine wheels send small parts of one.
fn step(delta: i32, now: u32) -> bool {
    let before = TURNED.load(Relaxed);
    // A turn the other way starts again.
    let turned = if before.signum() == -delta.signum() { delta } else { before + delta };
    TURNED.store(turned % WHEEL_DELTA as i32, Relaxed);
    let heard = turned.unsigned_abs() >= WHEEL_DELTA && now.wrapping_sub(STEPPED.load(Relaxed)) >= STEP_MS;
    if heard {
        STEPPED.store(now, Relaxed);
    }
    heard
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let key = *(lparam.0 as *const KBDLLHOOKSTRUCT);
            let now = GetTickCount();
            let typed = key.flags.contains(LLKHF_INJECTED);
            // The on-screen keyboard still works. So do releases, or a held key would stay down.
            if !typed && !key.flags.contains(LLKHF_UP) && left(LOCKED.load(Relaxed), now) > 0 {
                return LRESULT(1);
            }
            if !typed {
                REAL.store(now, Relaxed);
            }
            // Windows itself types the steps of a knob, and they answer no key.
            let knob = [VK_VOLUME_DOWN, VK_VOLUME_UP].iter().any(|step| step.0 as u32 == key.vkCode);
            if !typed || knob || now.wrapping_sub(REAL.load(Relaxed)) > ANSWER_MS {
                if typed && !knob {
                    // Perhaps the real key was swallowed before this hook.
                    renew();
                }
                if let Some((scan, down)) = read(&key) {
                    let window = HWND(WINDOW.load(Relaxed) as _);
                    let _ = PostMessageW(window, KEY, WPARAM(scan as usize), LPARAM(down as isize));
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

/// The scan code of a key, with bit 8 for extended keys, and whether it went down. None for what is not a key.
fn read(key: &KBDLLHOOKSTRUCT) -> Option<(u16, bool)> {
    // Knobs often omit the scan code, or the mark of an extended key, and would then pass for a letter.
    let down = !key.flags.contains(LLKHF_UP);
    match VIRTUAL_KEY(key.vkCode as u16) {
        VK_VOLUME_DOWN => return Some((keys::VOLUME_DOWN, down)),
        VK_VOLUME_UP => return Some((keys::VOLUME_UP, down)),
        _ => {}
    }
    // Text without keys, filler codes, and the extra Ctrl and Shift that Windows adds to AltGr and the arrows.
    if key.vkCode == VK_PACKET.0 as u32 || key.vkCode == 255 || key.scanCode > 0xFF {
        return None;
    }
    // Remappers and on-screen keyboards can omit the scan code.
    let scan = if key.scanCode != 0 { key.scanCode } else { unsafe { MapVirtualKeyW(key.vkCode, MAPVK_VK_TO_VSC) } } as u16;
    // Hooks mark the right Shift as extended, unlike the keyboard.
    let extended = key.flags.contains(LLKHF_EXTENDED) && scan != 0x36;
    Some((scan | (extended as u16) << 8, down))
}

/// What a key writes, without disturbing accents that wait for their letter.
pub fn typed(key: u16, shift: bool) -> Option<String> {
    unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None));
        let code = if key >= 0x100 { 0xE000 | key as u32 & 0xff } else { key as u32 };
        let virtual_key = MapVirtualKeyExW(code, MAPVK_VSC_TO_VK_EX, layout);
        let mut state = [0; 256];
        state[VK_SHIFT.0 as usize] = if shift { 0x80 } else { 0 };
        state[VK_CAPITAL.0 as usize] = GetKeyState(VK_CAPITAL.0 as i32) as u8 & 1;
        let mut units = [0; 8];
        let count = ToUnicodeEx(virtual_key, code, &state, &mut units, 1 << 2, layout).unsigned_abs() as usize;
        let text = String::from_utf16(&units[..count.min(8)]).ok()?;
        (!text.is_empty() && !text.chars().any(|c| c.is_control() || c.is_whitespace())).then_some(text)
    }
}

/// The name that Windows has for a key.
pub fn given_name(key: u16) -> String {
    let mut units = [0; 32];
    let count = unsafe { GetKeyNameTextW(((key as i32 & 0xff) << 16) | ((key as i32 >> 8 & 1) << 24), &mut units) };
    if count > 0 { String::from_utf16_lossy(&units[..count as usize]) } else { "Key".into() }
}

/// Whether a modifier is really down: Ctrl, Shift, Alt or Win, counted from 0.
pub fn is_down(modifier: usize) -> bool {
    let codes: &[VIRTUAL_KEY] = [&[VK_CONTROL][..], &[VK_SHIFT], &[VK_MENU], &[VK_LWIN, VK_RWIN]][modifier];
    codes.iter().any(|code| unsafe { GetAsyncKeyState(code.0 as i32) } < 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::name;

    /// Without a window, messages go to this thread.
    fn next() -> Option<(u32, usize, isize)> {
        let mut message = MSG::default();
        let any = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool();
        any.then_some((message.message, message.wParam.0, message.lParam.0))
    }

    #[test]
    fn clicks_and_locked_keys_go_where_they_should() {
        let at = MSLLHOOKSTRUCT { pt: windows::Win32::Foundation::POINT { x: -1200, y: 40 }, ..Default::default() };
        unsafe { on_mouse(0, WPARAM(WM_RBUTTONDOWN as usize), LPARAM(&at as *const _ as isize)) };
        let (message, button, place) = next().unwrap();
        assert_eq!((message, button, place as i32, (place >> 32) as i32), (CLICK, 3, -1200, 40));

        let mouse = |message, detail: i16, time| {
            let event = MSLLHOOKSTRUCT { mouseData: (detail as u16 as u32) << 16, time, ..Default::default() };
            unsafe { on_mouse(0, WPARAM(message as usize), LPARAM(&event as *const _ as isize)) };
            next().map(|(_, button, _)| button)
        };
        let sides = [(WM_XBUTTONDOWN, 1), (WM_XBUTTONUP, 1), (WM_XBUTTONDOWN, 2), (WM_XBUTTONUP, 2), (WM_XBUTTONUP, 3)];
        assert_eq!(sides.map(|(message, which)| mouse(message, which, 0)), [Some(7), Some(6), Some(9), Some(8), None]);
        // Whole steps, one too soon after another, and small parts that add up or turn back.
        let wheel = [(120, 1000), (-120, 1024), (-120, 1030), (40, 2000), (40, 2020), (40, 2040), (80, 3000), (-80, 3020)];
        let heard = wheel.map(|(delta, time)| mouse(WM_MOUSEWHEEL, delta, time).is_some());
        assert_eq!(heard, [true, true, false, false, false, true, false, false]);
        assert_eq!(mouse(WM_MOUSEMOVE, 0, 4000), None);

        let press = |flags| {
            let key = KBDLLHOOKSTRUCT { vkCode: 0x41, scanCode: 0x1E, flags, ..Default::default() };
            let held_back = unsafe { on_key(0, WPARAM(0), LPARAM(&key as *const _ as isize)) }.0 == 1;
            (held_back, next().is_some())
        };
        let none = KBDLLHOOKSTRUCT_FLAGS(0);
        assert_eq!(press(none), (false, true));
        lock(true);
        assert!((1..=60).contains(&locked()));
        assert_eq!((press(none), press(LLKHF_UP)), ((true, false), (false, true)));
        lock(false);
        assert_eq!((locked(), press(none)), (0, (false, true)));
    }

    #[test]
    fn locked_keys_always_unlock() {
        assert_eq!(left(0, 5), 0);
        assert_eq!((left(60_000, 1), left(60_000, 60_000), left(60_000, 60_001)), (59_999, 0, 0));
        assert_eq!(left(10, u32::MAX - 9), 20, "across the restart of the clock");
    }

    #[test]
    fn only_real_keys_are_read() {
        let key = |vk, scan, flags| read(&KBDLLHOOKSTRUCT { vkCode: vk, scanCode: scan, flags, ..Default::default() });
        let none = KBDLLHOOKSTRUCT_FLAGS(0);
        assert_eq!(key(0x20, 0x39, none), Some((0x39, true)));
        assert_eq!(key(0x20, 0x39, LLKHF_UP), Some((0x39, false)));
        assert_eq!(key(0x20, 0, LLKHF_INJECTED), Some((0x39, true)), "without a scan code");
        assert_eq!(key(0x26, 0x48, LLKHF_EXTENDED).and_then(|(scan, _)| name(scan)), Some("arrUp"));
        assert_eq!(key(0xA1, 0x36, LLKHF_EXTENDED).and_then(|(scan, _)| name(scan)), Some("shiftRight"));
        assert_eq!(key(0xAF, 0, LLKHF_INJECTED), Some((keys::VOLUME_UP, true)), "a knob");
        assert_eq!(key(0xAE, 0x2E, LLKHF_EXTENDED | LLKHF_UP), Some((keys::VOLUME_DOWN, false)));
        // The letter KA from Avro, a space sent as text, the Ctrl of AltGr, the Shift of an arrow, and filler.
        for (vk, scan) in [(0xE7, 0x995), (0xE7, 0x20), (0xA2, 0x21D), (0xA0, 0x22A), (0xFF, 0x2A)] {
            assert_eq!(key(vk, scan, none), None);
        }
    }
}
