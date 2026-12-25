//! A see-through window that stays on top and lets the mouse through. Keys and the mouse's ring are drawn on it.

use crate::draw::{Canvas, Pen, Tools, rect};
use port::os;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

pub struct Layer {
    window: HWND,
    canvas: Canvas,
    /// The size of the window, which only grows, and of the last picture on it.
    size: (i32, i32),
    drawn: (i32, i32),
}

impl Layer {
    pub fn new(_: &Tools) -> Result<Layer> {
        Ok(Layer { window: create()?, canvas: Canvas::for_picture(1, 1)?, size: (1, 1), drawn: (1, 1) })
    }

    /// Shows a new picture at a place on the screen.
    pub fn paint(&mut self, tools: &Tools, (x, y): (i32, i32), (width, height): (i32, i32), strength: f32, draw: impl FnOnce(&Pen)) -> Result<()> {
        let density = os::density();
        let pixels = |length: i32| (length as f32 * density) as i32;
        if width > self.size.0 || height > self.size.1 {
            self.size = ((width.max(self.size.0) + 63) / 64 * 64, (height.max(self.size.1) + 63) / 64 * 64);
            self.canvas = Canvas::for_picture(pixels(self.size.0) as u32, pixels(self.size.1) as u32)?;
            self.drawn = self.size;
        }
        unsafe { SetWindowPos(self.window, None, x, y, self.size.0, self.size.1, SWP_NOZORDER | SWP_NOACTIVATE)? };
        // What the last picture had beyond this one goes away.
        let area = (width.max(self.drawn.0), height.max(self.drawn.1));
        self.drawn = (width, height);
        self.canvas.paint(tools, rect(0.0, 0.0, pixels(area.0) as f32, pixels(area.1) as f32), 0.0, true, |pen| {
            pen.zoomed(0.0, 0.0, density, || pen.faded(strength, || draw(pen)));
        });
        if !unsafe { IsWindowVisible(self.window) }.as_bool() {
            let _ = unsafe { ShowWindow(self.window, SW_SHOWNOACTIVATE) };
        }
        let area = RECT { left: 0, top: 0, right: pixels(area.0), bottom: pixels(area.1) };
        self.canvas.pixels(|picture, width| os::put(self.window, picture, width, area, 0.0));
        Ok(())
    }

    /// Moves the picture without drawing it again.
    pub fn place(&self, x: i32, y: i32) {
        let _ = unsafe { SetWindowPos(self.window, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    pub fn hide(&self) {
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
    }

    /// Panels and other windows that stay on top come in front when they are used.
    pub fn raise(&self) {
        let _ = unsafe { SetWindowPos(self.window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// The place of each screen, and its scale.
pub fn screens() -> Vec<(RECT, f32)> {
    os::screens().into_iter().map(|screen| (screen.area, screen.scale)).collect()
}

/// Where the mouse is.
pub fn pointer() -> Option<(i32, i32)> {
    let at = os::mouse();
    Some((at.x, at.y))
}

pub fn create() -> Result<HWND> {
    let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    unsafe { CreateWindowExW(style, w!("Static"), w!("KhotKhot layer"), WS_POPUP, 0, 0, 1, 1, None, None, HMODULE(0), None) }
}

/// Shows a square picture, of colors with their transparency first, in a window from `create`.
pub fn show(window: HWND, place: POINT, size: i32, pixels: &[u32]) -> Result<()> {
    unsafe {
        SetWindowPos(window, None, place.x, place.y, size, size, SWP_NOZORDER | SWP_NOACTIVATE)?;
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    }
    let picture: Vec<u8> = pixels.iter().flat_map(|pixel| pixel.rotate_left(8).to_be_bytes()).collect();
    os::put(window, &picture, size as usize, RECT { left: 0, top: 0, right: size, bottom: size }, 0.0);
    Ok(())
}
