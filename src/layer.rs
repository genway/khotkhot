//! A see-through window that stays on top and lets the mouse through. Keys and the mouse's ring are drawn on it.

use crate::draw::{Canvas, Pen, Tools, on_few_cores, rect};
use std::mem::size_of;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1DCRenderTarget;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

pub struct Layer {
    window: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    size: (i32, i32),
    target: ID2D1DCRenderTarget,
    canvas: Canvas,
}

impl Layer {
    pub fn new(tools: &Tools) -> Result<Layer> {
        on_few_cores(|| {
            let (target, canvas) = Canvas::for_picture(tools)?;
            let (window, dc) = (create()?, unsafe { CreateCompatibleDC(None) });
            let mut layer = Layer { window, dc, bitmap: HBITMAP::default(), size: (0, 0), target, canvas };
            // The threads start with the first picture.
            layer.paint(tools, (0, 0), (1, 1), 0.0, |_| ())?;
            layer.hide();
            Ok(layer)
        })
    }

    /// Shows a new picture at a place on the screen, in pixels.
    pub fn paint(&mut self, tools: &Tools, (x, y): (i32, i32), (width, height): (i32, i32), strength: f32, draw: impl FnOnce(&Pen)) -> Result<()> {
        unsafe {
            if width > self.size.0 || height > self.size.1 {
                self.grow((width.max(self.size.0) + 63) / 64 * 64, (height.max(self.size.1) + 63) / 64 * 64)?;
            }
            let area = RECT { left: 0, top: 0, right: width, bottom: height };
            self.target.BindDC(self.dc, &area)?;
            if !self.canvas.paint(tools, rect(0.0, 0.0, width as f32, height as f32), 0.0, true, draw) {
                // The next picture is drawn on a new surface.
                (self.target, self.canvas) = Canvas::for_picture(tools)?;
                return Ok(());
            }
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: (strength.clamp(0.0, 1.0) * 255.0).round() as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let (place, size, start) = (POINT { x, y }, SIZE { cx: width, cy: height }, POINT::default());
            UpdateLayeredWindow(self.window, None, Some(&place), Some(&size), self.dc, Some(&start), COLORREF(0), Some(&blend), ULW_ALPHA)?;
            let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
        }
        Ok(())
    }

    unsafe fn grow(&mut self, width: i32, height: i32) -> Result<()> {
        unsafe {
            let (bitmap, _) = picture(self.dc, width, height)?;
            SelectObject(self.dc, bitmap);
            let _ = DeleteObject(std::mem::replace(&mut self.bitmap, bitmap));
        }
        self.size = (width, height);
        Ok(())
    }

    /// Moves the picture without drawing it again.
    pub fn place(&self, x: i32, y: i32) {
        let _ = unsafe { SetWindowPos(self.window, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }

    pub fn hide(&self) {
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
    }

    /// The taskbar and other windows that stay on top come in front when they are used.
    pub fn raise(&self) {
        let _ = unsafe { SetWindowPos(self.window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

/// An empty picture with transparency, and its pixels.
pub unsafe fn picture(dc: HDC, width: i32, height: i32) -> Result<(HBITMAP, *mut u32)> {
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: -height,
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    let (info, mut pixels) = (BITMAPINFO { bmiHeader: header, ..Default::default() }, std::ptr::null_mut());
    let bitmap = unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, None, 0)? };
    Ok((bitmap, pixels.cast()))
}

/// The place of each screen, and its scale.
pub fn screens() -> Vec<(RECT, f32)> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, area: *mut RECT, list: LPARAM) -> BOOL {
        let (mut dpi, mut same) = (96, 96);
        unsafe {
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            (*(list.0 as *mut Vec<(RECT, f32)>)).push((*area, dpi as f32 / 96.0));
        }
        TRUE
    }
    let mut list = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut list as *mut _ as isize)) };
    list
}

pub fn create() -> Result<HWND> {
    let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    unsafe { CreateWindowExW(style, w!("Static"), None, WS_POPUP | WS_VISIBLE, 0, 0, 0, 0, None, None, GetModuleHandleW(None)?, None) }
}

/// Where the mouse is. None while a program hides it.
pub fn pointer() -> Option<(i32, i32)> {
    let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    let shown = unsafe { GetCursorInfo(&mut info) }.is_ok() && info.flags.0 & CURSOR_SHOWING.0 != 0;
    shown.then_some((info.ptScreenPos.x, info.ptScreenPos.y))
}

/// Shows a square picture in a window from `create`.
pub fn show(window: HWND, place: POINT, size: i32, pixels: &[u32]) -> Result<()> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let result = picture(dc, size, size).and_then(|(bitmap, to)| {
            std::slice::from_raw_parts_mut(to, (size * size) as usize).copy_from_slice(pixels);
            let before = SelectObject(dc, bitmap);
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let area = SIZE { cx: size, cy: size };
            let result = UpdateLayeredWindow(window, None, Some(&place), Some(&area), dc, Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, before);
            let _ = DeleteObject(bitmap);
            result
        });
        let _ = DeleteDC(dc);
        result
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap);
        }
    }
}
