//! Shows pressed keys on the screen as key caps. The idea is from Keystro and Keyviz. The code and the drawings are the app's own.

use crate::dials::{Colors, Dial, Dials, from_hue};
use crate::draw::{Align, Fill, Pen, Rect, Tools, rect};
use crate::keys;
use crate::ui::{BLACK, WHITE, mix};
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// Mouse buttons are numbered from here, in the order of `hook::CLICK`.
pub const MOUSE: u16 = 0x1000;
/// The height of a cap, before the user's size.
pub const HEIGHT: f32 = 52.0;
/// The space around the caps for shadows, the panel and movement.
const MARGIN: f32 = 64.0;
/// How long a key takes to arrive and to leave, in seconds.
const ARRIVE: f32 = 0.34;
const LEAVE: f32 = 0.3;
/// The same when newer keys take their place.
const YIELD: f32 = 0.17;
/// A short tap stays down for this long, so that it can be seen, and what it sets off lasts longer.
const HOLD: f32 = 0.2;
const EFFECT: f32 = 0.5;
/// The room for a plus sign, beside the usual gap.
const PLUS: f32 = 15.0;
/// Windows repeats a held key at least once a second. A longer gap means that its release was lost.
const REPEAT: Duration = Duration::from_millis(1100);

/// What is written on a cap.
#[derive(Clone, PartialEq, Debug)]
pub struct Stroke {
    pub key: u16,
    pub label: String,
    icon: &'static str,
    /// Types a letter or a sign, and is not a shortcut.
    pub text: bool,
}

const SHIFT: &str = "M10,3 L17,10 H13 V16 H7 V10 H3 Z";
const WINDOWS: &str = "M3,3 H9.3 V9.3 H3 Z M10.7,3 H17 V9.3 H10.7 Z M3,10.7 H9.3 V17 H3 Z M10.7,10.7 H17 V17 H10.7 Z";
const POINTER: &str = "M5,8 Q5,2.5 10,2.5 15,2.5 15,8 V12 Q15,17.5 10,17.5 5,17.5 5,12 Z M5,9 H15 M10,2.5 V9";
const WHEEL: &str = "M5,8 Q5,2.5 10,2.5 15,2.5 15,8 V12 Q15,17.5 10,17.5 5,17.5 5,12 Z M10,6 V9.5";

/// The name and the picture of a key. Letters follow the keyboard layout of the window in front.
pub fn stroke(key: u16, shift: bool) -> Stroke {
    let (label, icon) = match key {
        MOUSE.. => match key - MOUSE {
            0 => ("Click", POINTER),
            1 => ("Right click", POINTER),
            2 => ("Middle click", POINTER),
            3 => ("Back", POINTER),
            4 => ("Forward", POINTER),
            5 => ("Scroll up", WHEEL),
            _ => ("Scroll down", WHEEL),
        },
        keys::VOLUME_DOWN => ("Vol −", ""),
        keys::VOLUME_UP => ("Vol +", ""),
        0x120 => ("Mute", ""),
        0x52 | 0x152 => ("Ins", ""),
        0x15D => ("Menu", "M4,5 H16 M4,10 H16 M4,15 H16"),
        _ => match keys::name(key).unwrap_or_default() {
            "esc" => ("Esc", ""),
            "tab" => ("Tab", "M3,7 H15 M11,3 L15,7 11,11 M17,2.5 V11.5"),
            "capsLock" => ("Caps", "M10,2 L17,9 H13 V13 H7 V9 H3 Z M7,16.5 H13"),
            "shiftLeft" | "shiftRight" => ("Shift", SHIFT),
            "ctrlLeft" | "ctrlRight" => ("Ctrl", "M4,12 L10,6 16,12"),
            "optionLeft" | "optionRight" => ("Alt", "M3,5 H7.5 L12.5,15 H17 M12.5,5 H17"),
            "command" => ("Win", WINDOWS),
            "fn" => ("Fn", ""),
            "enter" => ("Enter", "M17,4 V12 H4.5 M8,7 L3,12 8,17"),
            "backspace" => ("Back", "M7,4 H18 V16 H7 L1.5,10 Z M10,8 L14,12 M14,8 L10,12"),
            "delete" => ("Del", "M13,4 H2 V16 H13 L18.5,10 Z M6,8 L10,12 M10,8 L6,12"),
            "space" => ("Space", "M3,8.5 V13 H17 V8.5"),
            "arrLeft" => ("", "M17,10 H3 M9,4 L3,10 9,16"),
            "arrRight" => ("", "M3,10 H17 M11,4 L17,10 11,16"),
            "arrUp" => ("", "M10,17 V3 M4,9 L10,3 16,9"),
            "arrDown" => ("", "M10,3 V17 M4,11 L10,17 16,11"),
            "home" => ("Home", ""),
            "end" => ("End", ""),
            "pgUp" => ("PgUp", ""),
            "pgDn" => ("PgDn", ""),
            name @ ("f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f7" | "f8" | "f9" | "f10" | "f11" | "f12") => {
                return Stroke { key, label: name.to_uppercase(), icon: "", text: false };
            }
            _ => {
                let typed = typed(key, shift);
                let text = typed.is_some();
                return Stroke { key, label: typed.unwrap_or_else(|| given_name(key)), icon: "", text };
            }
        },
    };
    Stroke { key, label: label.into(), icon, text: label == "Space" }
}

/// What a key writes, without disturbing accents that wait for their letter.
fn typed(key: u16, shift: bool) -> Option<String> {
    unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None));
        let code = if key >= 0x100 { 0xE000 | key as u32 & 0xff } else { key as u32 };
        let virtual_key = MapVirtualKeyExW(code, MAPVK_VSC_TO_VK_EX, layout);
        let mut state = [0; 256];
        state[VK_SHIFT.0 as usize] = if shift { 0x80 } else { 0 };
        state[VK_CAPITAL.0 as usize] = GetKeyState(VK_CAPITAL.0 as i32) as u8 & 1;
        let mut units = [0; 8];
        let count = ToUnicodeEx(virtual_key, code, &state, &mut units, 1 << 2, layout).unsigned_abs() as usize;
        let text = String::from_utf16(&units[..count.min(8)]).ok()?;
        (!text.is_empty() && !text.chars().any(|c| c.is_control() || c.is_whitespace())).then_some(text)
    }
}

/// The name that Windows has for a key.
fn given_name(key: u16) -> String {
    let mut units = [0; 32];
    let count = unsafe { GetKeyNameTextW(((key as i32 & 0xff) << 16) | ((key as i32 >> 8 & 1) << 24), &mut units) };
    if count > 0 { String::from_utf16_lossy(&units[..count as usize]) } else { "Key".into() }
}

/// The place of a modifier in a shortcut: Ctrl, Shift, Alt and Win.
fn rank(key: u16) -> Option<usize> {
    match keys::name(key)? {
        "ctrlLeft" | "ctrlRight" => Some(0),
        "shiftLeft" | "shiftRight" => Some(1),
        "optionLeft" | "optionRight" => Some(2),
        "command" => Some(3),
        _ => None,
    }
}

fn is_shift(key: u16) -> bool {
    rank(key) == Some(1)
}

/// Whether Windows says that a modifier is down.
fn really_down(key: u16) -> bool {
    let codes: &[VIRTUAL_KEY] = [&[VK_CONTROL][..], &[VK_SHIFT], &[VK_MENU], &[VK_LWIN, VK_RWIN]][rank(key).unwrap_or(0)];
    codes.iter().any(|code| unsafe { GetAsyncKeyState(code.0 as i32) } < 0)
}

/// A key with a name, for pictures of the styles.
pub fn sample(key: u16, label: &str) -> Stroke {
    Stroke { label: label.into(), text: false, ..stroke(key, false) }
}

struct Cap {
    stroke: Stroke,
    down: bool,
    count: u32,
    /// It makes room for newer letters.
    leaving: bool,
    /// These move toward where they should be: how far it is pressed, how much of it has arrived, its place, and its badge.
    travel: f32,
    shown: f32,
    x: f32,
    bump: f32,
    /// The seconds since it was pressed.
    age: f32,
    width: f32,
}

struct Group {
    caps: Vec<Cap>,
    /// Modifiers that wait for their key.
    open: bool,
    /// Letters join it.
    word: bool,
    touched: Instant,
    leaving: bool,
    shown: f32,
    /// Its place, from the point on the screen where the user wants the keys. None before the first frame.
    at: Option<(f32, f32)>,
    width: f32,
    /// The width that is kept free, so that the first keys stay where they are when more come.
    room: f32,
    /// The width of the panel, on the way to that of the keys.
    panel: f32,
}

pub struct Strokes {
    pub tools: Tools,
    groups: Vec<Group>,
    /// Keys that are down, and when Windows last said so.
    down: Vec<(u16, Instant)>,
    last: Instant,
    /// The room for a row, in units of a cap that has its usual size.
    pub room: f32,
    /// Keys stay until newer ones come, as in the preview.
    pub keep: bool,
}

impl Strokes {
    pub fn new() -> windows::core::Result<Strokes> {
        Ok(Strokes { tools: Tools::new()?, groups: Vec::new(), down: Vec::new(), last: Instant::now(), room: 1800.0, keep: false })
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// Keeps what is shown for a while longer. Returns false when there is nothing.
    pub fn touch(&mut self, now: Instant) -> bool {
        let staying = self.groups.iter_mut().filter(|group| !group.leaving);
        staying.map(|group| group.touched = now).count() > 0
    }

    /// Whether Shift is down without other modifiers, and changes what a key writes.
    pub fn is_shifted(&self) -> bool {
        matches!(self.held()[..], [key] if is_shift(key))
    }

    /// The modifiers that are down, in the order of a shortcut.
    fn held(&self) -> Vec<u16> {
        let mut held: Vec<u16> = self.down.iter().map(|(key, _)| *key).filter(|key| rank(*key).is_some()).collect();
        held.sort_by_key(|key| rank(*key));
        held.dedup_by_key(|key| rank(*key));
        held
    }

    pub fn press(&mut self, stroke: Stroke, dials: &Dials, now: Instant) {
        self.press_with(stroke, dials, now, really_down);
    }

    /// `real` tells whether a modifier is still down, for those that Windows has not mentioned for a while.
    fn press_with(&mut self, mut stroke: Stroke, dials: &Dials, now: Instant, real: impl Fn(u16) -> bool) {
        let key = stroke.key;
        if let Some((_, seen)) = self.down.iter_mut().find(|(down, _)| *down == key) {
            if now.duration_since(std::mem::replace(seen, now)) < REPEAT {
                // The key repeats, so its cap stays.
                if let Some(group) = self.groups.iter_mut().rfind(|group| group.caps.iter().any(|cap| cap.stroke.key == key && cap.down)) {
                    group.touched = now;
                }
                return;
            }
            self.down.retain(|(down, _)| *down != key);
        }
        self.down.retain(|(key, seen)| rank(*key).is_none() || now.duration_since(*seen) < REPEAT || real(*key));
        self.down.push((key, now));

        let held = self.held();
        let shortcut = held.iter().any(|key| !is_shift(*key));
        if shortcut && stroke.text {
            // As on the keys themselves.
            stroke.label = stroke.label.to_uppercase();
        }
        if rank(key).is_some() {
            // Shift alone is only a capital letter on its way.
            if !shortcut || dials.on(Dial::Only) {
                return;
            }
            match self.groups.last_mut().filter(|group| group.open && !group.leaving) {
                Some(group) => group.touched = now,
                None => self.add(true, now),
            }
            return self.fill(&held, now);
        }
        let is_f = keys::name(key).is_some_and(|name| name.len() > 1 && name.starts_with('f') && name != "fn");
        if dials.on(Dial::Only) && !shortcut && !is_f {
            return;
        }
        if stroke.text && !shortcut && dials.on(Dial::Words) {
            let space = stroke.icon != "";
            // Where keys do not move aside, a full row makes way for the next one.
            let full = |group: &Group| dials.get(Dial::Arrange) == IN_PLACE && group.caps.len() >= dials.get(Dial::Keys) as usize;
            if self.groups.last().is_none_or(|group| !group.word || group.leaving || full(group)) {
                self.add(false, now);
            }
            let group = self.groups.last_mut().expect("a group was added");
            (group.word, group.touched) = (!space, now);
            return group.caps.push(Cap::new(stroke, 0.0));
        }
        // A capital letter in a word says enough by itself.
        let held = if shortcut || !stroke.text || !dials.on(Dial::Words) { held } else { Vec::new() };
        let last = self.groups.last_mut().filter(|group| !group.leaving);
        let names = |group: &Group| group.caps.iter().map(|cap| rank(cap.stroke.key).map_or(cap.stroke.key, |rank| rank as u16)).collect::<Vec<_>>();
        let wanted: Vec<u16> = held.iter().map(|key| rank(*key).unwrap_or(0) as u16).collect();
        match last {
            // The same again.
            Some(group) if names(group).split_last().is_some_and(|(last, rest)| *last == key && rest == wanted) && !group.word => {
                group.touched = now;
                for cap in &mut group.caps {
                    cap.down |= cap.stroke.key == key || held.contains(&cap.stroke.key);
                }
                let cap = group.caps.last_mut().expect("it has the key");
                (cap.count, cap.bump, cap.age) = (cap.count + 1, 1.0, 0.0);
            }
            Some(group) if group.open && names(group) == wanted => {
                (group.open, group.touched) = (false, now);
                group.caps.push(Cap::new(stroke, 0.0));
            }
            _ => {
                self.add(false, now);
                self.fill(&held, now);
                self.groups.last_mut().expect("a group was added").caps.push(Cap::new(stroke, 0.0));
            }
        }
    }

    /// Presses a key that is certainly not a repeat.
    pub fn show_again(&mut self, stroke: Stroke, dials: &Dials, now: Instant) {
        self.down.retain(|(key, _)| *key != stroke.key);
        self.press_with(stroke, dials, now, |_| true);
    }

    fn add(&mut self, open: bool, now: Instant) {
        self.groups.push(Group { caps: Vec::new(), open, word: false, touched: now, leaving: false, shown: 1.0, at: None, width: 0.0, room: 0.0, panel: 0.0 });
    }

    /// Puts the held modifiers into the newest group, in their order.
    fn fill(&mut self, held: &[u16], now: Instant) {
        let Some(group) = self.groups.last_mut() else { return };
        group.touched = now;
        for (n, key) in held.iter().enumerate() {
            if group.caps.get(n).is_none_or(|cap| rank(cap.stroke.key) != rank(*key)) {
                let x = group.caps.get(n).map_or(0.0, |cap| cap.x);
                group.caps.insert(n, Cap::new(stroke(*key, false), x));
            }
        }
    }

    pub fn release(&mut self, key: u16, now: Instant) {
        self.down.retain(|(down, _)| *down != key);
        for group in self.groups.iter_mut().filter(|group| !group.leaving) {
            for cap in group.caps.iter_mut().filter(|cap| cap.stroke.key == key && cap.down) {
                cap.down = false;
                group.touched = now;
            }
            group.open &= group.caps.iter().any(|cap| cap.down);
        }
    }

    /// Every key counts as released, and what is shown leaves.
    pub fn clear(&mut self) {
        self.down.clear();
        self.groups.iter_mut().for_each(|group| group.leaving = true);
    }

    /// Moves everything one frame on. Returns whether more frames are needed.
    pub fn step(&mut self, dials: &Dials, now: Instant, still: bool) -> bool {
        // The first frame after a rest must not jump.
        let passed = now.duration_since(std::mem::replace(&mut self.last, now)).as_secs_f32().min(0.034);
        let speed = dials.part(Dial::Speed);
        let calm = still;
        let still = still || dials.get(Dial::Motion) == 0;
        let near = |rate: f32| if calm { 1.0 } else { 1.0 - (-passed * rate).exp() };
        let slide = if still { 1.0 } else { near(16.0 * speed) };
        let effect = if calm { HOLD } else { EFFECT / speed.min(1.0) };
        let stay = Duration::from_millis(dials.get(Dial::Stay) as u64 * 100);
        let gap = gap(dials);

        let arrange = dials.get(Dial::Arrange);
        let stack = arrange == STACKED;
        // The newest keys come first. A shortcut is never cut, and words lose their first letters. In a stack, whole rows count.
        let most = dials.get(Dial::Keys) as usize;
        let (mut left, mut row, mut newest) = (most, 0.0, true);
        for group in self.groups.iter_mut().rev() {
            for cap in &mut group.caps {
                cap.width = width(&self.tools, &cap.stroke, dials);
            }
            group.leaving |= !self.keep && now.duration_since(group.touched) >= stay;
            group.leaving |= arrange == IN_PLACE && !newest;
            if group.leaving {
                continue;
            }
            let count = |caps: &[Cap]| caps.iter().filter(|cap| !cap.leaving).count();
            let total = |caps: &[Cap]| {
                let staying = caps.iter().filter(|cap| !cap.leaving);
                let end = staying.clone().next_back().map_or(0.0, |cap| cap.space(dials));
                staying.map(|cap| cap.width + cap.space(dials)).sum::<f32>() - end
            };
            let free = if stack && left > 0 { most } else { left };
            if group.caps.iter().all(|cap| cap.stroke.text) {
                while count(&group.caps) > free.max(newest as usize) || (count(&group.caps) > 1 && total(&group.caps) > self.room) {
                    let first = group.caps.iter_mut().find(|cap| !cap.leaving).expect("one is left");
                    first.leaving = true;
                }
            }
            group.width = total(&group.caps).max(0.0);
            row += group.width + gap * 3.0 + 12.0;
            let wide = arrange == SIDE_BY_SIDE && row > self.room;
            group.leaving = count(&group.caps) == 0 || (!newest && (if stack { left == 0 } else { count(&group.caps) > left } || wide));
            let expected = if arrange != IN_PLACE {
                0.0
            } else if group.open {
                // The key of the shortcut is still to come.
                group.width + group.caps.last().map_or(0.0, |cap| cap.space(dials)) + HEIGHT
            } else if dials.on(Dial::Words) && group.caps.iter().all(|cap| cap.stroke.text) {
                (HEIGHT + gap) * dials.get(Dial::Keys) as f32 - gap
            } else {
                0.0
            };
            group.room = if arrange == IN_PLACE { group.room.max(expected).min(self.room).max(group.width) } else { group.width };
            if group.leaving {
                // Older keys never fill a place that a newer one gave up.
                left = 0;
            }
            left = left.saturating_sub(if stack { 1 } else { count(&group.caps) });
            newest = false;
        }
        let moving = Cell::new(false);
        let toward = |value: &mut f32, to: f32, share: f32, close: f32| {
            *value = if (to - *value).abs() < close { to } else { *value + (to - *value) * share };
            moving.set(moving.get() | (*value != to));
        };
        // From the point that the user chose: the keys grow to both sides of it, as much as it is away from the edges.
        let (across, along) = (dials.get(Dial::X) as f32 / 1000.0, dials.get(Dial::Y) as f32 / 1000.0);
        let space = gap * 3.0 + 12.0;
        let staying = || self.groups.iter().filter(|group| !group.leaving);
        let count = staying().count() as f32;
        let whole = staying().map(|group| group.width + space).sum::<f32>() - space;
        let leave = if count > 0.0 { YIELD } else { LEAVE };
        let mut place = if stack { 0.0 } else { -whole * across };
        let mut before: Option<f32> = None;
        for group in &mut self.groups {
            let (mut x, mut beside) = (0.0, 0.0);
            for cap in &mut group.caps {
                if cap.leaving {
                    cap.shown = if still { 0.0 } else { cap.shown - passed * speed / 0.16 };
                    moving.set(true);
                    continue;
                }
                if cap.shown == 0.0 {
                    // It arrives beside the one before it, and they move on together.
                    cap.x = if still { x } else { beside };
                }
                toward(&mut cap.x, x, slide, 0.2);
                cap.age = (cap.age + passed).min(effect);
                moving.set(moving.get() | (cap.age < effect));
                let down = (cap.down || cap.age < HOLD) && dials.on(Dial::Tap);
                toward(&mut cap.travel, down as u32 as f32, near(if down { 45.0 } else { 14.0 }), 0.01);
                toward(&mut cap.bump, 0.0, near(12.0), 0.01);
                cap.shown = if still { 1.0 } else { (cap.shown + passed * speed / ARRIVE).min(1.0) };
                x += cap.width + cap.space(dials);
                beside = cap.x + cap.width + cap.space(dials);
            }
            group.caps.retain(|cap| !cap.leaving || cap.shown > 0.0);
            moving.set(moving.get() | group.caps.iter().any(|cap| cap.shown < 1.0));
            if group.leaving {
                group.shown = if still { 0.0 } else { group.shown - passed * speed / leave };
                moving.set(true);
                continue;
            }
            if group.panel == 0.0 {
                group.panel = group.width;
            }
            toward(&mut group.panel, group.width, slide, 0.2);
            let to = if arrange == IN_PLACE {
                (-group.room * across, 0.0)
            } else if stack {
                // The newest is nearest to the edge of the screen.
                let from_edge = (count - 1.0 - place) * line(dials);
                place += 1.0;
                (-group.width * across, if along >= 0.5 { -from_edge } else { from_edge })
            } else {
                place += group.width + space;
                (place - group.width - space, 0.0)
            };
            // A new group arrives beside the one before it, and they make room together.
            let mut at = group.at.unwrap_or((before.filter(|_| arrange == SIDE_BY_SIDE && !still).unwrap_or(to.0), to.1));
            toward(&mut at.0, to.0, slide, 0.2);
            toward(&mut at.1, to.1, slide, 0.2);
            group.at = Some(at);
            before = Some(at.0 + group.width + space);
        }
        self.groups.retain(|group| !group.leaving || (group.shown > 0.0 && group.at.is_some()));
        moving.get()
    }

    /// How many rows lie on each other.
    pub fn rows(&self, dials: &Dials) -> usize {
        let staying = self.groups.iter().filter(|group| !group.leaving).count();
        if dials.get(Dial::Arrange) == STACKED { staying.max(1) } else { 1 }
    }

    /// The milliseconds until the next group leaves.
    pub fn rest(&self, dials: &Dials, now: Instant) -> Option<u32> {
        let stay = Duration::from_millis(dials.get(Dial::Stay) as u64 * 100);
        self.groups.iter().map(|group| (group.touched + stay).saturating_duration_since(now).as_millis() as u32 + 1).min()
    }

    /// What the keys cover, with some space around them, from the point that the user chose.
    pub fn bounds(&self, dials: &Dials) -> Option<Rect> {
        let along = dials.get(Dial::Y) as f32 / 1000.0;
        let areas = self.groups.iter().filter_map(|group| Some((group.at?, group)));
        let all = areas.map(|((x, y), group)| {
            // Caps that slide can still be outside the group's new width.
            let right = group.caps.iter().map(|cap| cap.x + cap.width).fold(group.width.max(group.panel), f32::max);
            let left = group.caps.iter().map(|cap| cap.x).fold(0.0, f32::min);
            (x + left, y, x + right, y + HEIGHT)
        });
        let (left, top, right, bottom) = all.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
        Some(rect(left - MARGIN, top - along * HEIGHT - MARGIN, right - left + MARGIN * 2.0, bottom - top + MARGIN * 2.0))
    }

    /// Draws around the point that the user chose, which is the pen's origin.
    pub fn draw(&self, pen: &Pen, dials: &Dials, colors: &Colors) {
        let along = dials.get(Dial::Y) as f32 / 1000.0;
        for group in &self.groups {
            let Some((x, y)) = group.at else { continue };
            // Keys that came together move as one. Later ones arrive by themselves.
            let first = group.caps.iter().filter(|cap| !cap.leaving).map(|cap| cap.shown).fold(0.0, f32::max);
            let (dx, dy, scale) = if group.leaving { leave(dials, group.shown) } else { arrive(dials, first) };
            let (width, y) = (group.width, y - along * HEIGHT);
            // Clear soon, so that the movement itself is seen.
            let strength = (first * 2.6).min(1.0) * (group.shown * 1.15).clamp(0.0, 1.0);
            pen.faded(strength, || {
                pen.zoomed(x + dx + width / 2.0, y + dy + HEIGHT / 2.0, scale, || {
                    if dials.on(Dial::Panel) {
                        let area = rect(-width / 2.0, -HEIGHT / 2.0, group.panel, HEIGHT).inset(-8.0, -8.0, -8.0, -8.0);
                        let radius = radius(dials) + 7.0;
                        shadow(pen, area, radius, 5.0);
                        pen.fill(area, radius, Fill::Color(colors.behind));
                        pen.outline(area, radius, fade(colors.ink, 0.16), 1.0);
                    }
                    for (n, cap) in group.caps.iter().enumerate() {
                        let here = if cap.leaving { cap.shown } else { (cap.shown / first.max(0.01)).min(1.0) };
                        let joined = dials.on(Dial::Plus) && n > 0 && rank(group.caps[n - 1].stroke.key).is_some();
                        self.draw_cap(pen, dials, colors, cap, here, (cap.x - width / 2.0, -HEIGHT / 2.0), joined);
                    }
                });
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cap(&self, pen: &Pen, dials: &Dials, colors: &Colors, cap: &Cap, here: f32, (x, y): (f32, f32), joined: bool) {
        let (dx, dy, scale) = if cap.leaving { leave(dials, here) } else { arrive(dials, here) };
        // What it does on each press fades away with time.
        let time = cap.age * dials.part(Dial::Speed).min(1.0) / EFFECT;
        let turn = time * std::f32::consts::PI;
        let calm = (-4.0 * time).exp() * dials.part(Dial::Force);
        let (hop, swing, scale) = match dials.get(Dial::Tap) {
            _ if time >= 1.0 => (0.0, 0.0, scale),
            2 => (0.0, 0.0, scale * (1.0 - 0.34 * calm * (time * 9.0).min(1.0) * (turn * 3.0).cos())),
            // Up, down, and once more, only lower.
            4 => ((turn * 2.0).sin().abs() * -26.0 * (1.0 - time) * dials.part(Dial::Force) * if time < 0.5 { 1.0 } else { 0.5 }, 0.0, scale),
            5 => (0.0, (turn * 7.0).sin() * 13.0 * calm.min(2.0), scale),
            _ => (0.0, 0.0, scale),
        };
        let (dx, dy) = (dx + swing, dy + hop);
        pen.faded((here * 2.6).clamp(0.0, 1.0), || {
            if joined {
                plus(pen, dials, colors, (x - (gap(dials) + PLUS) / 2.0, y + HEIGHT / 2.0));
            }
            pen.zoomed(x + dx + cap.width / 2.0, y + dy + HEIGHT / 2.0, scale, || {
                let area = rect(-cap.width / 2.0, -HEIGHT / 2.0, cap.width, HEIGHT);
                if dials.get(Dial::Tap) == 3 && time < 1.0 {
                    let out = 2.0 + smooth(time) * 17.0 * dials.part(Dial::Force);
                    pen.outline(area.inset(-out, -out, -out, -out), radius(dials) + out, fade(colors.accent, 1.0 - time), 3.0);
                }
                draw_key(pen, dials, colors, &cap.stroke, area, cap.travel);
                if cap.count > 1 && dials.on(Dial::Count) {
                    let label = format!("×{}", cap.count.min(999));
                    let wide = (pen.measure(&label, 12.0, 700) + 12.0).max(22.0);
                    pen.zoomed(area.x + area.w - 4.0, area.y + 2.0, 1.0 + cap.bump * 0.28, || {
                        let badge = rect(-wide / 2.0, -10.0, wide, 20.0);
                        pen.fill(badge.inset(0.0, 1.5, 0.0, -1.5), 10.0, Fill::Color(0x00000040));
                        pen.fill(badge, 10.0, Fill::Color(colors.accent));
                        pen.text(&label, badge.inset(0.0, 0.0, 0.0, 1.0), 12.0, 700, Align::Center, on(colors.accent));
                    });
                }
            });
        });
    }
}

impl Cap {
    fn new(stroke: Stroke, x: f32) -> Cap {
        Cap { stroke, down: true, count: 1, leaving: false, travel: 0.0, shown: 0.0, x, bump: 0.0, age: 0.0, width: 0.0 }
    }

    /// The space after it, when another key follows.
    fn space(&self, dials: &Dials) -> f32 {
        gap(dials) + if dials.on(Dial::Plus) && rank(self.stroke.key).is_some() { PLUS } else { 0.0 }
    }
}

/// How keys share the screen, as in `Dial::Arrange`.
pub const IN_PLACE: u32 = 0;
const SIDE_BY_SIDE: u32 = 1;
pub const STACKED: u32 = 2;

const ROUND: u32 = 5;
const TEXT: u32 = 7;
const TYPEWRITER: u32 = 11;

/// The sign between two keys that are pressed together. `at` is its middle.
fn plus(pen: &Pen, dials: &Dials, colors: &Colors, at: (f32, f32)) {
    let panel = dials.on(Dial::Panel);
    // Without a panel, any window can be behind it.
    for (color, more) in [(0x00000070, 1.5), (if panel { fade(on(colors.behind), 0.75) } else { WHITE }, 0.0)] {
        if more == 0.0 || !panel {
            for (w, h) in [(12.0, 2.6), (2.6, 12.0)] {
                let bar = rect(at.0 - w / 2.0, at.1 - h / 2.0, w, h).inset(-more, -more, -more, -more);
                pen.fill(bar, 1.3 + more, Fill::Color(color));
            }
        }
    }
}

/// A way of 1 toward a side, as in `dials::SIDES`.
fn side(side: u32) -> (f32, f32) {
    [(0.0, 0.0), (0.0, 1.0), (0.0, -1.0), (-1.0, 0.0), (1.0, 0.0)][side as usize]
}

/// How far each animation travels, when it has a side to come from.
fn way(motion: u32) -> f32 {
    [0.0, 24.0, 60.0, 60.0, 40.0, 40.0][motion as usize]
}

/// How far a key is from its place while it arrives, and its size.
fn arrive(dials: &Dials, share: f32) -> (f32, f32, f32) {
    let (motion, (x, y)) = (dials.get(Dial::Motion), side(dials.get(Dial::From)));
    let left = 1.0 - if matches!(motion, 3 | 5) { spring(share) } else { smooth(share) };
    let scale = match motion {
        4 => 1.0 - 0.7 * left,
        5 => 1.0 - 0.8 * left,
        _ => 1.0,
    };
    let way = way(motion) * left;
    (x * way, y * way, scale)
}

/// The same while it leaves.
fn leave(dials: &Dials, shown: f32) -> (f32, f32, f32) {
    let (motion, (x, y)) = (dials.get(Dial::Motion), side(dials.get(Dial::To)));
    let gone = (1.0 - shown).clamp(0.0, 1.0).powf(1.5);
    let way = way(motion) * gone;
    (x * way, y * way, if motion >= 4 { 1.0 - 0.7 * gone } else { 1.0 })
}

fn smooth(share: f32) -> f32 {
    1.0 - (1.0 - share).powi(3)
}

/// Goes a little past the end and comes back.
pub fn spring(share: f32) -> f32 {
    1.0 + 3.4 * (share - 1.0).powi(3) + 2.4 * (share - 1.0).powi(2)
}

/// From one row of a stack to the next.
pub fn line(dials: &Dials) -> f32 {
    HEIGHT + gap(dials) * 3.0 + 12.0
}

fn gap(dials: &Dials) -> f32 {
    let gap = 1.0 + dials.part(Dial::Gap) * 20.0;
    if dials.get(Dial::Style) == TEXT { gap + 6.0 } else { gap }
}

fn radius(dials: &Dials) -> f32 {
    if matches!(dials.get(Dial::Style), ROUND | TYPEWRITER) { HEIGHT / 2.0 } else { 2.0 + dials.part(Dial::Round) * 24.0 }
}

/// A color at a share of its strength.
fn fade(color: u32, share: f32) -> u32 {
    color & 0xffffff00 | ((color & 0xff) as f32 * share.clamp(0.0, 1.0)) as u32
}

/// Ink that can be read on a color.
pub fn on(color: u32) -> u32 {
    let [r, g, b, _] = color.to_be_bytes().map(|part| part as f32);
    if r * 0.3 + g * 0.59 + b * 0.11 > 115.0 { mix(color, BLACK, 214) } else { mix(color, WHITE, 236) }
}

fn shadow(pen: &Pen, area: Rect, radius: f32, reach: f32) {
    for step in 1..=5 {
        let out = step as f32 / 5.0 * reach;
        pen.fill(area.inset(-out, 2.0 - out, -out, -4.0 - out), radius + out, Fill::Color(0x00000010));
    }
}

/// The words of a cap, and whether its picture is drawn.
fn face(stroke: &Stroke, dials: &Dials) -> (String, bool) {
    let label = if stroke.text && dials.on(Dial::Case) { stroke.label.to_uppercase() } else { stroke.label.clone() };
    let icon = !stroke.icon.is_empty();
    match dials.get(Dial::Legend) {
        // A mouse looks the same for every button.
        _ if stroke.key >= MOUSE => (label, icon),
        // Bare words have no room for a picture above them.
        2 if dials.get(Dial::Style) == TEXT => (label, icon && stroke.label.is_empty()),
        0 => (label, icon && stroke.label.is_empty()),
        1 if icon => (String::new(), true),
        _ if stroke.text && icon => (String::new(), true),
        _ => (label, icon),
    }
}

/// Signs and letters are larger than names.
fn letter(text: &str, both: bool) -> (f32, i32) {
    if text.chars().count() == 1 {
        (21.0, 600)
    } else if both {
        (12.5, 600)
    } else {
        (15.0, 600)
    }
}

fn width(tools: &Tools, stroke: &Stroke, dials: &Dials) -> f32 {
    width_with(|text, size, weight| tools.measure(text, size, weight), stroke, dials)
}

pub fn cap_width(pen: &Pen, stroke: &Stroke, dials: &Dials) -> f32 {
    width_with(|text, size, weight| pen.measure(text, size, weight), stroke, dials)
}

fn width_with(measure: impl Fn(&str, f32, i32) -> f32, stroke: &Stroke, dials: &Dials) -> f32 {
    let (label, icon) = face(stroke, dials);
    let (size, weight) = letter(&label, icon);
    let words = measure(&label, size, weight);
    if dials.get(Dial::Style) == TEXT {
        return words.max(if icon { 22.0 } else { 6.0 });
    }
    // The picture is above the end of the name.
    let least = if stroke.text && icon { HEIGHT * 1.9 } else if icon && !label.is_empty() { HEIGHT * 1.45 } else { HEIGHT };
    (words + if icon { 42.0 } else { 30.0 }).max(least).round()
}

/// Draws one key in the chosen style. `travel` is 1 while it is down.
pub fn draw_key(pen: &Pen, dials: &Dials, colors: &Colors, stroke: &Stroke, area: Rect, travel: f32) {
    let modifier = rank(stroke.key).is_some();
    let color = if modifier { colors.modifier } else { colors.key };
    // The key of a shortcut stands out from its modifiers.
    let lit = travel * if modifier { 0.32 } else { 1.0 };
    let face = mix(color, colors.accent, (lit * 256.0) as u32);
    let ink = if modifier { colors.modifier_ink } else { colors.ink };
    // At once, because a color between the two could not be read.
    let mut ink = if lit > 0.5 { on(colors.accent) } else { ink };
    let radius = radius(dials).min(area.h / 2.0);
    let mut inside = area;
    match dials.get(Dial::Style) {
        0 => {
            let down = travel * 4.0;
            shadow(pen, area, radius, 5.0);
            pen.fill(area, radius, Fill::Color(colors.edge));
            let body = area.inset(1.0, down, 1.0, 1.0);
            pen.fill(body, radius, Fill::Blend(mix(face, WHITE, 26), mix(face, colors.edge, 170)));
            inside = area.inset(5.0, 2.5 + down, 5.0, 10.5 - down);
            let inner = (radius - 2.0).max(2.0);
            pen.fill(inside, inner, Fill::Blend(mix(face, BLACK, 26), mix(face, WHITE, 24)));
            pen.outline(inside, inner, 0xffffff1c, 1.0);
            pen.glint(inside, inner, 0xffffff40);
        }
        1 => {
            let down = travel * 5.0;
            shadow(pen, area, radius, 4.0);
            pen.fill(area.inset(0.0, 6.0, 0.0, 0.0), radius, Fill::Color(colors.edge));
            inside = area.inset(0.0, down, 0.0, 6.0 - down);
            pen.fill(inside, radius, Fill::Color(face));
            pen.outline(inside, radius, fade(ink, 0.2), 1.0);
        }
        2 => {
            inside = area.inset(travel * 1.5, travel * 1.5, travel * 1.5, travel * 1.5);
            pen.fill(inside, radius, Fill::Color(face));
        }
        3 => {
            pen.fill(area, radius, Fill::Color(fade(face, 0.3 + lit * 0.7)));
            pen.outline(area, radius, mix(mix(color, colors.ink, 150), colors.accent, (lit * 256.0) as u32), 2.0);
        }
        4 => {
            shadow(pen, area, radius, 6.0);
            pen.fill(area, radius, Fill::Blend(fade(mix(face, WHITE, 60), 0.72 + lit * 0.2), fade(face, 0.5 + lit * 0.4)));
            pen.outline(area, radius, 0xffffff48, 1.0);
            pen.glint(area.inset(1.0, 1.0, 1.0, 1.0), radius, 0xffffff70);
        }
        ROUND => {
            let down = travel * 2.0;
            shadow(pen, area, radius, 5.0);
            pen.fill(area, radius, Fill::Blend(mix(face, WHITE, 150), mix(face, BLACK, 110)));
            inside = area.inset(4.0, 4.0 + down, 4.0, 4.0 - down);
            pen.fill(inside, radius - 4.0, Fill::Blend(mix(face, BLACK, 60), face));
        }
        6 => {
            let glow = if modifier { mix(colors.accent, WHITE, 130) } else { colors.accent };
            for step in 1..=5 {
                let out = step as f32 * 2.0;
                pen.outline(area.inset(-out, -out, -out, -out), radius + out, fade(glow, (0.05 + travel * 0.1) * (6 - step) as f32 / 3.0), 2.5);
            }
            pen.fill(area, radius, Fill::Color(fade(mix(mix(color, BLACK, 170), glow, (lit * 90.0) as u32), 0.94)));
            pen.outline(area, radius, glow, 1.6);
            ink = mix(glow, WHITE, 130 + (travel * 90.0) as u32);
        }
        TEXT => ink = mix(colors.ink, colors.accent, (lit * 256.0) as u32),
        style => (inside, ink) = draw_real(pen, colors, stroke.key, style, area, (face, ink, radius), (travel, lit)),
    }
    // Where older keyboards have their letters.
    let corner = matches!(dials.get(Dial::Style), 8 | 10);
    let (label, icon) = self::face(stroke, dials);
    let (size, weight) = letter(&label, icon);
    let bare = dials.get(Dial::Style) == TEXT;
    let words = |dx: f32, dy: f32, ink| {
        let place = inside.inset(dx - 6.0, dy, -dx - 6.0, -dy);
        if icon && label.is_empty() {
            pen.line(stroke.icon, (place.x + place.w / 2.0 - 11.0, place.y + place.h / 2.0 - 11.0), 1.1, ink, 2.0);
        } else if icon {
            pen.line(stroke.icon, (place.x + place.w - 32.0, place.y + 5.0), 0.8, ink, 1.6);
            pen.text(&label, place.inset(16.0, place.h - 22.0, 0.0, 3.0), size, weight, Align::Left, ink);
        } else if corner && label.chars().count() == 1 {
            pen.text(&label, place.inset(14.0, 1.0, 0.0, place.h - 25.0), 18.0, weight, Align::Left, ink);
        } else {
            pen.text(&label, place.inset(0.0, 0.0, 0.0, 1.5), size, weight, Align::Center, ink);
        }
    };
    if bare {
        // Bare words must be readable on any window.
        let back = on(colors.ink);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.5), (0.0, 2.0)] {
            words(dx, dy, fade(back, 0.5));
        }
    }
    words(0.0, 0.0, ink);
}

/// Light and dark across a cap that is hollow like a barrel.
const BARREL: &[(f32, u32)] = &[(0.0, 0x00000038), (0.3, 0x00000000), (0.7, 0xffffff10), (1.0, 0x00000020)];

/// Draws a cap as on a real keyboard. Returns where its words go, and their color.
fn draw_real(pen: &Pen, colors: &Colors, key: u16, style: u32, area: Rect, (face, ink, radius): (u32, u32, f32), (travel, lit): (f32, f32)) -> (Rect, u32) {
    let down = travel * 4.0;
    match style {
        // The low, slanted caps of Cherry, hollow from side to side.
        8 => {
            let radius = (radius * 0.6).clamp(3.0, 9.0);
            shadow(pen, area, radius, 5.0);
            pen.fill(area, radius, Fill::Color(mix(face, BLACK, 150)));
            pen.fill(area.inset(0.5, down, 0.5, 1.0), radius, Fill::Blend(mix(face, WHITE, 20), mix(face, BLACK, 110)));
            let top = area.inset(6.5, 2.5 + down, 6.5, 11.5 - down);
            pen.fill(top, radius, Fill::Color(mix(face, WHITE, 22)));
            pen.fill(top, radius, Fill::Across(BARREL));
            pen.outline(top, radius, 0xffffff24, 1.0);
            (top, ink)
        }
        // Tall and round, with a deep dish for the finger.
        9 => {
            let side = radius.clamp(6.0, 14.0);
            shadow(pen, area, side, 7.0);
            pen.fill(area, side, Fill::Color(mix(face, BLACK, 170)));
            pen.fill(area.inset(0.0, down, 0.0, 0.0), side, Fill::Blend(mix(face, WHITE, 70), mix(face, BLACK, 140)));
            let top = area.inset(6.0, 3.0 + down, 6.0, 11.0 - down);
            pen.fill(top, 17.0, Fill::Blend(mix(face, BLACK, 84), mix(face, WHITE, 60)));
            pen.fill(top.inset(5.0, 5.0, 5.0, 3.0), 13.0, Fill::Blend(mix(face, BLACK, 50), mix(face, WHITE, 26)));
            pen.glint(area.inset(1.0, 1.0 + down, 1.0, 0.0), side, 0xffffff70);
            (top, ink)
        }
        // A thin cap on a taller one, as on the first office computers.
        10 => {
            let radius = (radius * 0.3).clamp(2.0, 6.0);
            shadow(pen, area, radius, 4.0);
            pen.fill(area, radius, Fill::Color(mix(face, BLACK, 160)));
            pen.fill(area.inset(0.0, down, 0.0, 0.0), radius, Fill::Blend(mix(face, BLACK, 26), mix(face, BLACK, 100)));
            let top = area.inset(5.0, 2.0 + down, 5.0, 13.0 - down);
            pen.fill(top.inset(-1.0, 1.0, -1.0, -3.0), radius + 1.0, Fill::Color(0x00000048));
            pen.fill(top, radius, Fill::Blend(mix(face, WHITE, 60), mix(face, WHITE, 22)));
            pen.fill(top, radius, Fill::Across(BARREL));
            (top, ink)
        }
        // Glass over paper, in a ring of metal on an arm.
        TYPEWRITER => {
            let arm = rect(area.x + area.w / 2.0 - 6.0, area.y + area.h - 6.0, 12.0, 13.0);
            pen.fill(arm, 3.0, Fill::Blend(0x55524cff, 0x24221fff));
            let ring = area.inset(0.0, down, 0.0, -down);
            shadow(pen, ring, radius, 5.0);
            pen.fill(ring, radius, Fill::Blend(0xfaf7f0ff, 0x77726aff));
            pen.fill(ring.inset(4.0, 4.0, 4.0, 4.0), radius - 4.0, Fill::Color(0x2a2723ff));
            let paper = ring.inset(5.5, 5.5, 5.5, 5.5);
            pen.fill(paper, radius - 5.5, Fill::Blend(mix(face, BLACK, 40), mix(face, WHITE, 20)));
            pen.glint(paper.inset(2.0, 2.0, 2.0, 2.0), radius - 7.5, 0xffffff60);
            (paper, ink)
        }
        // Thin and flat, in a well.
        12 => {
            let (radius, down) = ((radius * 0.7).clamp(3.0, 12.0), travel * 1.5);
            pen.fill(area.inset(-1.5, -1.5, -1.5, -1.5), radius + 1.5, Fill::Color(colors.edge));
            let top = area.inset(1.0, 0.5 + down, 1.0, 2.5 - down);
            pen.fill(top.inset(0.0, 1.5, 0.0, -1.5), radius, Fill::Color(mix(face, BLACK, 110)));
            pen.fill(top, radius, Fill::Blend(mix(face, WHITE, 14), face));
            pen.outline(top, radius, 0xffffff1a, 1.0);
            (top, ink)
        }
        // Rounder below than above, for thumbs on the way to the next row.
        13 => {
            let cap = |area: Rect, color: u32| {
                pen.fill(area.inset(0.0, 0.0, 0.0, 18.0), 5.0, Fill::Color(color));
                pen.fill(area, 18.0, Fill::Color(color));
            };
            shadow(pen, area, 18.0, 4.0);
            cap(area, colors.edge);
            let top = area.inset(1.5, 1.0 + down * 0.7, 1.5, 4.0 - down * 0.7);
            cap(top, face);
            pen.fill(top.inset(4.0, 3.0, 4.0, 4.0), 14.0, Fill::Blend(0x00000034, 0xffffff18));
            (top, ink)
        }
        // A solid top on clear sides, with a light below.
        14 => {
            let (glow, radius) = (mix(colors.accent, WHITE, 70), radius.clamp(4.0, 12.0));
            shine(pen, area, radius, glow, travel);
            pen.fill(area, radius, Fill::Blend(mix(glow, WHITE, 90), mix(glow, BLACK, 40)));
            let top = area.inset(6.5, 3.0 + down, 6.5, 12.0 - down);
            pen.fill(top.inset(-1.5, -1.0, -1.5, -2.5), radius, Fill::Color(0xffffff40));
            pen.fill(top, radius, Fill::Blend(mix(face, WHITE, 24), face));
            (top, ink)
        }
        // Dark caps with bright letters. Every key has a color of its own.
        _ => {
            let glow = from_hue([key as u32 * 101 % 360, 78, 100]);
            let (radius, dark) = (radius.clamp(3.0, 14.0), mix(face, 0x141416ff, 216));
            shine(pen, area, radius, glow, travel);
            pen.fill(area, radius, Fill::Blend(mix(dark, BLACK, 60), mix(glow, BLACK, 110)));
            let top = area.inset(4.0, 2.0 + down, 4.0, 9.0 - down);
            pen.fill(top, radius, Fill::Blend(mix(mix(dark, WHITE, 18), glow, (lit * 90.0) as u32), mix(dark, glow, (lit * 90.0) as u32)));
            pen.outline(top, radius, fade(glow, 0.35 + travel * 0.5), 1.2);
            (top, mix(glow, WHITE, 90 + (travel * 130.0) as u32))
        }
    }
}

/// The light around a cap.
fn shine(pen: &Pen, area: Rect, radius: f32, glow: u32, travel: f32) {
    for step in 1..=6 {
        let out = step as f32 * 1.8;
        pen.outline(area.inset(-out, -out, -out, -out), radius + out, fade(glow, (0.06 + travel * 0.08) * (7 - step) as f32 / 3.0), 2.3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: u16 = 0x1D;
    const SHIFT: u16 = 0x2A;
    const ALT: u16 = 0x38;

    /// Presses the keys of a small script: `+key` and `-key`, 40 ms apart. Returns what is on the caps.
    fn shown(dials: &Dials, script: &[(bool, u16)]) -> Vec<Vec<String>> {
        let (mut strokes, start) = (Strokes::new().unwrap(), Instant::now());
        for (n, (down, key)) in script.iter().enumerate() {
            let now = start + Duration::from_millis(40 * n as u64);
            if *down {
                strokes.press_with(stroke(*key, strokes.is_shifted()), dials, now, |_| true);
            } else {
                strokes.release(*key, now);
            }
            strokes.step(dials, now, true);
        }
        let name = |cap: &Cap| if cap.count > 1 { format!("{}×{}", cap.stroke.label, cap.count) } else { cap.stroke.label.clone() };
        strokes.groups.iter().filter(|group| !group.leaving).map(|group| group.caps.iter().filter(|cap| !cap.leaving).map(name).collect()).collect()
    }

    fn tap(key: u16) -> [(bool, u16); 2] {
        [(true, key), (false, key)]
    }

    #[test]
    fn keys_join_into_shortcuts_and_words() {
        let mut dials = Dials::load(|_| None);
        dials.set(Dial::Arrange, SIDE_BY_SIDE);
        dials.set(Dial::Keys, 10);
        let letter = |name| stroke(keys::scan(name), false).label;
        let [k, h] = ["k", "h"].map(keys::scan);
        // Shift comes first by hand, but Ctrl is first in a shortcut.
        let chord = [&[(true, SHIFT), (true, CTRL)][..], &tap(k), &tap(k), &tap(h), &[(false, CTRL), (false, SHIFT)]].concat();
        let two = |last: String| vec!["Ctrl".to_owned(), "Shift".into(), last.to_uppercase()];
        assert_eq!(shown(&dials, &chord), [two(format!("{}×2", letter("k"))), two(letter("h"))]);

        let word = [&[(true, SHIFT)][..], &tap(k), &[(false, SHIFT)], &tap(h), &tap(0x39), &tap(h), &tap(0x0E), &tap(0x0E)].concat();
        let capital = stroke(k, true).label;
        let expected = [vec![capital.clone(), letter("h"), "Space".into()], vec![letter("h")], vec!["Back×2".into()]];
        assert_eq!(shown(&dials, &word), expected);
        // Without words, each letter is on its own.
        dials.set(Dial::Words, 0);
        assert_eq!(shown(&dials, &[tap(k), tap(h)].concat()), [[letter("k")], [letter("h")]]);
        // Only shortcuts: typing stays private, and modifiers wait for their key.
        dials.set(Dial::Only, 1);
        assert!(shown(&dials, &word).is_empty() && shown(&dials, &[(true, CTRL), (true, ALT)]).is_empty());
        assert_eq!(shown(&dials, &chord).len(), 2);
        assert_eq!(shown(&dials, &tap(keys::scan("f5"))), [["F5"]]);
        // Shift is shown with keys that write nothing.
        dials.set(Dial::Only, 0);
        assert_eq!(shown(&dials, &[&[(true, SHIFT)][..], &tap(0x0F)].concat()), [["Shift", "Tab"]]);
    }

    #[test]
    fn only_a_few_keys_are_shown_at_once() {
        let mut dials = Dials::load(|_| None);
        dials.set(Dial::Arrange, SIDE_BY_SIDE);
        assert_eq!(dials.get(Dial::Keys), 3);
        let typed = |names: &str| names.split(' ').flat_map(|name| tap(keys::scan(name))).collect::<Vec<_>>();
        let count = |dials: &Dials, script: &[(bool, u16)]| shown(dials, script).iter().map(Vec::len).sum::<usize>();
        // The last letters of a word stay, and an older word gives up its place.
        let last = |names: &str| names.split(' ').map(|name| stroke(keys::scan(name), false).label).collect::<Vec<_>>();
        assert_eq!(shown(&dials, &typed("a b c d e f g h")), [last("f g h")]);
        assert_eq!(shown(&dials, &typed("a b c space d")), [last("c space"), last("d")]);
        // Single keys count too, and a shortcut stays whole.
        assert_eq!(count(&dials, &typed("enter tab esc home end")), 3);
        let four = [&[(true, CTRL), (true, SHIFT), (true, ALT)][..], &typed("k")].concat();
        assert_eq!(shown(&dials, &[typed("a b"), four].concat()).iter().map(Vec::len).collect::<Vec<_>>(), [4]);
        dials.set(Dial::Words, 0);
        for arrange in [SIDE_BY_SIDE, STACKED] {
            dials.set(Dial::Arrange, arrange);
            assert_eq!(count(&dials, &typed("a b c d e space f g h i")), 3);
        }
        // A stack counts rows, so that shortcuts lie on each other.
        dials.set(Dial::Words, 1);
        let copy = |name| [&[(true, CTRL), (true, SHIFT)][..], &typed(name), &[(false, SHIFT), (false, CTRL)]].concat();
        let rows = |dials: &Dials, script: &[(bool, u16)]| shown(dials, script).iter().map(Vec::len).collect::<Vec<_>>();
        assert_eq!(rows(&dials, &[copy("k"), copy("c"), copy("v"), typed("enter")].concat()), [3, 3, 1]);
        assert_eq!(rows(&dials, &typed("a b c d e space f g h i")), [3, 3]);
        dials.set(Dial::Words, 0);
        dials.set(Dial::Arrange, SIDE_BY_SIDE);
        dials.set(Dial::Keys, 5);
        assert_eq!(count(&dials, &typed("a b c d e f g h")), 5);
        // In one place, a full row makes way for the next, and so does everything else.
        dials = Dials::load(|_| None);
        assert_eq!(shown(&dials, &typed("a b c d e f g h")), [last("g h")]);
        assert_eq!(shown(&dials, &typed("a b enter")), [["Enter"]]);
    }

    #[test]
    fn keys_stay_in_their_place_while_others_come() {
        let mut dials = Dials::load(|_| None);
        for x in [0, 500, 1000] {
            dials.set(Dial::X, x);
            for script in [&["a", "b", "c", "d", "e"][..], &["ctrlLeft", "k"], &["enter", "enter"]] {
                let (mut strokes, start, mut time) = (Strokes::new().unwrap(), Instant::now(), 0);
                let mut places: Vec<(u16, f32)> = Vec::new();
                for name in script {
                    let key = keys::scan(name);
                    strokes.press_with(stroke(key, false), &dials, start + Duration::from_millis(time), |_| true);
                    for frame in 0..12 {
                        time += 16;
                        strokes.step(&dials, start + Duration::from_millis(time), false);
                        for group in &strokes.groups {
                            for cap in &group.caps {
                                let at = group.at.unwrap().0 + cap.x;
                                match places.iter().find(|(key, _)| *key == cap.stroke.key) {
                                    Some((_, place)) => assert!((at - place).abs() < 0.5, "{name} moves a key from {place} to {at} in frame {frame} at {x}"),
                                    None => places.push((cap.stroke.key, at)),
                                }
                            }
                        }
                    }
                    if !name.ends_with("Left") {
                        strokes.release(key, start + Duration::from_millis(time));
                    }
                }
            }
        }
    }

    #[test]
    fn a_short_tap_can_be_seen_and_plus_signs_have_room() {
        let (mut dials, start, k) = (Dials::load(|_| None), Instant::now(), keys::scan("k"));
        let at = |ms| start + Duration::from_millis(ms);
        // Down for 10 ms only, once and again.
        let mut strokes = Strokes::new().unwrap();
        for begin in [0, 800] {
            strokes.press_with(stroke(0x1C, false), &dials, at(begin), |_| true);
            strokes.release(0x1C, at(begin + 10));
            let travel = (0..45).map(|n| (strokes.step(&dials, at(begin + n * 16), false), strokes.groups[0].caps[0].travel).1).collect::<Vec<_>>();
            assert!(travel[9] > 0.9 && travel[44] == 0.0, "{travel:?}");
        }
        let whole = |dials: &Dials| {
            let mut strokes = Strokes::new().unwrap();
            for key in [CTRL, SHIFT, k] {
                strokes.press_with(stroke(key, false), dials, start, |_| true);
            }
            strokes.step(dials, start, true);
            strokes.groups[0].width
        };
        let with = whole(&dials);
        dials.set(Dial::Plus, 0);
        assert!((with - whole(&dials) - PLUS * 2.0).abs() < 0.01);
    }

    #[test]
    fn old_strokes_leave_and_lost_releases_recover() {
        let (dials, mut strokes, start) = (Dials::load(|_| None), Strokes::new().unwrap(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        let k = keys::scan("k");
        strokes.press_with(stroke(CTRL, false), &dials, at(0), |_| true);
        strokes.step(&dials, at(0), false);
        let area = strokes.bounds(&dials).unwrap();
        assert!(area.x < 0.0 && area.x + area.w > 0.0, "centered");
        assert!((1..=2001).contains(&strokes.rest(&dials, at(0)).unwrap()));
        // Windows took the keyboard, and Ctrl came up unseen.
        strokes.press_with(stroke(k, false), &dials, at(5000), |_| false);
        assert!(strokes.held().is_empty());
        let mut now = 5000;
        while strokes.step(&dials, at(now), false) {
            now += 16;
            assert!(now < 7000, "it never rests");
        }
        assert_eq!(strokes.groups.len(), 1, "the old one has left");
        strokes.press_with(stroke(k, false), &dials, at(now + 1200), |_| false);
        assert_eq!(strokes.groups[0].caps.len(), 2, "its release was lost");
        now += 3300;
        while strokes.step(&dials, at(now), false) {
            now += 16;
        }
        assert!(strokes.is_empty() && strokes.bounds(&dials).is_none() && strokes.rest(&dials, at(now)).is_none());
    }

    #[test]
    fn many_strokes_stay_within_the_screen() {
        let mut dials = Dials::load(|_| None);
        dials.set(Dial::Keys, 10);
        for (x, arrange) in [(0, SIDE_BY_SIDE), (500, SIDE_BY_SIDE), (1000, SIDE_BY_SIDE), (1000, STACKED), (0, IN_PLACE), (1000, IN_PLACE)] {
            dials.set(Dial::X, x);
            dials.set(Dial::Arrange, arrange);
            let (mut strokes, now) = (Strokes::new().unwrap(), Instant::now());
            strokes.room = 700.0;
            for name in ["a", "b", "space", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "space", "enter", "tab"] {
                strokes.press_with(stroke(keys::scan(name), false), &dials, now, |_| true);
                strokes.release(keys::scan(name), now);
            }
            for _ in 0..3 {
                strokes.step(&dials, now, true);
            }
            let area = strokes.bounds(&dials).unwrap();
            let (left, right) = (area.x + MARGIN, area.x + area.w - MARGIN);
            let share = x as f32 / 1000.0;
            assert!(left >= -700.0 * share - 1.0 && right <= 700.0 * (1.0 - share) + 1.0, "{x}: {left} to {right}");
        }
    }
}
