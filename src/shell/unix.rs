//! What the app asks of Linux and the Mac: its window, the tray and shortcuts.

use crate::dials::Dial;
use crate::keys;
use crate::ui::Id;
use crate::{App, CLASS, OPEN, TRAY, on_message, open as open_window, with};
use port::os;
use std::io::{Read, Write};
use std::mem::size_of;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::{fs, thread};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

/// Nobody else changes cursors here.
pub const CURSORS: usize = usize::MAX;

/// What happens to the icon in the tray.
#[derive(Clone, Copy)]
pub enum Tray {
    New,
    Changed,
    Gone,
}

impl App {
    /// Other systems do not ding at keys that go nowhere.
    pub fn mute_ding(&mut self, mute: bool) {
        self.ding_muted = mute;
    }

    /// Whether the window is see-through.
    pub fn dress(&self) -> bool {
        false
    }

    pub fn tray(&self, change: Tray) {
        if cfg!(test) {
            return;
        }
        match change {
            Tray::New | Tray::Changed => os::tray(self.window, TRAY, !self.settings.paused, self.settings.dials.on(Dial::Shown), picture),
            Tray::Gone => os::no_tray(),
        }
    }

    /// Shows a short message, without a sound.
    pub fn tell(&self, text: &str) {
        os::tell(text);
    }
}

/// The tray's picture: red, green, blue and transparency for each pixel, and how many are in a row.
fn picture(on: bool) -> (Vec<u8>, i32) {
    let icon: &[u8] = if on { include_bytes!("../../khotkhot.ico") } else { include_bytes!("../../khotkhot-off.ico") };
    let number = |at: usize| u32::from_le_bytes(icon[at..at + 4].try_into().unwrap()) as usize;
    // The one with 48 pixels, whose rows go from the bottom up. Its colors begin after a head of 40 bytes.
    let entry = icon[6..].chunks(16).position(|entry| entry[0] == 48).expect("a size of 48") * 16 + 6;
    let colors = &icon[number(entry + 12) + 40..][..48 * 48 * 4];
    (colors.chunks_exact(48 * 4).rev().flatten().copied().collect::<Vec<u8>>().chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect(), 48)
}

/// A choice from the tray's own menu.
pub fn chosen(choice: usize) {
    let window = with(|app| app.window).unwrap_or_default();
    match choice {
        1 => _ = with(|app| app.activate(Id::Power)),
        2 => _ = with(|app| app.activate(Id::Turn(Dial::Shown))),
        3 => _ = with(|app| app.switch(1)),
        4 => _ = with(|app| app.switch(-1)),
        6 => {
            with(|app| app.go(crate::ui::View::Settings));
            open_window(window);
            with(App::refresh);
        }
        7 => _ = unsafe { DestroyWindow(window) },
        _ => open_window(window),
    }
}

/// Menus have no backdrop here.
pub fn dress_menu(_: HWND, _: bool) -> bool {
    false
}

/// Opens a page of the web.
pub fn open(address: &str) {
    os::open(address);
}

pub fn animations() -> bool {
    os::animations()
}

/// Asks for the shortcuts, or gives them back. Returns whether the first one, which turns sounds on and off, was free.
pub fn shortcuts(_: HWND, on: bool) -> bool {
    let free = ["k", "pgUp", "pgDn", "v"].iter().zip(1..).map(|(key, id)| os::grab(id, keys::scan(key), on && !cfg!(test)));
    free.collect::<Vec<_>>()[0] && on
}

/// Tells the app whenever another program comes to the front.
pub fn watch_front() {
    os::watch_front(came_forward);
    came_forward();
}

fn came_forward() {
    let (name, own) = os::front().unzip();
    with(|app| app.app_came_forward(name, own == Some(true)));
}

/// The first copy of the app that runs, until this is dropped.
pub struct First(PathBuf);

impl Drop for First {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

static WINDOW: AtomicUsize = AtomicUsize::new(0);

/// None when another copy runs already, which then comes forward.
pub fn first() -> Result<Option<First>> {
    let place = os::runtime().join("khotkhot.sock");
    if UnixStream::connect(&place).and_then(|mut other| other.write_all(&[1])).is_ok() {
        return Ok(None);
    }
    // A copy that crashed leaves this behind.
    let _ = fs::remove_file(&place);
    let _ = place.parent().map(fs::create_dir_all);
    let door = UnixListener::bind(&place)?;
    thread::spawn(move || {
        for mut other in door.incoming().flatten() {
            if other.read(&mut [0]).is_ok_and(|count| count == 1) {
                let _ = unsafe { PostMessageW(HWND(WINDOW.load(Relaxed) as _), OPEN, WPARAM(0), LPARAM(0)) };
            }
        }
    });
    Ok(Some(First(place)))
}

/// The rectangles that need paint.
pub fn changed_parts(window: HWND) -> Vec<RECT> {
    port::dirty(window)
}

pub fn create_window() -> Result<HWND> {
    let class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(on_message), lpszClassName: CLASS, ..Default::default() };
    unsafe {
        RegisterClassExW(&class);
        let window = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, w!("KhotKhot"), WINDOW_STYLE(0), 0, 0, 100, 100, None, None, HMODULE(0), None)?;
        WINDOW.store(window.0 as usize, Relaxed);
        Ok(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tray_has_both_pictures() {
        for on in [true, false] {
            let (colors, size) = picture(on);
            assert_eq!(colors.len(), (size * size * 4) as usize);
            assert!(colors.chunks_exact(4).any(|pixel| pixel[3] == 255));
        }
    }
}
