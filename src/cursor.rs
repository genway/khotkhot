//! Puts the user's own mouse cursor in the place of the one that Windows has. The drawings are the app's own.

use crate::dials::{Dial, Dials};
use crate::draw::{Fill, Pen, rect};
use crate::ui::WHITE;

#[cfg(windows)]
#[path = "cursor/windows.rs"]
mod system;
#[cfg(windows)]
pub use system::{put_on, take_off};

/// Other systems let no program change the cursor everywhere.
#[cfg(unix)]
pub fn put_on(_: &Dials) -> windows::core::Result<()> {
    Ok(())
}

#[cfg(unix)]
pub fn take_off() {}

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
#[cfg(windows)]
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
