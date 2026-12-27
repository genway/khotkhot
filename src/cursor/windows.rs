//! Makes the cursors, and gives them to Windows.

use super::{REACH, draw};
use crate::dials::{Dial, Dials};
use crate::draw::{Canvas, Tools, on_few_cores, rect};
use crate::layer::picture;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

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
