//! Puts the user's own mouse cursor in the place of the one that Windows has. The drawings are the app's own.

use crate::dials::{Dial, Dials};
use crate::draw::{Canvas, Fill, Pen, Tools, on_few_cores, rect};
use crate::layer::picture;
use crate::ui::WHITE;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// The first ones point with their tip, and the rest with their middle. In the order of `dials::CURSORS`, in a square of 32.
const TIPS: [&str; 9] = [
    "M0,0 V25 L6,19.5 10,28.5 14,26.8 10.2,18 H18 Z",
    "M1,3.4 Q0,0 3.4,1 L25,9.6 Q28.4,11.4 25,13 L16.4,16.4 13,25 Q11.4,28.4 9.6,25 Z",
    "M0,0 L27,11 14.5,14.5 11,27 Z",
    "M0,0 V26 L7.6,18.4 H18.4 Z",
    "M0,0 L6,28 13,13 28,6 Z",
    "M0,0 H3 V3 H6 V6 H9 V9 H12 V12 H15 V15 H18 V18 H12 V21 H15 V27 H9 V21 H6 V24 H3 V27 H0 Z",
    "M-3,3 Q-3,0 0,0 3,0 3,3 V11 L11,12.6 Q15,13.6 14.6,17.6 L13.6,24 Q13,27 10,27 H1 Q-1.6,27 -3,24.8 L-9,16.4 Q-10.4,13.8 -8,12.8 -6,12 -4.4,13.8 L-3,15.4 Z",
    "M0,0 L3,9 20,26 26,20 9,3 Z",
    "M0,0 H13 Q26,0 26,13 26,26 13,26 0,26 0,13 Z",
];
/// How far a drawing reaches from its point, with its edge.
const REACH: f32 = 34.0;

/// Draws a cursor with its point at the pen's origin.
pub fn draw(pen: &Pen, dials: &Dials) {
    let color = dials.get(Dial::Tint) << 8 | 0xff;
    let [r, g, b, _] = color.to_be_bytes().map(|part| part as f32);
    // An edge in the other tone keeps it visible on every page.
    let edge = if r * 0.3 + g * 0.59 + b * 0.11 > 170.0 { 0x1b1a18ff } else { WHITE };
    pen.zoomed(0.0, 0.0, dials.get(Dial::Span) as f32 / 32.0, || {
        let shape = dials.get(Dial::Tip) as usize;
        if let Some(tip) = TIPS.get(shape) {
            pen.line(tip, (0.8, 1.6), 1.0, 0x00000030, 4.0);
            pen.line(tip, (0.0, 0.0), 1.0, edge, 3.4);
            return pen.path(tip, (0.0, 0.0), (1.0, 1.0), Fill::Color(color));
        }
        // Every part is drawn twice: first a little wider, as its edge.
        for (color, more) in [(edge, 1.3), (color, 0.0)] {
            let dot = |x: f32, y: f32, radius: f32| pen.dot((x, y), radius + more, color);
            let ring = |radius: f32, width: f32| {
                let out = radius + width / 2.0 + more;
                pen.outline(rect(-out, -out, out * 2.0, out * 2.0), out, color, width + more * 2.0);
            };
            let dots = |radius: f32, count: usize, size: f32| {
                for step in 0..count {
                    let (y, x) = (step as f32 / count as f32 * std::f32::consts::TAU).sin_cos();
                    dot(x * radius, y * radius, size);
                }
            };
            // Four lines toward the middle, and the space that they leave there.
            let cross = |from: f32, to: f32| {
                for (x, y, w, h) in [(from, -1.2, to - from, 2.4), (-to, -1.2, to - from, 2.4), (-1.2, from, 2.4, to - from), (-1.2, -to, 2.4, to - from)] {
                    pen.fill(rect(x, y, w, h).inset(-more, -more, -more, -more), 1.2 + more, Fill::Color(color));
                }
            };
            match shape - TIPS.len() {
                0 => dot(0.0, 0.0, 8.0),
                1 => {
                    ring(11.0, 2.8);
                    dot(0.0, 0.0, 1.8);
                }
                2 => {
                    ring(13.0, 2.4);
                    ring(6.5, 2.4);
                    dot(0.0, 0.0, 1.4);
                }
                3 => {
                    dots(12.0, 12, 1.9);
                    dot(0.0, 0.0, 1.8);
                }
                4 => cross(3.5, 15.0),
                5 => {
                    ring(10.0, 2.4);
                    cross(5.0, 16.0);
                    dot(0.0, 0.0, 1.4);
                }
                6 => {
                    dots(10.5, 12, 1.6);
                    cross(4.0, 7.0);
                    dot(0.0, 0.0, 1.4);
                }
                7 => {
                    ring(14.0, 2.2);
                    ring(8.0, 2.2);
                    cross(4.0, 16.5);
                }
                _ => {
                    let side = 10.0 + more + 1.2;
                    pen.outline(rect(-side, -side, side * 2.0, side * 2.0), 5.0 + more, color, 2.4 + more * 2.0);
                    dot(0.0, 0.0, 1.8);
                }
            }
        }
    });
}

/// What the cursors in use were made from.
pub fn look(dials: &Dials) -> Option<[u32; 4]> {
    dials.on(Dial::Cursor).then(|| [Dial::Tip, Dial::Span, Dial::Tint, Dial::Everywhere].map(|dial| dials.get(dial)))
}

/// Shows the chosen cursor in all of Windows, until `take_off` or the next sign-in.
pub fn put_on(dials: &Dials) -> Result<()> {
    take_off();
    let cursor = make(dials)?;
    unsafe {
        // Those for links and text, and for exact places. Signs that say something, such as waiting, stay.
        for name in [OCR_HAND, OCR_IBEAM, OCR_CROSS].into_iter().filter(|_| dials.on(Dial::Everywhere)) {
            replace(HCURSOR(CopyIcon(HICON(cursor.0))?.0), name)?;
        }
        replace(cursor, OCR_NORMAL)
    }
}

/// Windows owns the cursor from here on.
unsafe fn replace(cursor: HCURSOR, name: SYSTEM_CURSOR_ID) -> Result<()> {
    // Tests must not change the computer that they run on.
    if cfg!(test) { unsafe { DestroyCursor(cursor) } } else { unsafe { SetSystemCursor(cursor, name) } }
}

/// Brings back the cursors that the user chose in Windows.
pub fn take_off() {
    if !cfg!(test) {
        let _ = unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    }
}

fn make(dials: &Dials) -> Result<HCURSOR> {
    let tools = Tools::new()?;
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let half = (REACH * scale * dials.get(Dial::Span) as f32 / 32.0).ceil() as i32;
    let side = half * 2;
    unsafe {
        let dc = CreateCompatibleDC(None);
        let made = picture(dc, side, side).and_then(|(bitmap, pixels)| {
            let old = SelectObject(dc, bitmap);
            let drawn = on_few_cores(|| {
                let (target, canvas) = Canvas::for_picture(&tools)?;
                target.BindDC(dc, &windows::Win32::Foundation::RECT { left: 0, top: 0, right: side, bottom: side })?;
                canvas.paint(&tools, rect(0.0, 0.0, side as f32, side as f32), 0.0, true, |pen| {
                    pen.zoomed(half as f32, half as f32, scale, || draw(pen, dials));
                });
                let _ = GdiFlush();
                Ok(())
            });
            // Cursors want colors that are not yet weakened by their transparency.
            for pixel in std::slice::from_raw_parts_mut(pixels, (side * side) as usize) {
                *pixel = strengthen(*pixel);
            }
            SelectObject(dc, old);
            let mask = CreateBitmap(side, side, 1, 1, Some(vec![0u8; (side as usize).div_ceil(16) * 2 * side as usize].as_ptr().cast()));
            let middle = POINT { x: half, y: half };
            let info = ICONINFO { fIcon: false.into(), xHotspot: middle.x as u32, yHotspot: middle.y as u32, hbmMask: mask, hbmColor: bitmap };
            let cursor = drawn.and_then(|()| CreateIconIndirect(&info));
            let _ = (DeleteObject(mask), DeleteObject(bitmap));
            cursor
        });
        let _ = DeleteDC(dc);
        Ok(HCURSOR(made?.0))
    }
}

fn strengthen(pixel: u32) -> u32 {
    let alpha = pixel >> 24;
    if alpha == 0 {
        return 0;
    }
    let part = |shift: u32| ((pixel >> shift & 0xff) * 255 / alpha).min(255) << shift;
    alpha << 24 | part(16) | part(8) | part(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dials::CURSORS;

    #[test]
    fn every_cursor_can_be_made() {
        assert_eq!([0, 0xff102030, 0x80402010, 0x01010101].map(strengthen), [0, 0xff102030, 0x807f3f1f, 0x01ffffff]);
        let mut dials = Dials::load(|_| None);
        for (shape, size) in (0..CURSORS.len() as u32).map(|shape| (shape, 32)).chain([(1, 20), (1, 128)]) {
            dials.set(Dial::Tip, shape);
            dials.set(Dial::Span, size);
            let cursor = make(&dials).unwrap();
            let mut info = ICONINFO::default();
            unsafe {
                GetIconInfo(cursor, &mut info).unwrap();
                let mut bitmap = BITMAP::default();
                GetObjectW(info.hbmColor, size_of::<BITMAP>() as i32, Some((&raw mut bitmap).cast()));
                assert_eq!((info.xHotspot * 2, info.yHotspot * 2), (bitmap.bmWidth as u32, bitmap.bmHeight as u32));
                // The point itself is painted, or right beside it.
                let (screen, mut pixels) = (GetDC(None), vec![0u32; (bitmap.bmWidth * bitmap.bmHeight) as usize]);
                let mut header = BITMAPINFO::default();
                header.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: bitmap.bmWidth,
                    biHeight: -bitmap.bmHeight,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                };
                GetDIBits(screen, info.hbmColor, 0, bitmap.bmHeight as u32, Some(pixels.as_mut_ptr().cast()), &mut header, DIB_RGB_COLORS);
                let solid = pixels.iter().filter(|pixel| **pixel >> 24 > 200).count();
                assert!(solid > pixels.len() / 100, "{} at {size}: {solid} of {}", CURSORS[shape as usize], pixels.len());
                ReleaseDC(None, screen);
                let _ = (DeleteObject(info.hbmColor), DeleteObject(info.hbmMask));
                DestroyCursor(cursor).unwrap();
            }
        }
    }
}
