//! Hears every key and mouse button, in all programs. X11 tells this to any program. Wayland does not, so there the
//! kernel's own devices are read, which the user has to allow once.

use crate::Heard;
use std::collections::HashMap;
use std::fs::{File, read_dir};
use std::io::{ErrorKind, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, EventMask, XIEventMask};
use x11rb::rust_connection::RustConnection;

static TROUBLE: AtomicU8 = AtomicU8::new(0);
static FOLLOW: AtomicBool = AtomicBool::new(false);
static HOLD: AtomicBool = AtomicBool::new(false);
static LINK: OnceLock<(Arc<RustConnection>, u32)> = OnceLock::new();

/// Why no keys arrive, if that is so.
pub fn trouble() -> Option<&'static str> {
    match TROUBLE.load(Relaxed) {
        0 => None,
        1 => Some("KhotKhot may not hear the keyboard yet. Run: sudo usermod -aG input $USER, then sign in again."),
        _ => Some("KhotKhot cannot reach the keyboard here."),
    }
}

pub fn hear(act: fn(Heard)) {
    thread::spawn(move || {
        if super::is_wayland() {
            read_devices(act);
        } else if listen(act).is_none() {
            TROUBLE.store(2, Relaxed);
        }
    });
}

/// Movements come often, so they are only asked for when something follows the mouse.
pub fn follow_mouse(on: bool) {
    if FOLLOW.swap(on, Relaxed) != on {
        ask();
    }
}

/// Only for the devices of the kernel. `hold_keys` does this for X11.
pub fn hold_devices(on: bool) {
    HOLD.store(on, Relaxed);
}

fn ask() -> Option<()> {
    let (link, root) = LINK.get()?;
    let mut mask = XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_BUTTON_RELEASE;
    if FOLLOW.load(Relaxed) {
        mask = mask | XIEventMask::RAW_MOTION;
    }
    // 1 stands for all keyboards and mice together.
    link.xinput_xi_select_events(*root, &[EventMask { deviceid: 1, mask: vec![mask] }]).ok()?;
    link.flush().ok()
}

fn listen(act: fn(Heard)) -> Option<()> {
    let (link, screen) = x11rb::connect(None).ok()?;
    let root = link.setup().roots.get(screen)?.root;
    link.xinput_xi_query_version(2, 2).ok()?.reply().ok()?;
    let link = Arc::new(link);
    let _ = LINK.set((link.clone(), root));
    ask()?;
    loop {
        match link.wait_for_event().ok()? {
            Event::XinputRawKeyPress(event) => act(Heard::Key(scan(event.detail as u16 - 8), true)),
            Event::XinputRawKeyRelease(event) => act(Heard::Key(scan(event.detail as u16 - 8), false)),
            Event::XinputRawButtonPress(event) => button(event.detail, true).into_iter().for_each(act),
            Event::XinputRawButtonRelease(event) => button(event.detail, false).into_iter().for_each(act),
            Event::XinputRawMotion(_) => act(Heard::Moved),
            _ => {}
        }
    }
}

fn button(number: u32, down: bool) -> Option<Heard> {
    match number {
        1 => Some(Heard::Button(0, down)),
        3 => Some(Heard::Button(1, down)),
        2 => Some(Heard::Button(2, down)),
        8 => Some(Heard::Button(3, down)),
        9 => Some(Heard::Button(4, down)),
        4 | 5 if down => Some(Heard::Wheel(number == 4)),
        _ => None,
    }
}

/// The kernel numbers most keys like the scan codes of the first PCs, but not the ones that came later.
#[rustfmt::skip]
const LATER: [(u16, u16); 22] = [
    (96, 0x11C), (97, 0x11D), (98, 0x135), (99, 0x137), (100, 0x138), (102, 0x147), (103, 0x148), (104, 0x149), (105, 0x14B),
    (106, 0x14D), (107, 0x14F), (108, 0x150), (109, 0x151), (110, 0x152), (111, 0x153), (113, 0x120), (114, 0x12E), (115, 0x130),
    (125, 0x15B), (126, 0x15C), (127, 0x15D), (464, 0x163),
];

/// The scan code for the kernel's number of a key. Keys without one get a number that no pack knows.
pub fn scan(code: u16) -> u16 {
    if code <= 88 { code } else { LATER.iter().find(|(from, _)| *from == code).map_or(0x200 | code & 0x1ff, |(_, to)| *to) }
}

/// The kernel's number for a scan code.
pub fn code(scan: u16) -> Option<u16> {
    if scan <= 88 { Some(scan) } else { LATER.iter().find(|(_, to)| *to == scan).map(|(from, _)| *from) }
}

const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const REL_WHEEL: u16 = 8;
const BTN_LEFT: u16 = 0x110;
/// Asks a device which keys it has.
const KEYS: libc::c_ulong = 2 << 30 | 96 << 16 | (b'E' as libc::c_ulong) << 8 | 0x21;
/// Keeps a device away from all other programs.
const GRAB: libc::c_ulong = 1 << 30 | 4 << 16 | (b'E' as libc::c_ulong) << 8 | 0x90;

fn read_devices(act: fn(Heard)) {
    let mut open: HashMap<PathBuf, File> = HashMap::new();
    let mut held = false;
    // One event: the time in 16 bytes, then its type, number and value.
    let mut data = [0u8; 24 * 64];
    let mut rest = 0;
    loop {
        if rest == 0 {
            // Keyboards come and go.
            find(&mut open);
            rest = 12;
        }
        let hold = HOLD.load(Relaxed);
        if hold != held {
            held = hold;
            for file in open.values().filter(|file| has(file, &[30])) {
                unsafe { libc::ioctl(file.as_raw_fd(), GRAB as _, hold as libc::c_int) };
            }
        }
        if open.is_empty() {
            thread::sleep(Duration::from_secs(3));
            rest = 0;
            continue;
        }
        let files: Vec<PathBuf> = open.keys().cloned().collect();
        let mut list: Vec<_> = files.iter().map(|file| libc::pollfd { fd: open[file].as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
        if unsafe { libc::poll(list.as_mut_ptr(), list.len() as _, 250) } <= 0 {
            rest -= 1;
            continue;
        }
        for (name, _) in files.iter().zip(&list).filter(|(_, state)| state.revents != 0) {
            let count = match open.get_mut(name).map(|file| file.read(&mut data)) {
                Some(Ok(count)) => count,
                Some(Err(error)) if error.kind() == ErrorKind::WouldBlock => 0,
                _ => {
                    open.remove(name);
                    0
                }
            };
            data[..count].chunks_exact(24).filter_map(read).for_each(act);
        }
    }
}

fn read(event: &[u8]) -> Option<Heard> {
    let number = |at: usize| u16::from_le_bytes([event[at], event[at + 1]]);
    let (kind, code, value) = (number(16), number(18), i32::from_le_bytes(event[20..24].try_into().ok()?));
    match (kind, code) {
        (EV_REL, REL_WHEEL) if value != 0 => Some(Heard::Wheel(value > 0)),
        (EV_KEY, 0x110..=0x116) => {
            let button = [0, 1, 2, 3, 4, 4, 3][(code - BTN_LEFT) as usize];
            Some(Heard::Button(button, value != 0))
        }
        // Buttons of pads and touches of screens are not keys.
        (EV_KEY, 1..=0xff | 0x1d0) => Some(Heard::Key(scan(code), value != 0)),
        _ => None,
    }
}

/// Whether a device has any of these keys.
fn has(file: &File, keys: &[u16]) -> bool {
    let mut bits = [0u8; 96];
    let known = unsafe { libc::ioctl(file.as_raw_fd(), KEYS as _, bits.as_mut_ptr()) } >= 0;
    known && keys.iter().any(|key| bits[*key as usize / 8] >> (key % 8) & 1 == 1)
}

fn find(open: &mut HashMap<PathBuf, File>) {
    let mut refused = false;
    for entry in read_dir("/dev/input").into_iter().flatten().flatten() {
        let path = entry.path();
        if !entry.file_name().to_string_lossy().starts_with("event") || open.contains_key(&path) {
            continue;
        }
        match File::options().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(&path) {
            // The letter A, louder, and the left button.
            Ok(file) if has(&file, &[30, 115, BTN_LEFT]) => _ = open.insert(path, file),
            Ok(_) => {}
            Err(error) => refused |= error.kind() == ErrorKind::PermissionDenied,
        }
    }
    let keyboard = open.values().any(|file| has(file, &[30]));
    TROUBLE.store(if keyboard { 0 } else if refused { 1 } else { 2 }, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_of_the_kernel_become_keys() {
        assert_eq!([30, 88, 96, 125].map(scan), [0x1E, 0x58, 0x11C, 0x15B]);
        assert!(LATER.iter().all(|(from, _)| code(scan(*from)) == Some(*from)));
        let event = |kind: u16, code: u16, value: i32| {
            let mut bytes = [0u8; 24];
            bytes[16..18].copy_from_slice(&kind.to_le_bytes());
            bytes[18..20].copy_from_slice(&code.to_le_bytes());
            bytes[20..].copy_from_slice(&value.to_le_bytes());
            read(&bytes)
        };
        assert_eq!(event(EV_KEY, 103, 1), Some(Heard::Key(0x148, true)));
        assert_eq!(event(EV_KEY, 30, 0), Some(Heard::Key(0x1E, false)));
        assert_eq!(event(EV_KEY, 0x111, 1), Some(Heard::Button(1, true)));
        assert_eq!(event(EV_REL, REL_WHEEL, -1), Some(Heard::Wheel(false)));
        // The end of a report, a touch, and a movement.
        assert_eq!([event(0, 0, 0), event(EV_KEY, 0x14a, 1), event(EV_REL, 0, 5)], [None; 3]);
    }
}
