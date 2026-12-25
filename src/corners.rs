//! Rounds the corners of every screen with small black windows that the mouse goes through. The idea is from Arco by Gleptech.

use crate::layer::{self, create, screens};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// The largest radius, in pixels of an unscaled screen.
pub const LARGEST: u32 = 40;

struct Corner {
    window: HWND,
    /// The outermost point of the screen here.
    tip: POINT,
    right: bool,
    bottom: bool,
    scale: f32,
}

/// Must stay on the thread that made it, as its windows do.
#[derive(Default)]
pub struct Corners {
    list: Vec<Corner>,
    radius: f32,
}

impl Corners {
    /// 0 removes the windows.
    pub fn show(&mut self, radius: f32) {
        if radius <= 0.0 {
            return self.clear();
        }
        if self.list.is_empty() {
            self.radius = 0.0;
            for (area, scale) in screens() {
                for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
                    let tip = POINT { x: if right { area.right } else { area.left }, y: if bottom { area.bottom } else { area.top } };
                    self.list.extend(create().map(|window| Corner { window, tip, right, bottom, scale }));
                }
            }
        }
        if std::mem::replace(&mut self.radius, radius) == radius {
            return;
        }
        for corner in &self.list {
            // A failure leaves a corner square, and the next change tries again.
            let _ = corner.paint(radius * corner.scale);
        }
    }

    /// The taskbar and other windows that stay on top come in front when they are used.
    pub fn raise(&self) {
        for corner in &self.list {
            let _ = unsafe { SetWindowPos(corner.window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }

    pub fn clear(&mut self) {
        for corner in self.list.drain(..) {
            let _ = unsafe { DestroyWindow(corner.window) };
        }
    }
}

impl Drop for Corners {
    fn drop(&mut self) {
        self.clear();
    }
}

/// How much of a pixel is outside the circle, counted from the tip of the corner.
fn cover(x: i32, y: i32, radius: f32) -> f32 {
    let inward = |at: i32| (radius - at as f32 - 0.5).max(0.0);
    (inward(x).hypot(inward(y)) - radius + 0.5).clamp(0.0, 1.0)
}

impl Corner {
    fn paint(&self, radius: f32) -> Result<()> {
        let size = radius.ceil() as i32;
        let pixel = |i: i32| {
            let (x, y) = (i % size, i / size);
            let (x, y) = (if self.right { size - 1 - x } else { x }, if self.bottom { size - 1 - y } else { y });
            ((cover(x, y, radius) * 255.0).round() as u32) << 24
        };
        let pixels: Vec<u32> = (0..size * size).map(pixel).collect();
        let place = POINT { x: self.tip.x - if self.right { size } else { 0 }, y: self.tip.y - if self.bottom { size } else { 0 } };
        layer::show(self.window, place, size, &pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_gets_four_corners_that_let_the_mouse_through() {
        assert_eq!((cover(0, 0, 10.0), cover(9, 9, 10.0), cover(9, 0, 10.0)), (1.0, 0.0, cover(0, 9, 10.0)));
        assert!((0.1..0.9).contains(&cover(3, 2, 10.0)) && cover(9, 0, 10.0) < 0.1);

        let (mut corners, screens) = (Corners::default(), screens());
        corners.show(20.0);
        assert!(!screens.is_empty() && corners.list.len() == screens.len() * 4);
        for (corner, (area, scale)) in corners.list.iter().zip(screens.iter().flat_map(|screen| [screen; 4])) {
            let mut place = RECT::default();
            unsafe { GetWindowRect(corner.window, &mut place) }.unwrap();
            let size = (20.0 * scale).ceil() as i32;
            assert_eq!((place.right - place.left, place.bottom - place.top), (size, size));
            assert!(if corner.right { place.right == area.right } else { place.left == area.left });
            assert!(if corner.bottom { place.bottom == area.bottom } else { place.top == area.top });
            #[cfg(windows)]
            let style = WINDOW_EX_STYLE(unsafe { GetWindowLongW(corner.window, GWL_EXSTYLE) } as u32);
            #[cfg(windows)]
            assert!(style.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE));
        }
        let window = corners.list[0].window;
        corners.show(0.0);
        assert!(corners.list.is_empty() && !unsafe { IsWindow(window) }.as_bool());
    }
}
