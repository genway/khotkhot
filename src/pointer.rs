//! A ring around the mouse, so that others can follow it. The idea is from Keystro.

use crate::dials::{Dial, Dials};
use crate::draw::{Fill, Pen, Tools, rect};
use crate::layer::Layer;
use std::mem::size_of;
use std::time::Instant;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long a click spreads, in seconds.
const SPREAD: f32 = 0.5;

/// What moves in the picture.
#[derive(Default)]
pub struct Look {
    /// How far a button is down, and how much of the ring is there.
    press: f32,
    shown: f32,
    /// The age of each click, in seconds, and whether it was the right button.
    clicks: Vec<(f32, bool)>,
}

impl Look {
    pub fn at_rest() -> Look {
        Look { shown: 1.0, ..Default::default() }
    }

    pub fn click(&mut self, right: bool) {
        self.clicks.push((0.0, right));
    }

    /// Moves one frame on. Returns whether more frames are needed.
    pub fn step(&mut self, passed: f32, down: bool, dials: &Dials, still: bool) -> bool {
        let share = if still { 1.0 } else { 1.0 - (-passed * 24.0).exp() };
        let shown = dials.on(Dial::Always) || down || !self.clicks.is_empty();
        let mut moving = false;
        for (value, to) in [(&mut self.press, down as u32 as f32), (&mut self.shown, shown as u32 as f32)] {
            *value = if (to - *value).abs() < 0.01 { to } else { *value + (to - *value) * share };
            moving |= *value != to;
        }
        self.clicks.iter_mut().for_each(|(age, _)| *age += passed);
        self.clicks.retain(|(age, _)| *age < SPREAD && !still);
        moving || !self.clicks.is_empty()
    }

    /// Draws around the pen's origin.
    pub fn draw(&self, pen: &Pen, dials: &Dials) {
        let color = dials.get(Dial::Ring) << 8 | 0xff;
        let soft = |share: f32| color & 0xffffff00 | (share.clamp(0.0, 1.0) * 255.0) as u32;
        let radius = dials.get(Dial::Reach) as f32 * (1.0 - self.press * 0.18);
        let square = |r: f32| rect(-r, -r, r * 2.0, r * 2.0);
        let ring = |r: f32, width: f32, share: f32| pen.outline(square(r), r, soft(share), width);
        let thick = dials.get(Dial::Thick) as f32;
        let dots = || {
            for step in 0..16 {
                let (y, x) = (step as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
                pen.dot((x * radius, y * radius), (thick * 0.8).min(radius * 0.18), soft(1.0));
            }
        };
        // A press fills the ring.
        let full = (dials.part(Dial::Full) + self.press * 0.35).min(1.0);
        pen.faded(self.shown * dials.part(Dial::Veil), || match dials.get(Dial::Shape) {
            1 => {
                let area = square(radius * 0.9);
                pen.fill(area, radius * 0.32, Fill::Color(soft(full)));
                pen.outline(area, radius * 0.32, soft(1.0), thick);
            }
            2 => {
                const DIAMOND: &str = "M0,-10 L10,0 0,10 -10,0 Z";
                pen.zoomed(0.0, 0.0, radius / 10.0, || pen.path(DIAMOND, (0.0, 0.0), (1.0, 1.0), Fill::Color(soft(full))));
                pen.line(DIAMOND, (0.0, 0.0), radius / 10.0, soft(1.0), thick);
            }
            4 => {
                pen.dot((0.0, 0.0), radius, soft(full));
                dots();
            }
            5 => (1..=14).for_each(|step| pen.dot((0.0, 0.0), radius * step as f32 / 14.0, soft(0.03 + full * 0.14))),
            shape => {
                pen.dot((0.0, 0.0), radius, soft(full));
                if shape == 8 {
                    dots();
                } else {
                    ring(radius, thick, 1.0);
                }
                if matches!(shape, 3 | 7 | 9) {
                    ring(radius * if shape == 9 { 0.78 } else { 0.6 }, (thick * 0.7).max(1.0), if shape == 9 { 1.0 } else { 0.75 });
                }
                if shape >= 6 {
                    let half = thick / 2.0;
                    for near in [-radius, radius * 0.3] {
                        pen.fill(rect(near, -half, radius * 0.7, thick), half, Fill::Color(soft(0.9)));
                        pen.fill(rect(-half, near, thick, radius * 0.7), half, Fill::Color(soft(0.9)));
                    }
                }
            }
        });
        for (age, right) in &self.clicks {
            let share = 1.0 - (1.0 - age / SPREAD).powi(3);
            let radius = radius * (0.5 + share * 1.1);
            ring(radius, 3.0 * (1.0 - share) + 0.5, 1.0 - share);
            if *right {
                // Two rings tell the right button from the left one.
                ring(radius * 0.72, 3.0 * (1.0 - share) + 0.5, 1.0 - share);
            }
        }
    }
}

pub struct Pointer {
    tools: Tools,
    layer: Layer,
    pub look: Look,
    buttons: u32,
    half: i32,
    last: Instant,
}

impl Pointer {
    pub fn new() -> windows::core::Result<Pointer> {
        let tools = Tools::new()?;
        let layer = Layer::new(&tools)?;
        Ok(Pointer { tools, layer, look: Look::default(), buttons: 0, half: 0, last: Instant::now() })
    }

    pub fn press(&mut self, button: u16, down: bool, dials: &Dials) {
        // A step of the wheel has no end.
        if button < 5 {
            self.buttons = if down { self.buttons | 1 << button } else { self.buttons & !(1 << button) };
            if down && dials.on(Dial::Ripple) {
                self.look.click(button == 1);
            }
        }
    }

    pub fn raise(&self) {
        self.layer.raise();
    }

    /// Keeps the picture around the mouse. Programs that hide the mouse hide this too.
    pub fn follow(&self) {
        let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        if unsafe { GetCursorInfo(&mut info) }.is_ok() && info.flags.0 & CURSOR_SHOWING.0 != 0 {
            self.layer.place(info.ptScreenPos.x - self.half, info.ptScreenPos.y - self.half);
        } else {
            self.layer.place(-30_000, -30_000);
        }
    }

    /// Draws the next frame. Returns whether more frames are needed.
    pub fn frame(&mut self, dials: &Dials, scale: f32, still: bool) -> bool {
        let now = Instant::now();
        let passed = now.duration_since(std::mem::replace(&mut self.last, now)).as_secs_f32().min(0.034);
        let moving = self.look.step(passed, self.buttons != 0, dials, still);
        self.half = (dials.get(Dial::Reach) as f32 * scale * 1.75).ceil() as i32 + 4;
        let mut at = POINT::default();
        let _ = unsafe { GetCursorPos(&mut at) };
        let (half, look) = (self.half, &self.look);
        let place = (at.x - half, at.y - half);
        // A failure leaves the last picture, and the next frame tries again.
        let _ = self.layer.paint(&self.tools, place, (half * 2, half * 2), 1.0, |pen| {
            pen.zoomed(half as f32, half as f32, scale, || look.draw(pen, dials));
        });
        self.follow();
        moving
    }
}
