//! A see-through window that stays on top and lets the mouse through. Keys and the mouse's ring are drawn on it.

use crate::draw::{Canvas, Pen, Tools, on_few_cores, rect};
use std::mem::size_of;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1DCRenderTarget;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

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
            let (window, dc) = (crate::corners::create()?, unsafe { CreateCompatibleDC(None) });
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

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap);
        }
    }
}
