//! Hears each key before other programs do. Bangla keyboards such as Avro, and key remappers, swallow the real key and
//! type something else in its place, often with extra Backspaces. Raw Input reports only what they typed.

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW, VK_PACKET};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sent to the window with the scan code and whether the key went down.
pub const KEY: u32 = WM_APP + 8;
const RENEW: u32 = WM_APP;
/// Programs answer a real key within this time.
const ANSWER_MS: u32 = 500;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// When the last real key moved.
static REAL: AtomicU32 = AtomicU32::new(0);

/// Windows waits for the hook at every key, so it has a thread that does nothing else.
pub fn start(window: HWND) {
    WINDOW.store(window.0 as isize, Relaxed);
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let hook = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), GetModuleHandleW(None).unwrap_or_default(), 0).ok();
        let mut current = hook();
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.message == RENEW {
                if let Some(old) = std::mem::replace(&mut current, hook()) {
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

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let key = *(lparam.0 as *const KBDLLHOOKSTRUCT);
            let now = GetTickCount();
            let typed = key.flags.contains(LLKHF_INJECTED);
            if !typed {
                REAL.store(now, Relaxed);
            }
            if !typed || now.wrapping_sub(REAL.load(Relaxed)) > ANSWER_MS {
                if typed {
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
    // Text without keys, filler codes, and the extra Ctrl and Shift that Windows adds to AltGr and the arrows.
    if key.vkCode == VK_PACKET.0 as u32 || key.vkCode == 255 || key.scanCode > 0xFF {
        return None;
    }
    // Remappers and on-screen keyboards can omit the scan code.
    let scan = if key.scanCode != 0 { key.scanCode } else { unsafe { MapVirtualKeyW(key.vkCode, MAPVK_VK_TO_VSC) } } as u16;
    // Hooks mark the right Shift as extended, unlike the keyboard.
    let extended = key.flags.contains(LLKHF_EXTENDED) && scan != 0x36;
    Some((scan | (extended as u16) << 8, !key.flags.contains(LLKHF_UP)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::name;

    #[test]
    fn only_real_keys_are_read() {
        let key = |vk, scan, flags| read(&KBDLLHOOKSTRUCT { vkCode: vk, scanCode: scan, flags, ..Default::default() });
        let none = KBDLLHOOKSTRUCT_FLAGS(0);
        assert_eq!(key(0x20, 0x39, none), Some((0x39, true)));
        assert_eq!(key(0x20, 0x39, LLKHF_UP), Some((0x39, false)));
        assert_eq!(key(0x20, 0, LLKHF_INJECTED), Some((0x39, true)), "without a scan code");
        assert_eq!(key(0x26, 0x48, LLKHF_EXTENDED).and_then(|(scan, _)| name(scan)), Some("arrUp"));
        assert_eq!(key(0xA1, 0x36, LLKHF_EXTENDED).and_then(|(scan, _)| name(scan)), Some("shiftRight"));
        // The letter KA from Avro, a space sent as text, the Ctrl of AltGr, the Shift of an arrow, and filler.
        for (vk, scan) in [(0xE7, 0x995), (0xE7, 0x20), (0xA2, 0x21D), (0xA0, 0x22A), (0xFF, 0x2A)] {
            assert_eq!(key(vk, scan, none), None);
        }
    }
}
