//! Hears every key and mouse button, in all programs, once the user allows it. Password fields stay silent by themselves:
//! a Mac tells nobody what is typed there.

use crate::Heard;
use crate::Win32::Foundation::POINT;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use std::ffi::{c_uchar, c_void};
use std::ptr::null_mut;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU8, Ordering::Relaxed};
use std::thread;
use std::time::Duration;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: f64,
    y: f64,
}

type Tap = unsafe extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    fn CGEventTapCreate(place: u32, order: u32, listens: u32, events: u64, act: Tap, user: *mut c_void) -> *mut c_void;
    fn CGEventTapEnable(tap: *mut c_void, on: bool);
    fn CGEventGetIntegerValueField(event: *mut c_void, field: u32) -> i64;
    fn CGEventGetFlags(event: *mut c_void) -> u64;
    fn CGEventCreate(source: *mut c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *mut c_void) -> Point;
    fn CGEventSourceFlagsState(state: i32) -> u64;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> c_uchar;
    static kAXTrustedCheckOptionPrompt: *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFMachPortCreateRunLoopSource(memory: *const c_void, port: *mut c_void, order: isize) -> *mut c_void;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(run: *mut c_void, source: *mut c_void, mode: *const c_void);
    fn CFRunLoopRun();
    fn CFRelease(thing: *const c_void);
    fn CFDataGetBytePtr(data: *const c_void) -> *const u8;
    static kCFRunLoopCommonModes: *const c_void;
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> c_uchar;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut c_void;
    fn TISGetInputSourceProperty(source: *mut c_void, name: *const c_void) -> *mut c_void;
    static kTISPropertyUnicodeKeyLayoutData: *const c_void;
    fn LMGetKbdType() -> u8;
    #[allow(clippy::too_many_arguments)]
    fn UCKeyTranslate(
        layout: *const u8, key: u16, action: u16, modifiers: u32, keyboard: u32, options: u32, dead: *mut u32, most: usize, length: *mut usize,
        text: *mut u16,
    ) -> i32;
}

static TROUBLE: AtomicU8 = AtomicU8::new(0);
static HEARS: OnceLock<fn(Heard)> = OnceLock::new();
static EARS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
/// The one that holds keys back, while the keyboard is locked.
static GATE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static FOLLOW: AtomicBool = AtomicBool::new(false);

pub fn trouble() -> Option<&'static str> {
    (TROUBLE.load(Relaxed) != 0).then_some("Allow KhotKhot in System Settings > Privacy & Security > Input Monitoring.")
}

pub fn follow_mouse(on: bool) {
    FOLLOW.store(on, Relaxed);
}

/// Whether a password field has the keyboard.
pub fn is_secret() -> bool {
    unsafe { IsSecureEventInputEnabled() != 0 }
}

pub fn mouse() -> POINT {
    unsafe {
        let event = CGEventCreate(null_mut());
        let at = if event.is_null() { Point::default() } else { CGEventGetLocation(event) };
        if !event.is_null() {
            CFRelease(event);
        }
        POINT { x: at.x.floor() as i32, y: at.y.floor() as i32 }
    }
}

const KEY_DOWN: u32 = 10;
const KEY_UP: u32 = 11;
const FLAGS: u32 = 12;
/// Keys for loudness and light.
const SPECIAL: u32 = 14;
/// Left, right and other buttons, down and up, with movements.
const MOUSE: [u32; 11] = [1, 2, 3, 4, 5, 6, 7, 22, 25, 26, 27];

fn bits(events: &[u32]) -> u64 {
    events.iter().map(|event| 1 << event).sum()
}

/// Runs a tap on a thread of its own, and tries again while it is not allowed.
fn tap(listens: bool, events: u64, act: Tap, place: &'static AtomicPtr<c_void>) {
    thread::spawn(move || unsafe {
        loop {
            // In front of others, for this session.
            let port = CGEventTapCreate(1, 0, listens as u32, events, act, null_mut());
            if !port.is_null() && (!listens || CGPreflightListenEventAccess()) {
                TROUBLE.fetch_and(!(listens as u8), Relaxed);
                place.store(port, Relaxed);
                let source = CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0);
                CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
                CGEventTapEnable(port, listens);
                return CFRunLoopRun();
            }
            if !port.is_null() {
                CFRelease(port);
            }
            if !listens {
                return;
            }
            TROUBLE.store(1, Relaxed);
            thread::sleep(Duration::from_secs(2));
        }
    });
}

pub fn hear(act: fn(Heard)) {
    let _ = HEARS.set(act);
    if !unsafe { CGPreflightListenEventAccess() } {
        // Shows the question of the Mac, once.
        TROUBLE.store(1, Relaxed);
        unsafe { CGRequestListenEventAccess() };
    }
    tap(true, bits(&[KEY_DOWN, KEY_UP, FLAGS, SPECIAL]) | bits(&MOUSE), heard, &EARS);
}

/// Keeps every key away from other programs, or lets them through again. This needs one more permission, and the Mac
/// asks for it the first time.
pub fn hold_keys(on: bool) {
    unsafe {
        let gate = GATE.load(Relaxed);
        if !gate.is_null() {
            return CGEventTapEnable(gate, on);
        }
        if !on {
            return;
        }
        let yes: *mut AnyObject = msg_send![class!(NSNumber), numberWithBool: true];
        let name = kAXTrustedCheckOptionPrompt.cast::<AnyObject>();
        let ask: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithObject: yes, forKey: name];
        if AXIsProcessTrustedWithOptions(ask.cast()) != 0 {
            tap(false, bits(&[KEY_DOWN, KEY_UP, FLAGS]), stop, &GATE);
            thread::spawn(|| {
                thread::sleep(Duration::from_millis(200));
                let gate = GATE.load(Relaxed);
                if !gate.is_null() {
                    CGEventTapEnable(gate, true);
                }
            });
        }
    }
}

unsafe extern "C" fn stop(_: *mut c_void, kind: u32, event: *mut c_void, _: *mut c_void) -> *mut c_void {
    // Keys that come up may pass, or they would stay down.
    if kind == KEY_DOWN { null_mut() } else { event }
}

unsafe extern "C" fn heard(_: *mut c_void, kind: u32, event: *mut c_void, _: *mut c_void) -> *mut c_void {
    let Some(say) = HEARS.get() else { return event };
    let number = |field| unsafe { CGEventGetIntegerValueField(event, field) };
    match kind {
        KEY_DOWN | KEY_UP => say(Heard::Key(scan(number(9) as u16), kind == KEY_DOWN)),
        FLAGS => {
            let (code, flags) = (number(9) as u16, unsafe { CGEventGetFlags(event) });
            match SIDES.iter().find(|(key, _)| *key == code) {
                // Caps Lock only tells that it has changed.
                Some((57, _)) => [true, false].into_iter().for_each(|down| say(Heard::Key(scan(code), down))),
                Some((_, bit)) => say(Heard::Key(scan(code), flags & bit != 0)),
                None => {}
            }
        }
        SPECIAL => {
            let (what, data): (i16, isize) = unsafe {
                let event: *mut AnyObject = msg_send![class!(NSEvent), eventWithCGEvent: event];
                if event.is_null() { (0, 0) } else { (msg_send![event, subtype], msg_send![event, data1]) }
            };
            let key = match data >> 16 & 0xffff {
                0 => 0x130,
                1 => 0x12E,
                7 => 0x120,
                _ => return event,
            };
            if what == 8 {
                say(Heard::Key(key, data >> 8 & 0xff == 0x0A));
            }
        }
        1..=4 => say(Heard::Button((kind > 2) as u16, kind % 2 == 1)),
        25 | 26 => {
            let button = [2, 3, 4].get((number(3) - 2).max(0) as usize).copied();
            button.into_iter().for_each(|button| say(Heard::Button(button, kind == 25)));
        }
        22 => {
            // Fingers on glass send many small steps, and are not a wheel.
            let (turned, smooth) = (number(11), number(88));
            if turned != 0 && smooth == 0 {
                say(Heard::Wheel(turned > 0));
            }
        }
        5 | 6 | 7 | 27 if FOLLOW.load(Relaxed) => say(Heard::Moved),
        // The Mac turns off a tap that was slow once.
        0xFFFF_FFFE | 0xFFFF_FFFF => {
            let ears = EARS.load(Relaxed);
            if !ears.is_null() {
                unsafe { CGEventTapEnable(ears, true) };
            }
        }
        _ => {}
    }
    event
}

/// The bit that tells whether each modifier is down: left Control, both Shifts, both Commands, both Options, right
/// Control, Caps Lock and fn.
const SIDES: [(u16, u64); 10] = [
    (59, 0x1),
    (56, 0x2),
    (60, 0x4),
    (55, 0x8),
    (54, 0x10),
    (58, 0x20),
    (61, 0x40),
    (62, 0x2000),
    (57, 0x1_0000),
    (63, 0x80_0000),
];

/// Scan codes in the order of the Mac's own numbers. 0 is a number without a key.
#[rustfmt::skip]
const CODES: [u16; 127] = [
    0x1E, 0x1F, 0x20, 0x21, 0x23, 0x22, 0x2C, 0x2D, 0x2E, 0x2F, 0x56, 0x30, 0x10, 0x11, 0x12, 0x13,
    0x15, 0x14, 0x02, 0x03, 0x04, 0x05, 0x07, 0x06, 0x0D, 0x0A, 0x08, 0x0C, 0x09, 0x0B, 0x1B, 0x18,
    0x16, 0x1A, 0x17, 0x19, 0x1C, 0x26, 0x24, 0x28, 0x25, 0x27, 0x2B, 0x33, 0x35, 0x31, 0x32, 0x34,
    0x0F, 0x39, 0x29, 0x0E, 0, 0x01, 0x15C, 0x15B, 0x2A, 0x3A, 0x38, 0x1D, 0x36, 0x138, 0x11D, 0x163,
    0, 0x53, 0, 0x37, 0, 0x4E, 0, 0x45, 0x130, 0x12E, 0x120, 0x135, 0x11C, 0, 0x4A, 0,
    0, 0, 0x52, 0x4F, 0x50, 0x51, 0x4B, 0x4C, 0x4D, 0x47, 0, 0x48, 0x49, 0, 0, 0,
    0x3F, 0x40, 0x41, 0x3D, 0x42, 0x43, 0, 0x57, 0, 0, 0, 0, 0, 0x44, 0, 0x58,
    0, 0, 0x152, 0x147, 0x149, 0x153, 0x3E, 0x14F, 0x3C, 0x151, 0x3B, 0x14B, 0x14D, 0x150, 0x148,
];

fn scan(code: u16) -> u16 {
    CODES.get(code as usize).copied().filter(|scan| *scan != 0).unwrap_or(0x200 | code)
}

/// The Mac's number for a scan code.
pub fn code(scan: u16) -> Option<u16> {
    CODES.iter().position(|code| *code == scan).map(|code| code as u16)
}

/// Which of Control, Shift, Option and Command are down.
pub fn modifiers() -> Option<[bool; 4]> {
    let flags = unsafe { CGEventSourceFlagsState(0) };
    Some([0x4_0000, 0x2_0000, 0x8_0000, 0x10_0000].map(|bit| flags & bit != 0))
}

/// What a key writes in the layout that is in use. Only for the first thread.
pub fn typed(scan: u16, shift: bool) -> Option<String> {
    let code = code(scan)?;
    // The app asks from one thread, but tests from many, and a Mac ends a program that asks twice at the same time.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|broken| broken.into_inner());
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let (mut dead, mut length, mut units) = (0, 0, [0u16; 4]);
        let caps = CGEventSourceFlagsState(0) & 0x1_0000 != 0;
        let modifiers = (shift as u32) << 1 | (caps as u32) << 2;
        // 3 asks what the key shows, and 1 leaves out accents that wait for their letter.
        let known = !data.is_null()
            && UCKeyTranslate(CFDataGetBytePtr(data), code, 3, modifiers, LMGetKbdType() as u32, 1, &mut dead, 4, &mut length, units.as_mut_ptr()) == 0;
        CFRelease(source);
        let text = String::from_utf16(&units[..length.min(4)]).ok().filter(|_| known)?;
        (!text.is_empty() && !text.chars().any(|c| c.is_control() || c.is_whitespace() || ('\u{f700}'..='\u{f8ff}').contains(&c))).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_one_scan_code() {
        assert_eq!([0, 36, 51, 54, 58, 123, 126].map(scan), [0x1E, 0x1C, 0x0E, 0x15C, 0x38, 0x14B, 0x148]);
        for (at, scan) in CODES.iter().enumerate().filter(|(_, scan)| **scan != 0) {
            assert_eq!(code(*scan), Some(at as u16), "{scan:#x}");
        }
    }
}
