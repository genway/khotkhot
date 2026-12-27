//! Short animations. Drawing says where each part should be, and this eases it there.
//! Frames follow the screen's own refresh, and only while something moves.

use crate::draw::Rect;
use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Hover,
    /// A key going down, or a switch turning on.
    Travel,
    Lamp,
    /// The sounds or settings that a tab brought in.
    Fresh,
    Scroll,
    Page,
    /// The radius of the screen's corners.
    Corners,
    /// The logo in the title, which plays once.
    Logo,
    /// An item that gives way under the mouse.
    Press,
    /// The part of the preview whose color is asked about lights up once.
    Flash,
    /// The pictures of sounds, which slide to a new one.
    Turn,
    /// The light that glides between the items of the tray menu.
    Slide,
}

/// The longest time that a first frame may take from a movement.
const FIRST: Duration = Duration::from_millis(10);

struct Glide {
    from: f32,
    to: f32,
    start: Instant,
    time: Duration,
    area: Rect,
    moving: bool,
    /// No frame has been drawn yet.
    new: bool,
}

impl Glide {
    fn at(&self, now: Instant) -> f32 {
        let part = (now.duration_since(self.start).as_secs_f32() / self.time.as_secs_f32()).min(1.0);
        self.to + (self.from - self.to) * (1.0 - part).powi(3)
    }
}

pub struct Motion {
    glides: HashMap<(Part, u64), Glide>,
    /// The time of the current frame, so that everything in it moves together.
    frame: Instant,
    /// Windows has an option to turn animations off.
    pub off: bool,
}

impl Motion {
    pub fn new() -> Motion {
        Motion { glides: HashMap::new(), frame: Instant::now(), off: false }
    }

    /// The position on the way to `to`, and whether it still moves. A part that was never seen starts in place.
    pub fn ease(&mut self, part: Part, id: u64, to: f32, ms: u64, area: Rect, now: Instant) -> (f32, bool) {
        let time = Duration::from_millis(ms);
        let rest = Glide { from: to, to, start: now, time, area, moving: false, new: false };
        let glide = self.glides.entry((part, id)).or_insert(rest);
        if glide.to != to {
            let from = if self.off { to } else { glide.at(self.frame) };
            *glide = Glide { from, to, start: now, time, area, moving: !self.off, new: true };
        }
        (glide.at(self.frame), glide.moving)
    }

    /// Puts a part somewhere at once. The next `ease` moves it from there.
    pub fn reset(&mut self, part: Part, id: u64, at: f32) {
        let (now, area) = (Instant::now(), crate::draw::rect(0.0, 0.0, 0.0, 0.0));
        self.glides.insert((part, id), Glide { from: at, to: at, start: now, time: FIRST, area, moving: false, new: false });
    }

    pub fn value(&self, part: Part, id: u64) -> f32 {
        self.glides.get(&(part, id)).map_or(1.0, |glide| glide.at(self.frame))
    }

    /// Starts a frame and returns the areas to draw again. Empty once everything has settled.
    pub fn step(&mut self, now: Instant) -> Vec<Rect> {
        self.frame = now;
        let mut areas = Vec::new();
        for glide in self.glides.values_mut().filter(|glide| glide.moving) {
            if std::mem::take(&mut glide.new) {
                // The first frame can be slow, which must not cut the movement short.
                glide.start = glide.start.max(now - FIRST);
            }
            areas.push(glide.area);
            // The last frame draws the final position.
            glide.moving = now.duration_since(glide.start) < glide.time;
        }
        areas
    }
}

/// Posts `message` at the screen's next refresh after each request. The wait has
/// its own thread, so that it never delays a key's sound.
pub fn clock(window: HWND, message: u32) -> Sender<()> {
    let (sender, requests) = channel();
    let window = window.0 as usize;
    std::thread::spawn(move || {
        while requests.recv().is_ok() {
            // This fails at once while the screen is locked.
            if unsafe { DwmFlush() }.is_err() {
                std::thread::sleep(FIRST);
            }
            while requests.try_recv().is_ok() {}
            let _ = unsafe { PostMessageW(HWND(window as _), message, WPARAM(0), LPARAM(0)) };
        }
    });
    sender
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rect;

    #[test]
    fn parts_ease_and_then_rest() {
        let (mut motion, area, start) = (Motion::new(), rect(0.0, 0.0, 9.0, 9.0), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        let ease = |motion: &mut Motion, to, ms| motion.ease(Part::Hover, 1, to, 100, area, at(ms));
        assert_eq!(ease(&mut motion, 0.0, 0), (0.0, false));
        assert_eq!(ease(&mut motion, 1.0, 0), (0.0, true));
        // A slow first frame takes only its share.
        assert_eq!(motion.step(at(80)).len(), 1);
        let (early, _) = ease(&mut motion, 1.0, 80);
        assert!(early > 0.0 && early < 0.3, "{early}");
        motion.step(at(120));
        let (half, moving) = ease(&mut motion, 1.0, 120);
        assert!(half > 0.5 && half < 1.0 && moving);
        // Turning back starts from the current position.
        assert_eq!(ease(&mut motion, 0.0, 120), (half, true));
        assert_eq!(motion.step(at(125)).len(), 1);
        assert_eq!(motion.step(at(220)).len(), 1);
        assert!(motion.step(at(230)).is_empty());
        assert_eq!(ease(&mut motion, 0.0, 230), (0.0, false));
        motion.reset(Part::Hover, 1, 0.5);
        assert_eq!((ease(&mut motion, 0.0, 240), motion.value(Part::Hover, 1)), ((0.5, true), 0.5));
        motion.off = true;
        assert_eq!(ease(&mut motion, 1.0, 250), (1.0, false));
    }
}
