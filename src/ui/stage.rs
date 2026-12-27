//! The settings pages for the keys and the mouse on the screen, and what is shown there.

use super::*;
use crate::layer::screens;
use crate::cursor;
use crate::dials::{CURSORS, CUSTOM, Colors, Dials, MOTIONS, PAINTS, PAIRS, SHAPES, SIDES, STYLES, TAPS, from_hue, range, to_hue};
use crate::front;
use crate::layer::Layer;
use crate::pointer::{Look, Pointer};
use crate::strokes::{self, HEIGHT as CAP, MOUSE, Strokes, on, stroke};
use crate::{DEMO_TIMER, STAGE_TIMER};
use std::cell::RefCell;
use std::time::Duration;
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, KillTimer, SetTimer};

const HEAD: Rect = rect(206.0, 82.0, 544.0, 56.0);
const PREVIEW: Rect = rect(206.0, 146.0, 544.0, 116.0);
/// The place of `Dial::Accent` in `PAINTS`.
const PRESSED: usize = 5;
const PARTS: [&str; 5] = ["Style", "Colors", "Place", "Keys", "Motion"];
/// Only Windows lets a program change the cursor everywhere.
const MOUSE_PARTS: &[&str] = if cfg!(windows) { &["Highlight", "Cursor"] } else { &["Highlight"] };
/// A modifier on a small picture.
const CORNER: &str = if keys::MAC { "⌘" } else { "Ctrl" };
/// Where the choices begin.
const BODY: f32 = 312.0;
/// The names of the parts of a page.
const BAR: f32 = 90.0;
/// Two columns of choices.
const COLUMN: f32 = 280.0;
const CELL: f32 = 264.0;
const LINE: f32 = 30.0;
const SQUARE: (f32, f32) = (170.0, 80.0);
/// The space between the keys and the edge of the screen.
const EDGE: f32 = 26.0;
/// The shortest time between two frames on the stage. A screen with 60 Hz shows them all.
const FASTEST: Duration = Duration::from_millis(13);
/// The size of the marker on the small screen.
const SPOT: (f32, f32) = (40.0, 16.0);

/// The keys on the real screen.
pub struct Overlay {
    pub strokes: Strokes,
    layer: Layer,
    screen: (RECT, f32),
    /// The place of the keys on the way to where the user wants them, and their size. None while nothing is shown.
    at: Option<[f32; 3]>,
}

/// What plays in the preview.
pub struct Demo {
    strokes: Strokes,
    look: RefCell<Look>,
    script: Vec<(u16, bool, u32)>,
    down: bool,
    last: Instant,
    /// Its size, and how far the newest row is below the middle.
    scale: f32,
    drop: f32,
    /// The last key stays down, to show the color of pressed keys.
    holds: bool,
}

/// The keys that the preview presses once, each with the wait after it. They show what a choice changes.
fn script(about: Dial) -> Vec<(u16, bool, u32)> {
    let tap = |name| [(keys::scan(name), true, 120), (keys::scan(name), false, 70)];
    let click = [(MOUSE, true, 220), (MOUSE, false, 160)];
    let [ctrl, shift] = [keys::LEAD.0, "shiftLeft"].map(|name| (keys::scan(name), true, 150));
    let up = |key: (u16, bool, u32)| (key.0, false, 30);
    match about {
        Dial::Pointer | Dial::Shape | Dial::Always | Dial::Ripple => click.to_vec(),
        Dial::Words | Dial::Case => ["k", "h", "o", "t"].into_iter().flat_map(tap).collect(),
        // Three that do not belong together.
        Dial::Arrange => {
            let copy = |name| [&[ctrl][..], &tap(name), &[up(ctrl), (0, false, 380)]].concat();
            [copy("c"), copy("v"), tap("enter").to_vec()].concat()
        }
        Dial::Accent => vec![ctrl, shift, (keys::scan("k"), true, 120), up(shift), up(ctrl)],
        Dial::Clicks => [&[ctrl][..], &click, &[up(ctrl)]].concat(),
        Dial::Tap | Dial::Force => [&tap("k")[..], &[(0, false, 260)], &tap("enter"), &[(0, false, 260)], &tap("enter"), &[(0, false, 260)], &tap("enter")].concat(),
        // One key after the other, and then a few together.
        Dial::Motion | Dial::From | Dial::To | Dial::Speed => {
            let slow = |name| [&tap(name)[..], &[(0, false, 200)]].concat();
            [slow("k"), slow("h"), slow("o"), vec![(0, false, 250), ctrl, shift], tap("k").to_vec(), vec![up(shift), up(ctrl)]].concat()
        }
        Dial::Count => [&[ctrl][..], &tap("k"), &tap("k"), &tap("k"), &[up(ctrl)]].concat(),
        _ => [&[ctrl, shift][..], &tap("k"), &[up(shift), up(ctrl)]].concat(),
    }
}

/// The colors of a palette.
pub fn colors(dials: &Dials, palette: u32, app: &Theme) -> Colors {
    let theme = match palette as usize {
        0 => app,
        n if n <= WORN => &THEMES[n - 1].1,
        n if palette < CUSTOM => {
            let modifier = PAIRS[n - 1 - WORN].1;
            return Colors {
                key: 0x3b3b3dff,
                modifier,
                ink: 0xfafafaff,
                modifier_ink: on(modifier),
                edge: 0x0e0e0fff,
                accent: mix(modifier, WHITE, 40),
                behind: 0xf7f7f8ff,
            };
        }
        _ => {
            let own = |dial| dials.get(dial) << 8 | 0xff;
            return Colors::of(PAINTS.map(|(dial, _)| own(dial)));
        }
    };
    Colors {
        key: theme.key.top[1].1,
        modifier: theme.modifier.top[1].1,
        ink: theme.ink,
        modifier_ink: theme.ink,
        edge: mix(theme.modifier.top[1].1, BLACK, if theme.dark { 160 } else { 110 }),
        accent: BRIGHT,
        behind: theme.panel,
    }
}

/// The name of a slider or a switch.
fn title(dial: Dial) -> &'static str {
    match dial {
        Dial::Shown => "Show keystrokes",
        Dial::Pointer => "Highlight the mouse",
        Dial::Cursor => "Change the mouse cursor",
        Dial::Everywhere => "On links and text too",
        Dial::Plus => "Plus between keys",
        Dial::Size | Dial::Reach | Dial::Span => "Size",
        Dial::Round => "Roundness",
        Dial::Gap => "Spacing",
        Dial::Strength | Dial::Veil => "Opacity",
        Dial::Panel => "Panel behind the keys",
        Dial::X => "Across",
        Dial::Y => "Down",
        Dial::Words => "Join letters into words",
        Dial::Clicks => "Mouse clicks and wheel",
        Dial::Count => "Count repeats",
        Dial::Speed => "Speed",
        Dial::Force => "Strength",
        Dial::Stay => "Stays for",
        Dial::Keys => "Keys at once",
        Dial::Thick => "Thickness",
        Dial::Full => "Fill",
        Dial::Always => "Always there",
        Dial::Ripple => "Ripple on click",
        _ => "",
    }
}

fn amount(dial: Dial, value: u32) -> String {
    match dial {
        Dial::Stay => format!("{:.1} s", value as f32 / 10.0),
        Dial::X | Dial::Y => format!("{}%", (value + 5) / 10),
        Dial::Reach | Dial::Thick | Dial::Span => format!("{value} px"),
        Dial::Keys => value.to_string(),
        _ => format!("{value}%"),
    }
}

/// A few choices joined into one control: its name and its place, the choice, its values and the control's place.
struct Segments(&'static str, Rect, Dial, &'static [&'static str], Rect);
const KEYS_ROWS: [Segments; 3] = [
    keys_row(0, "Which keys", Dial::Only, &["Everything", "Only shortcuts"]),
    keys_row(1, "Letters", Dial::Case, &["As typed", "Capitals"]),
    keys_row(2, "Key names", Dial::Legend, &["Words", "Symbols", "Both"]),
];
const MOTION_ROWS: [Segments; 3] = [
    Segments("Animation", rect(218.0, 316.0, 200.0, 18.0), Dial::Motion, &MOTIONS, rect(216.0, 336.0, 324.0, 28.0)),
    Segments("On each press", rect(218.0, 370.0, 200.0, 18.0), Dial::Tap, &TAPS, rect(216.0, 390.0, 324.0, 28.0)),
    Segments("New keys", rect(218.0, 445.0, 80.0, 28.0), Dial::Arrange, &["Take the place", "Move others aside", "Stack up"], rect(300.0, 445.0, 440.0, 28.0)),
];
/// Pads with arrows, for where keys come from and where they leave to.
const PADS: [(&str, Dial, Rect); 2] = [
    ("Comes from", Dial::From, rect(566.0, 336.0, 84.0, 84.0)),
    ("Leaves to", Dial::To, rect(658.0, 336.0, 84.0, 84.0)),
];

const fn keys_row(n: usize, name: &'static str, dial: Dial, names: &'static [&'static str]) -> Segments {
    let y = 320.0 + 36.0 * n as f32;
    Segments(name, rect(220.0, y, 104.0, 28.0), dial, names, rect(328.0, y, 412.0, 28.0))
}

/// The place of a side on its pad, in the order of `SIDES`.
fn arm(pad: Rect, side: u32) -> Rect {
    let (x, y) = [(1.0, 1.0), (1.0, 2.0), (1.0, 0.0), (0.0, 1.0), (2.0, 1.0)][side as usize];
    rect(pad.x + 28.0 * x, pad.y + 28.0 * y, 28.0, 28.0)
}

/// A slider or a switch in one of the two columns of a card.
fn slot(column: usize, y: f32) -> Rect {
    rect(CONTENT.x + 14.0 + 266.0 * column as f32, y, 252.0, LINE)
}

fn cell(column: usize, y: f32) -> Rect {
    rect(CONTENT.x + COLUMN * column as f32, y, CELL, LINE)
}

/// The track of a slider in a cell. Its name is before it and its value after it.
fn track(cell: Rect) -> Rect {
    rect(cell.x + 82.0, cell.y + 3.0, cell.w - 132.0, 24.0)
}

/// Where the colors are mixed.
fn mixer(tab: usize) -> f32 {
    if tab == STROKES { 465.0 } else { 466.0 }
}

impl App {
    fn dials(&self) -> &Dials {
        &self.settings.dials
    }

    fn palette(&self) -> Colors {
        colors(self.dials(), self.dials().get(Dial::Palette), self.theme)
    }

    /// The colors in the preview, where the part that the mouse asks about lights up once.
    fn flashing(&self) -> Colors {
        let mut list = self.palette().list();
        for (i, color) in list.iter_mut().enumerate() {
            let value = self.glide(Part::Flash, Id::Paint(i), 1.0, 800, PREVIEW);
            // Up and down once, in even steps of time.
            let light = ((1.0 - (1.0 - value).max(0.0).cbrt()) * std::f32::consts::PI).sin().max(0.0);
            let near = [24, 16, 8].iter().all(|shift| (*color >> shift & 0xff).abs_diff(BRIGHT >> shift & 0xff) < 70);
            *color = mix(*color, if near { WHITE } else { BRIGHT }, (light * 230.0) as u32);
        }
        Colors::of(list)
    }

    /// Lights up one part of the keys in the preview.
    pub fn flash(&mut self, paint: usize) {
        self.motion.get_mut().reset(Part::Flash, Id::Paint(paint).code(), 0.0);
        self.redraw(PREVIEW);
    }

    /// Whether the preview shows the color of pressed keys, or the one behind them.
    fn shows(&self, paint: usize) -> bool {
        self.tab == STROKES && self.part == 1 && self.paint == paint
    }

    /// Holds a key down in the preview while the color of pressed keys is chosen.
    pub fn show_paint(&mut self) {
        let holds = self.shows(PRESSED);
        let Some(demo) = self.demo.as_mut().filter(|demo| demo.holds != holds) else { return };
        if holds {
            return self.replay(Dial::Accent);
        }
        demo.holds = false;
        // The key comes up, after what still has to be played.
        demo.script.insert(0, (keys::scan("k"), false, 30));
        unsafe { SetTimer(self.window, DEMO_TIMER, 30, None) };
    }

    /// The color that the mixer changes.
    fn painted(&self) -> (Dial, u32) {
        if self.tab == POINTER {
            let dial = if self.part == 0 { Dial::Ring } else { Dial::Tint };
            return (dial, self.dials().get(dial) << 8 | 0xff);
        }
        (PAINTS[self.paint].0, self.palette().list()[self.paint])
    }

    fn rows(&self) -> &'static [Segments] {
        match (self.tab, self.part) {
            (STROKES, 3) => &KEYS_ROWS,
            (STROKES, 4) => &MOTION_ROWS,
            _ => &[],
        }
    }

    /// What belongs together lies on one card.
    fn cards(&self) -> &'static [Rect] {
        const STYLE: &[Rect] = &[rect(CONTENT.x, 470.0, CONTENT.w, 74.0)];
        const PLACE: &[Rect] = &[rect(482.0, 312.0, 268.0, 157.0)];
        const KEYS: &[Rect] = &[rect(CONTENT.x, 310.0, CONTENT.w, 120.0), rect(CONTENT.x, 438.0, CONTENT.w, 88.0)];
        const MOTION: &[Rect] = &[rect(CONTENT.x, 310.0, 344.0, 118.0), rect(558.0, 310.0, 192.0, 118.0), rect(CONTENT.x, 436.0, CONTENT.w, 110.0)];
        match (self.tab, self.part) {
            (STROKES, 0) => STYLE,
            (STROKES, 2) => PLACE,
            (STROKES, 3) => KEYS,
            (STROKES, 4) => MOTION,
            _ => &[],
        }
    }

    /// Draws a control whose choices are joined. The light behind the chosen one glides along.
    pub(super) fn draw_segments(&self, pen: &Pen, theme: &Theme, area: Rect, id: Id, (chosen, count): (u32, usize)) -> Rect {
        pen.fill(area, 8.0, Fill::Color(theme.well));
        pen.outline(area, 8.0, theme.line, 1.0);
        let width = area.w / count as f32;
        let x = self.glide(Part::Slide, id, width * chosen as f32, 200, area.inset(-2.0, -2.0, -2.0, -2.0));
        let pill = rect(area.x + x, area.y, width, area.h).inset(2.5, 2.5, 2.5, 2.5);
        pen.fill(pill.inset(0.0, 1.0, 0.0, -1.0), 6.0, Fill::Color(0x00000030));
        pen.fill(pill, 6.0, Fill::Down(theme.face, 0.0));
        pen.outline(pill, 6.0, theme.edge, 1.0);
        pill
    }

    pub(super) fn stage_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        let dials = self.dials();
        let named = |dial| if dial == Dial::Keys && dials.get(Dial::Arrange) == strokes::STACKED { "Most rows" } else { title(dial) };
        let mut add = |id, area, kind, label: &str| items.push(Item { id, area, kind, label: label.into() });
        let slider = |dial| {
            let (least, most) = range(dial);
            Kind::Slider(dials.get(dial), least, most)
        };
        let mix = |add: &mut dyn FnMut(Id, Rect, Kind, &str)| {
            let y = mixer(self.tab);
            add(Id::Square, rect(CONTENT.x, y, SQUARE.0, SQUARE.1), Kind::Button, "Saturation and brightness");
            for (i, (name, most)) in [("Hue", 359), ("Saturation", 100), ("Brightness", 100)].into_iter().enumerate() {
                let area = rect(CONTENT.x + 270.0, y - 1.0 + 28.0 * i as f32, 150.0, 24.0);
                add(Id::Shade(i), area, Kind::Slider(self.shade[i], 0, most), name);
            }
        };
        match self.tab {
            STROKES => {
                add(Id::Replay, PREVIEW, Kind::Button, "Play the preview");
                add(Id::Turn(Dial::Shown), HEAD, Kind::Switch(dials.on(Dial::Shown)), title(Dial::Shown));
                for (i, name) in PARTS.iter().enumerate() {
                    add(Id::Part(i as u32), rect(CONTENT.x + BAR * i as f32, 270.0, BAR, 30.0), Kind::Tab(self.part == i as u32), name);
                }
                add(Id::Reset, rect(674.0, 269.0, 76.0, 32.0), Kind::Button, "Reset");
                let sliders: &[(Dial, f32)] = match self.part {
                    0 => &[(Dial::Size, 478.0), (Dial::Round, 478.0), (Dial::Gap, 507.0), (Dial::Strength, 507.0)],
                    4 => &[(Dial::Speed, 480.0), (Dial::Stay, 480.0), (Dial::Force, 510.0), (Dial::Keys, 510.0)],
                    _ => &[],
                };
                for (n, (dial, y)) in sliders.iter().enumerate() {
                    add(Id::Dial(*dial), track(slot(n % 2, *y)), slider(*dial), named(*dial));
                }
                for Segments(_, _, dial, names, whole) in self.rows() {
                    let width = whole.w / names.len() as f32;
                    for (value, name) in names.iter().enumerate() {
                        let area = rect(whole.x + width * value as f32, whole.y, width, whole.h);
                        add(Id::Choice(*dial, value as u32), area, Kind::Radio(dials.get(*dial) == value as u32), name);
                    }
                }
                match self.part {
                    0 => {
                        for (i, name) in STYLES.iter().enumerate() {
                            let area = rect(CONTENT.x + 68.6 * (i % 8) as f32, BODY - 2.0 + 78.0 * (i / 8) as f32, 63.8, 74.0);
                            add(Id::Choice(Dial::Style, i as u32), area, Kind::Radio(dials.get(Dial::Style) == i as u32), &format!("{name} style"));
                        }
                    }
                    1 => {
                        for i in 0..=CUSTOM {
                            let area = rect(CONTENT.x + 61.2 * (i % 9) as f32, BODY - 2.0 + 44.0 * (i / 9) as f32, 54.4, 40.0);
                            let label = format!("{} colors", palette_name(i));
                            add(Id::Choice(Dial::Palette, i), area, Kind::Radio(dials.get(Dial::Palette) == i), &label);
                        }
                        for (i, (_, name)) in PAINTS.iter().enumerate() {
                            add(Id::Paint(i), rect(CONTENT.x + 78.3 * i as f32, 403.0, 74.2, 56.0), Kind::Radio(self.paint == i), name);
                        }
                        mix(&mut add);
                    }
                    2 => {
                        add(Id::Spot, self.small_screen(), Kind::Button, "Place of the keys");
                        add(Id::Dial(Dial::X), track(rect(496.0, 322.0, 244.0, LINE)), slider(Dial::X), title(Dial::X));
                        add(Id::Dial(Dial::Y), track(rect(496.0, 352.0, 244.0, LINE)), slider(Dial::Y), title(Dial::Y));
                        let screen = match dials.get(Dial::Screen) {
                            0 => "On the screen with the mouse".into(),
                            n => format!("On screen {n}"),
                        };
                        add(Id::Screen, rect(494.0, 388.0, 244.0, 34.0), Kind::Button, &screen);
                        add(Id::Turn(Dial::Panel), rect(496.0, 431.0, 242.0, LINE), Kind::Switch(dials.on(Dial::Panel)), title(Dial::Panel));
                    }
                    3 => {
                        for (n, dial) in [Dial::Words, Dial::Clicks, Dial::Count, Dial::Plus].into_iter().enumerate() {
                            let area = slot(n % 2, 448.0 + 36.0 * (n / 2) as f32);
                            add(Id::Turn(dial), area, Kind::Switch(dials.on(dial)), title(dial));
                        }
                    }
                    _ => {
                        for (name, dial, pad) in PADS {
                            for (value, side) in SIDES.iter().enumerate() {
                                let chosen = Kind::Radio(dials.get(dial) == value as u32);
                                add(Id::Choice(dial, value as u32), arm(pad, value as u32), chosen, &format!("{name}: {side}"));
                            }
                        }
                    }
                }
            }
            POINTER => {
                let cursor = self.part == 1;
                if !cursor || dials.on(Dial::Pointer) {
                    add(Id::Replay, PREVIEW, Kind::Button, "Play the preview");
                }
                let whole = if cursor { Dial::Cursor } else { Dial::Pointer };
                add(Id::Turn(whole), HEAD, Kind::Switch(dials.on(whole)), title(whole));
                for (i, name) in MOUSE_PARTS.iter().enumerate() {
                    add(Id::Part(i as u32), rect(CONTENT.x + BAR * i as f32, 270.0, BAR, 30.0), Kind::Tab(self.part == i as u32), name);
                }
                add(Id::Reset, rect(674.0, 269.0, 76.0, 32.0), Kind::Button, "Reset");
                mix(&mut add);
                if cursor {
                    for (i, name) in CURSORS.iter().enumerate() {
                        let area = rect(CONTENT.x + 60.8 * (i % 9) as f32, 308.0 + 61.0 * (i / 9) as f32, 57.0, 58.0);
                        add(Id::Choice(Dial::Tip, i as u32), area, Kind::Radio(dials.get(Dial::Tip) == i as u32), &format!("{name} cursor"));
                    }
                    add(Id::Dial(Dial::Span), track(cell(0, 432.0)), slider(Dial::Span), title(Dial::Span));
                    add(Id::Turn(Dial::Everywhere), cell(1, 432.0), Kind::Switch(dials.on(Dial::Everywhere)), title(Dial::Everywhere));
                    return items;
                }
                for (i, name) in SHAPES.iter().enumerate() {
                    let area = rect(CONTENT.x + 54.9 * i as f32, 308.0, 50.0, 66.0);
                    add(Id::Choice(Dial::Shape, i as u32), area, Kind::Radio(dials.get(Dial::Shape) == i as u32), &format!("{name} shape"));
                }
                for (n, dial) in [Dial::Reach, Dial::Veil, Dial::Thick, Dial::Full].into_iter().enumerate() {
                    add(Id::Dial(dial), track(cell(n % 2, 376.0 + 28.0 * (n / 2) as f32)), slider(dial), title(dial));
                }
                for (n, dial) in [Dial::Always, Dial::Ripple].into_iter().enumerate() {
                    add(Id::Turn(dial), cell(n, 433.0), Kind::Switch(dials.on(dial)), title(dial));
                }
            }
            _ => {}
        }
        items
    }

    /// The slider that the wheel would move here.
    pub(super) fn dial_near(&self, x: f32, y: f32) -> Option<Id> {
        let near = |item: &Item| item.id.is_slider() && item.area.inset(-6.0, 0.0, -48.0, 0.0).contains(x, y);
        self.stage_items().iter().find(|item| near(item)).map(|item| item.id)
    }

    /// A picture of the chosen screen, in its shape.
    fn small_screen(&self) -> Rect {
        let (area, _) = self.stage_screen();
        let (width, height) = ((area.right - area.left).max(1) as f32, (area.bottom - area.top).max(1) as f32);
        let scale = (CELL / width).min(168.0 / height);
        rect(CONTENT.x + (CELL - width * scale) / 2.0, BODY + 4.0, width * scale, height * scale)
    }

    /// The marker on the small screen.
    fn spot(&self) -> Rect {
        let area = self.small_screen().inset(4.0, 4.0, 4.0, 4.0);
        let share = |dial| self.dials().get(dial) as f32 / 1000.0;
        rect(area.x + (area.w - SPOT.0) * share(Dial::X), area.y + (area.h - SPOT.1) * share(Dial::Y), SPOT.0, SPOT.1)
    }

    pub(super) fn draw_stage(&self, pen: &Pen, theme: &Theme, part: Rect) {
        let (title, detail) = match self.tab {
            STROKES if self.settings.get(Flag::Shortcut) => (title(Dial::Shown), if keys::MAC { "⌥⇧V turns this on or off. Hidden in password fields." } else { "Alt+Shift+V turns this on or off. Hidden in password fields." }),
            STROKES => (title(Dial::Shown), "On the screen, for everyone who watches. Hidden in password fields."),
            POINTER if self.part == 1 => (title(Dial::Cursor), "In all of Windows, until you turn this off or quit KhotKhot"),
            #[cfg(target_os = "linux")]
            _ if port::os::is_wayland() => (title(Dial::Pointer), "Wayland hides the mouse over most apps, so this works best with X11"),
            _ => (title(Dial::Pointer), "A shape around the mouse, so that others can follow it"),
        };
        self.card(pen, HEAD, 12.0);
        let text = rect(HEAD.x + 16.0, HEAD.y + 9.0, HEAD.w - 90.0, 19.0);
        pen.text(title, text, 13.5, 600, Align::Left, theme.ink);
        pen.text(detail, text.inset(0.0, 20.0, 0.0, -18.0), 12.0, 400, Align::Left, theme.secondary);

        if PREVIEW.touches(&part) {
            pen.fill(PREVIEW, 12.0, Fill::Down(theme.case, 0.3));
            pen.outline(PREVIEW, 12.0, theme.line, 1.0);
        }
        if let Some(demo) = self.demo.as_ref().filter(|_| PREVIEW.touches(&part)) {
            let center = (PREVIEW.x + PREVIEW.w / 2.0, PREVIEW.y + PREVIEW.h / 2.0);
            pen.clip(PREVIEW, || {
                if self.tab == STROKES {
                    let dials = self.demo_dials();
                    pen.faded(dials.part(Dial::Strength), || {
                        pen.zoomed(center.0, center.1 + demo.drop * demo.scale, demo.scale, || demo.strokes.draw(pen, &dials, &self.flashing()));
                    });
                } else {
                    let scale = (50.0 / self.dials().get(Dial::Reach) as f32).min(1.0);
                    if self.part == 0 || self.dials().on(Dial::Pointer) {
                        pen.zoomed(center.0, center.1, scale, || demo.look.borrow().draw(pen, self.dials()));
                    }
                    if self.part == 1 || self.dials().on(Dial::Cursor) {
                        // The large ones fit too.
                        let scale = (56.0 / self.dials().get(Dial::Span) as f32).min(1.0);
                        return pen.zoomed(center.0, center.1, scale, || cursor::draw(pen, self.dials()));
                    }
                    // The arrow of Windows.
                    const ARROW: &str = "M0,0 V16.5 L3.9,12.9 6.4,18.6 8.7,17.6 6.2,12 H11.7 Z";
                    pen.path(ARROW, center, (12.0, 19.0), Fill::Color(WHITE));
                    pen.line(ARROW, center, 1.0, BLACK, 1.0);
                }
            });
        }
        let count = if self.tab == STROKES { PARTS.len() } else { MOUSE_PARTS.len() };
        let bar = rect(CONTENT.x, 270.0, BAR * count as f32, 30.0);
        // Each page has a light of its own, so that it does not glide between pages.
        let pill = self.draw_segments(pen, theme, bar, Id::Tab(self.tab), (self.part, count));
        pen.fill(rect(pill.x + pill.w / 2.0 - 9.0, pill.y + pill.h - 2.5, 18.0, 2.5), 1.2, Fill::Color(BRIGHT));
        self.cards().iter().for_each(|card| self.card(pen, *card, 10.0));
        for Segments(name, place, dial, names, whole) in self.rows() {
            // A name above its control is smaller than one beside it.
            let above = place.y < whole.y;
            pen.text(name, *place, if above { 12.0 } else { 13.0 }, if above { 600 } else { 400 }, Align::Left, if above { theme.secondary } else { theme.ink });
            self.draw_segments(pen, theme, *whole, Id::Choice(*dial, 0), (self.dials().get(*dial), names.len()));
        }
        for (name, dial, pad) in PADS.into_iter().filter(|_| self.tab == STROKES && self.part == 4) {
            pen.text(name, rect(pad.x - 4.0, 316.0, pad.w + 8.0, 18.0), 12.0, 600, Align::Center, theme.secondary);
            const CROSS: &str = "M36,0 H48 Q56,0 56,8 V28 H76 Q84,28 84,36 V48 Q84,56 76,56 H56 V76 Q56,84 48,84 H36 Q28,84 28,76 V56 H8 Q0,56 0,48 V36 Q0,28 8,28 H28 V8 Q28,0 36,0 Z";
            pen.path(CROSS, (pad.x, pad.y), (pad.w, pad.h), Fill::Color(theme.well));
            pen.line(CROSS, (pad.x, pad.y), 1.0, theme.line, 1.0);
            let to = arm(pad, self.dials().get(dial));
            let x = self.glide(Part::Slide, Id::Choice(dial, 0), to.x, 200, pad);
            let y = self.glide(Part::Slide, Id::Choice(dial, 1), to.y, 200, pad);
            pen.fill(rect(x + 2.5, y + 2.5, 23.0, 23.0), 6.5, Fill::Down(ORANGE, 0.0));
        }
        if self.tab == POINTER || self.part == 1 {
            let y = mixer(self.tab);
            let color = self.painted().1;
            let swatch = rect(690.0, y, 60.0, 52.0);
            pen.fill(swatch, 8.0, Fill::Color(color));
            pen.outline(swatch, 8.0, theme.box_edge, 1.0);
            pen.text(&format!("#{:06X}", color >> 8), rect(682.0, y + 56.0, 76.0, 22.0), 12.0, 600, Align::Center, theme.secondary);
        }
    }

    pub(super) fn draw_stage_item(&self, pen: &Pen, theme: &Theme, item: &Item, hover: f32, toggle: impl Fn(bool) -> f32) {
        let area = item.area;
        let ink = |lit: f32| mix(theme.secondary, theme.ink, (lit * 256.0) as u32);
        let edge = mix(theme.edge, theme.ink, (hover * 180.0) as u32);
        // A frame around what is chosen, as around the themes.
        let chosen = |face: Rect, on: bool| {
            let lit = toggle(on);
            pen.outline(face.inset(-3.0, -3.0, -3.0, -3.0), 11.0, BRIGHT & 0xffffff00 | (lit * 255.0) as u32, 2.0);
            lit
        };
        // Under the mouse, before it is chosen.
        let light = |lit: f32| pen.fill(area.inset(2.5, 2.5, 2.5, 2.5), 6.0, Fill::Color(theme.line & 0xffffff00 | (hover * (1.0 - lit) * 150.0) as u32));
        match (item.id, item.kind) {
            (Id::Dial(dial), Kind::Slider(value, least, most)) => {
                pen.text(&item.label, rect(area.x - 82.0, area.y, 82.0, area.h), 13.0, 400, Align::Left, theme.ink);
                pen.text(&amount(dial, value), rect(area.x + area.w + 4.0, area.y, 46.0, area.h), 12.0, 400, Align::Right, theme.secondary);
                draw_slider(pen, theme, area, (value - least) as f32 / (most - least) as f32, hover);
            }
            (Id::Shade(i), Kind::Slider(value, least, most)) => {
                pen.text(&item.label, rect(area.x - 86.0, area.y, 84.0, area.h), 13.0, 400, Align::Left, theme.ink);
                let unit = if i == 0 { "°" } else { "%" };
                pen.text(&format!("{value}{unit}"), rect(area.x + area.w + 2.0, area.y, 48.0, area.h), 12.0, 400, Align::Right, theme.secondary);
                let line = rect(area.x, area.y + 8.0, area.w, 8.0);
                let at = |share: f32| {
                    let mut shade = self.shade;
                    shade[i] = (share * most as f32) as u32;
                    if i == 0 { from_hue([shade[0], 100, 100]) } else { from_hue(shade) }
                };
                const PIECES: usize = 40;
                for n in 0..PIECES {
                    let piece = rect(line.x + line.w / PIECES as f32 * n as f32, line.y, line.w / PIECES as f32 + 0.6, line.h);
                    pen.fill(piece, 0.0, Fill::Color(at((n as f32 + 0.5) / PIECES as f32)));
                }
                pen.outline(line, 4.0, theme.box_edge, 1.0);
                let x = area.x + 9.0 + (area.w - 18.0) * (value - least) as f32 / (most - least) as f32;
                let size = 8.0 + hover * 1.5;
                pen.dot((x, area.y + 12.0), size, 0xfffdf8ff);
                pen.dot((x, area.y + 12.0), size - 2.5, at(value as f32 / most as f32));
                pen.outline(rect(x - size, area.y + 12.0 - size, size * 2.0, size * 2.0), size, 0x00000060, 1.0);
            }
            (Id::Replay, _) => {
                let (x, y) = (area.x + area.w - 20.0, area.y + 20.0);
                pen.dot((x, y), 11.0 + hover, mix(theme.line, BRIGHT, (hover * 256.0) as u32));
                pen.path("M0,0 L7,4 0,8 Z", (x - 2.4, y - 4.0), (7.0, 8.0), Fill::Color(if hover > 0.5 { ON_ORANGE } else { theme.ink }));
            }
            (Id::Square, _) => {
                pen.fill(area, 8.0, Fill::Color(from_hue([self.shade[0], 100, 100])));
                pen.fill(area, 8.0, Fill::Across(&[(0.0, 0xffffffff), (1.0, 0xffffff00)]));
                pen.fill(area, 8.0, Fill::Blend(0x00000000, 0x000000ff));
                pen.outline(area, 8.0, theme.box_edge, 1.0);
                let (x, y) = (area.x + area.w * self.shade[1] as f32 / 100.0, area.y + area.h * (1.0 - self.shade[2] as f32 / 100.0));
                let (x, y) = (x.clamp(area.x + 6.0, area.x + area.w - 6.0), y.clamp(area.y + 6.0, area.y + area.h - 6.0));
                pen.outline(rect(x - 6.0, y - 6.0, 12.0, 12.0), 6.0, 0x00000090, 3.0);
                pen.outline(rect(x - 6.0, y - 6.0, 12.0, 12.0), 6.0, WHITE, 2.0);
            }
            (Id::Turn(Dial::Shown | Dial::Pointer | Dial::Cursor), Kind::Switch(on)) => {
                pen.fill(area.inset(6.0, 5.0, 6.0, 4.0), 8.0, Fill::Color(theme.line & 0xffffff00 | (hover * 60.0) as u32));
                draw_switch(pen, theme, rect(area.x + area.w - 60.0, area.y + 16.0, 44.0, 24.0), toggle(on), false);
            }
            (Id::Turn(_), Kind::Switch(on)) => {
                pen.text(&item.label, area.inset(0.0, 0.0, 50.0, 0.0), 13.0, 400, Align::Left, ink(0.6 + hover * 0.4));
                draw_switch(pen, theme, rect(area.x + area.w - 44.0, area.y + 3.0, 44.0, 24.0), toggle(on), false);
            }
            (Id::Part(_), Kind::Tab(on)) => {
                let lit = toggle(on);
                light(lit);
                pen.text(&item.label, area.inset(0.0, 0.0, 0.0, 1.0), 13.0, if on { 600 } else { 400 }, Align::Center, ink(lit.max(hover)));
            }
            (Id::Choice(Dial::Style, style), Kind::Radio(on)) => {
                let face = area.inset(0.0, 0.0, 0.0, 18.0);
                self.card(pen, face, 9.0);
                pen.outline(face, 9.0, edge, 1.0);
                let lit = chosen(face, on);
                let mut dials = self.dials().clone();
                dials.set(Dial::Style, style);
                let key = strokes::sample(keys::scan("k"), "K");
                let width = strokes::cap_width(pen, &key, &dials);
                pen.zoomed(face.x + face.w / 2.0, face.y + face.h / 2.0, 0.74, || {
                    // The key goes down under the mouse.
                    strokes::draw_key(pen, &dials, &self.palette(), &key, rect(-width / 2.0, -CAP / 2.0, width, CAP), hover);
                });
                let name = rect(area.x - 2.0, area.y + area.h - 17.0, area.w + 4.0, 17.0);
                pen.text(STYLES[style as usize], name, 11.5, if on { 600 } else { 400 }, Align::Center, ink(lit.max(hover)));
            }
            (Id::Choice(Dial::Palette, palette), Kind::Radio(on)) => {
                let face = area.inset(0.0, 0.0, 0.0, 16.0);
                let look = colors(self.dials(), palette, self.theme);
                pen.fill(face, 7.0, Fill::Color(look.behind));
                for (x, color) in [(5.0, look.modifier), (area.w / 2.0 + 1.0, look.key)] {
                    let half = rect(face.x + x, face.y + 5.0, area.w / 2.0 - 6.0, face.h - 10.0);
                    pen.fill(half.inset(0.0, 2.0, 0.0, -2.0), 4.0, Fill::Color(look.edge));
                    // The keys go down under the mouse.
                    pen.fill(half.inset(0.0, 2.0 * hover, 0.0, -2.0 * hover), 4.0, Fill::Color(color));
                }
                pen.outline(face, 7.0, edge, 1.0);
                let lit = chosen(face, on);
                pen.text(palette_name(palette), rect(area.x - 4.0, area.y + area.h - 15.0, area.w + 8.0, 15.0), 11.0, 400, Align::Center, ink(lit.max(hover)));
            }
            (Id::Paint(i), Kind::Radio(on)) => {
                let face = area.inset(0.0, 0.0, 0.0, 17.0);
                self.card(pen, face, 9.0);
                pen.clip(face, || draw_paint(pen, theme, &self.palette(), i, face, hover));
                pen.outline(face, 9.0, edge, 1.0);
                let lit = chosen(face, on);
                let name = rect(area.x - 2.0, area.y + area.h - 15.0, area.w + 4.0, 15.0);
                pen.text(&item.label, name, 11.5, if on { 600 } else { 400 }, Align::Center, ink(lit.max(hover)));
            }
            (Id::Choice(Dial::Shape, shape), Kind::Radio(on)) => {
                let face = area.inset(0.0, 0.0, 0.0, 18.0);
                self.card(pen, face, 9.0);
                pen.outline(face, 9.0, edge, 1.0);
                let lit = chosen(face, on);
                let mut dials = self.dials().clone();
                dials.set(Dial::Shape, shape);
                dials.set(Dial::Reach, 30);
                pen.zoomed(face.x + face.w / 2.0, face.y + face.h / 2.0, 0.58, || Look::at_rest().draw(pen, &dials));
                let name = rect(area.x - 5.0, area.y + area.h - 17.0, area.w + 10.0, 17.0);
                pen.text(SHAPES[shape as usize], name, 10.5, if on { 600 } else { 400 }, Align::Center, ink(lit.max(hover)));
            }
            (Id::Choice(Dial::Tip, tip), Kind::Radio(on)) => {
                let face = area.inset(0.0, 0.0, 0.0, 16.0);
                self.card(pen, face, 9.0);
                pen.outline(face, 9.0, edge, 1.0);
                let lit = chosen(face, on);
                let mut dials = self.dials().clone();
                dials.set(Dial::Tip, tip);
                dials.set(Dial::Span, 32);
                // The first ones hang from their tip, and a hand from its finger.
                let (x, y) = match tip {
                    0 | 3 => (-9.0, -14.0),
                    6 => (-2.0, -13.5),
                    1..9 => (-13.0, -13.0),
                    _ => (0.0, 0.0),
                };
                pen.zoomed(face.x + face.w / 2.0, face.y + face.h / 2.0, 0.92, || pen.shifted(x, y, || cursor::draw(pen, &dials)));
                let name = rect(area.x - 2.0, area.y + area.h - 15.0, area.w + 4.0, 15.0);
                pen.text(CURSORS[tip as usize], name, 11.0, if on { 600 } else { 400 }, Align::Center, ink(lit.max(hover)));
            }
            (Id::Choice(dial @ (Dial::From | Dial::To), side), Kind::Radio(on)) => {
                let lit = toggle(on);
                pen.fill(area.inset(2.5, 2.5, 2.5, 2.5), 6.5, Fill::Color(theme.line & 0xffffff00 | (hover * (1.0 - lit) * 190.0) as u32));
                let color = mix(ink(hover), ON_ORANGE, (lit * 256.0) as u32);
                let (x, y) = (area.x + 9.0, area.y + 9.0);
                // Arrows point the way that the key takes: toward the middle, or away from it.
                const ARROWS: [&str; 4] = ["M5,9 V1 M1.6,4.4 L5,1 8.4,4.4", "M5,1 V9 M1.6,5.6 L5,9 8.4,5.6", "M1,5 H9 M5.6,1.6 L9,5 5.6,8.4", "M9,5 H1 M4.4,1.6 L1,5 4.4,8.4"];
                match (side, dial) {
                    (0, _) => pen.outline(rect(x, y, 10.0, 10.0), 3.0, color, 1.6),
                    (1..=4, Dial::From) => pen.line(ARROWS[side as usize - 1], (x, y), 1.0, color, 1.6),
                    _ => pen.line(ARROWS[(side as usize - 1) ^ 1], (x, y), 1.0, color, 1.6),
                }
            }
            (Id::Choice(..) | Id::Updates(_) | Id::Size(_), Kind::Radio(on)) => {
                let lit = toggle(on);
                light(lit);
                pen.text(&item.label, area.inset(0.0, 0.0, 0.0, 1.0), 12.5, if on { 600 } else { 400 }, Align::Center, ink(lit.max(hover)));
            }
            (Id::Spot, _) => {
                pen.fill(area.inset(-4.0, -4.0, -4.0, -4.0), 9.0, Fill::Color(0x000000ff));
                pen.fill(area, 5.0, Fill::Down(theme.case, 0.4));
                // The taskbar, and lines through the middle.
                pen.fill(rect(area.x, area.y + area.h - 7.0, area.w, 7.0), 0.0, Fill::Color(0x00000040));
                pen.fill(rect(area.x + area.w / 2.0, area.y, 1.0, area.h), 0.0, Fill::Color(0xffffff30));
                pen.fill(rect(area.x, area.y + area.h / 2.0, area.w, 1.0), 0.0, Fill::Color(0xffffff30));
                let (spot, look) = (self.spot(), self.palette());
                pen.fill(spot.inset(-2.0 - hover, -2.0 - hover, -2.0 - hover, -2.0 - hover), 5.0 + hover, Fill::Color(look.behind));
                pen.fill(rect(spot.x + 1.0, spot.y + 1.0, 22.0, 14.0), 3.0, Fill::Color(look.modifier));
                pen.fill(rect(spot.x + 25.0, spot.y + 1.0, 14.0, 14.0), 3.0, Fill::Color(look.accent));
            }
            _ => {}
        }
    }

    // What the pages change

    /// Follows the mouse while it holds a slider, the square of colors or the marker.
    pub fn drag(&mut self, id: Id, x: f32, y: f32) {
        match id {
            Id::Square => {
                let area = rect(CONTENT.x, mixer(self.tab), SQUARE.0, SQUARE.1);
                let share = |value: f32| (value.clamp(0.0, 1.0) * 100.0).round() as u32;
                (self.shade[1], self.shade[2]) = (share((x - area.x) / area.w), share(1.0 - (y - area.y) / area.h));
                self.mixed();
            }
            Id::Spot => {
                let area = self.small_screen().inset(4.0, 4.0, 4.0, 4.0);
                let share = |at: f32, room: f32| {
                    let value = (at / room * 1000.0).round().clamp(0.0, 1000.0) as u32;
                    // The middle is easy to hit.
                    if value.abs_diff(500) < 18 { 500 } else { value }
                };
                let place = (share(x - area.x - SPOT.0 / 2.0, area.w - SPOT.0), share(y - area.y - SPOT.1 / 2.0, area.h - SPOT.1));
                self.set_dial(Dial::X, place.0);
                self.set_dial(Dial::Y, place.1);
            }
            Id::Dial(_) | Id::Shade(_) => {
                let track = self.stage_items().into_iter().find(|item| item.id == id);
                if let Some(Item { area, kind: Kind::Slider(_, least, most), .. }) = track {
                    self.set_slider(id, value_at(area, least as f32, most as f32, x));
                }
            }
            Id::Volume | Id::Knob => self.set_volume(self.volume_at(id, x, y)),
            _ => self.set_slider(id, slider_at(id, x)),
        }
    }

    pub fn set_dial(&mut self, dial: Dial, value: u32) {
        self.settings.dials.set(dial, value);
        if matches!(dial, Dial::X | Dial::Y | Dial::Size | Dial::Screen | Dial::Panel) {
            self.show_place();
        }
        if let (Dial::Shown, 0, Some(overlay)) = (dial, value, &mut self.overlay) {
            overlay.strokes.clear();
        }
        // While the mouse drags, only what changes is drawn again.
        match self.active {
            Some(Id::Dial(_) | Id::Spot) => self.retouch(dial),
            _ => self.restage(),
        }
    }

    /// Draws again what a slider changes.
    fn retouch(&mut self, dial: Dial) {
        if let Some(item) = self.stage_items().iter().find(|item| item.id == Id::Dial(dial)) {
            self.redraw(item.area.inset(-84.0, 0.0, -52.0, 0.0));
        }
        self.redraw(PREVIEW);
        match dial {
            Dial::Round | Dial::Gap => self.redraw(rect(CONTENT.x, BODY, CONTENT.w, 154.0)),
            Dial::Thick | Dial::Full => self.redraw(rect(CONTENT.x, 304.0, CONTENT.w, 74.0)),
            Dial::X | Dial::Y => self.redraw(self.small_screen()),
            _ => {}
        }
        let _ = self.frames.send(());
    }

    pub fn set_shade(&mut self, i: usize, value: u32) {
        self.shade[i] = value.min(if i == 0 { 359 } else { 100 });
        self.mixed();
    }

    /// Puts the mixed color where it belongs. The first change of a ready palette starts the user's own from it.
    fn mixed(&mut self) {
        let (dial, _) = self.painted();
        if self.tab == STROKES && self.dials().get(Dial::Palette) != CUSTOM {
            let start = self.palette().list();
            PAINTS.iter().zip(start).for_each(|((dial, _), color)| self.settings.dials.set(*dial, color >> 8));
            self.settings.dials.set(Dial::Palette, CUSTOM);
        }
        self.settings.dials.set(dial, from_hue(self.shade) >> 8);
        if dial == Dial::Behind {
            // Its color could not be seen otherwise.
            self.settings.dials.set(Dial::Panel, 1);
        }
        self.restage();
    }

    /// Brings the mixer to the color that is chosen now.
    pub fn take_shade(&mut self) {
        self.shade = to_hue(self.painted().1);
    }

    /// Puts the choices about keys and the mouse on the screen into effect.
    pub fn restage(&mut self) {
        let dials = self.settings.dials.clone();
        let shown = dials.on(Dial::Shown);
        // Without this, passwords could be shown.
        let watch = shown || self.settings.get(Flag::Passwords);
        if watch != self.passwords.is_some() {
            self.passwords = watch.then(front::PasswordWatch::start);
        }
        let hears = self.settings.get(Flag::Mouse) || shown && dials.on(Dial::Clicks);
        let follows = dials.on(Dial::Pointer);
        if std::mem::replace(&mut self.hears, (hears, follows)) != (hears, follows) {
            hook::hear_mouse(hears, follows);
        }
        if follows != self.pointer.is_some() {
            // Without memory for its window there is no highlight, and everything else goes on.
            self.pointer = follows.then(|| Pointer::new().ok()).flatten();
        }
        self.wear();
        self.want_demo();
        let _ = self.frames.send(());
        self.refresh();
    }

    /// Puts the chosen cursor on, or takes it off. While a color is mixed, it waits.
    pub fn wear(&mut self) {
        let look = cursor::look(&self.settings.dials);
        if look == self.worn || self.active.is_some_and(Id::is_dragged) {
            return;
        }
        // Without memory for the picture, the one from Windows stays.
        if look.is_none() || cursor::put_on(&self.settings.dials).is_err() {
            cursor::take_off();
        }
        self.worn = look;
    }

    /// Plays the preview while its page is open.
    pub fn want_demo(&mut self) {
        let open = self.view == View::Settings && matches!(self.tab, STROKES | POINTER) && self.surface.is_some();
        if open && self.demo.is_none() {
            let look = RefCell::new(Look::at_rest());
            let scale = self.demo_fit().0;
            self.demo = Strokes::new().ok().map(|mut strokes| {
                strokes.keep = true;
                Demo { strokes, look, script: Vec::new(), down: false, last: Instant::now(), scale, drop: 0.0, holds: false }
            });
            self.replay(if self.tab == POINTER { Dial::Pointer } else { Dial::Shown });
        } else if !open && self.demo.take().is_some() {
            let _ = unsafe { KillTimer(self.window, DEMO_TIMER) };
        }
    }

    /// Plays the preview once, for what a choice changes.
    pub fn replay(&mut self, about: Dial) {
        let about = match about {
            _ if self.shows(PRESSED) => Dial::Accent,
            Dial::Shown if self.dials().get(Dial::Arrange) != strokes::IN_PLACE => Dial::Arrange,
            _ => about,
        };
        let Some(demo) = &mut self.demo else { return };
        demo.holds = about == Dial::Accent;
        let wait = if demo.strokes.is_empty() { 200 } else { 380 };
        demo.strokes.clear();
        demo.script = script(about);
        demo.script.reverse();
        demo.down = false;
        unsafe { SetTimer(self.window, DEMO_TIMER, wait, None) };
        let _ = self.frames.send(());
    }

    /// The preview is in the middle of its small stage.
    fn demo_dials(&self) -> Dials {
        let mut dials = self.dials().clone();
        dials.set(Dial::X, 500);
        dials.set(Dial::Y, 500);
        dials.set(Dial::Only, 0);
        if dials.get(Dial::Arrange) == strokes::STACKED {
            // More rows would be too small to read.
            dials.set(Dial::Keys, dials.get(Dial::Keys).min(3));
        }
        if self.shows(PAINTS.len() - 1) {
            dials.set(Dial::Panel, 1);
        }
        dials
    }

    /// The size at which every row fits into the preview, and how far the newest one is below its middle.
    fn demo_fit(&self) -> (f32, f32) {
        let dials = self.demo_dials();
        let rows = self.demo.as_ref().map_or(1, |demo| demo.strokes.rows(&dials));
        let more = strokes::line(&dials) * (rows - 1) as f32;
        // The panel is a little larger than the keys.
        (dials.part(Dial::Size).min(1.5).min((PREVIEW.h - 12.0) / (more + CAP + 16.0)), more / 2.0)
    }

    /// Goes on to the next key of the preview, and rests after the last one.
    pub fn play_demo(&mut self) {
        let next = self.demo.as_mut().and_then(|demo| demo.script.pop());
        match next {
            Some((key, down, wait)) => {
                self.demo_key(key, down);
                unsafe { SetTimer(self.window, DEMO_TIMER, wait, None) };
            }
            None => _ = unsafe { KillTimer(self.window, DEMO_TIMER) },
        }
    }

    /// Presses or releases a key in the preview.
    fn demo_key(&mut self, key: u16, down: bool) {
        let dials = self.demo_dials();
        let Some(demo) = &mut self.demo else { return };
        if self.tab == POINTER {
            demo.down = down && key >= MOUSE;
            if demo.down && dials.on(Dial::Ripple) {
                demo.look.get_mut().click(false);
            }
        } else if down {
            demo.strokes.press(stroke(key, demo.strokes.is_shifted()), &dials, Instant::now());
        } else {
            demo.strokes.release(key, Instant::now());
        }
        let _ = self.frames.send(());
    }

    /// What is typed in this window tries the preview out.
    pub fn try_key(&mut self, key: u16, down: bool) {
        if self.tab == STROKES && self.demo.is_some() && (self.in_front || !down) {
            // A key that comes up may belong to another window, and does not end the preview.
            if let Some(demo) = self.demo.as_mut().filter(|_| down) {
                demo.script.clear();
            }
            self.demo_key(key, down);
        }
    }

    // The real screen

    /// The screen that shows the keys, and its scale.
    fn stage_screen(&self) -> (RECT, f32) {
        let list = screens();
        let mut at = POINT::default();
        let _ = unsafe { GetCursorPos(&mut at) };
        let under = |(area, _): &&(RECT, f32)| at.x >= area.left && at.x < area.right && at.y >= area.top && at.y < area.bottom;
        let chosen = (self.dials().get(Dial::Screen) as usize).checked_sub(1).and_then(|n| list.get(n));
        let screen = chosen.or_else(|| list.iter().find(under)).or(list.first());
        screen.copied().unwrap_or((RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, 1.0))
    }

    /// Goes on to the next screen, and after the last one back to the screen with the mouse.
    pub fn next_screen(&mut self) {
        let next = (self.dials().get(Dial::Screen) + 1) % (screens().len() as u32 + 1);
        self.set_dial(Dial::Screen, next);
    }

    /// Shows a key, or a mouse button, that went down or came up.
    pub fn stroke(&mut self, key: u16, down: bool) {
        if !self.dials().on(Dial::Shown) {
            return;
        }
        if down && (front::in_password() || front::is_sign_in(&self.front)) {
            // Not even what came before the password stays.
            if let Some(overlay) = &mut self.overlay {
                overlay.strokes.clear();
            }
        } else if down {
            let Some(overlay) = self.overlay() else { return };
            let shift = overlay.strokes.is_shifted();
            let stroke = stroke(key, shift);
            let dials = &self.settings.dials;
            let Some(overlay) = &mut self.overlay else { return };
            // The first key waits for its window, and only then its time begins.
            let now = Instant::now();
            overlay.strokes.press(stroke, dials, now);
            if key >= MOUSE + 5 {
                // A step of the wheel has no end.
                overlay.strokes.release(key, now);
            }
        } else if let Some(overlay) = &mut self.overlay {
            overlay.strokes.release(key, Instant::now());
        }
        let _ = self.frames.send(());
    }

    /// Brings the window for the keys to the chosen screen.
    fn overlay(&mut self) -> Option<&mut Overlay> {
        let screen = self.stage_screen();
        if self.overlay.is_none() {
            let strokes = Strokes::new().ok()?;
            let layer = Layer::new(&strokes.tools).ok()?;
            self.overlay = Some(Overlay { strokes, layer, screen, at: None });
        }
        let scale = self.stage_scale(screen.1);
        let overlay = self.overlay.as_mut()?;
        overlay.screen = screen;
        overlay.strokes.room = ((screen.0.right - screen.0.left) as f32 - EDGE * 2.0 * screen.1) / scale;
        Some(overlay)
    }

    fn stage_scale(&self, screen: f32) -> f32 {
        screen * self.dials().part(Dial::Size)
    }

    /// Shows a sample at the chosen place, so that it can be judged on the real screen.
    fn show_place(&mut self) {
        let dials = self.settings.dials.clone();
        if let Some(overlay) = self.overlay() {
            let now = Instant::now();
            if overlay.strokes.touch(now) {
                return;
            }
            let mut showing = dials.clone();
            showing.set(Dial::Only, 0);
            for (name, down) in [(keys::LEAD.0, true), ("k", true), ("k", false), (keys::LEAD.0, false)] {
                let key = keys::scan(name);
                if down {
                    overlay.strokes.show_again(strokes::sample(key, if name == "k" { "K" } else { keys::LEAD.1 }), &showing, now);
                } else {
                    overlay.strokes.release(key, now);
                }
            }
        }
    }

    /// Draws the next frame of everything on the stage, and of the preview.
    pub fn stage_frame(&mut self) {
        let (now, still) = (Instant::now(), self.motion.borrow().off);
        // Fast screens show every second frame, which is still smooth and half the work.
        if now.duration_since(self.staged) < FASTEST {
            let _ = self.frames.send(());
            return;
        }
        let before = std::mem::replace(&mut self.staged, now);
        let dials = self.settings.dials.clone();
        let mut moving = false;
        // A new size or place glides, however the mouse jumps.
        let near = if still { 1.0 } else { 1.0 - (-now.duration_since(before).as_secs_f32().min(0.034) * 22.0).exp() };
        let glide = |value: &mut f32, to: f32, close: f32| {
            *value = if (to - *value).abs() < close { to } else { *value + (to - *value) * near };
            *value != to
        };
        if let Some(mut overlay) = self.overlay.take() {
            moving |= overlay.strokes.step(&dials, now, still);
            if let Some(area) = overlay.strokes.bounds(&dials) {
                let (screen, dpi) = overlay.screen;
                let (scale, edge) = (self.stage_scale(dpi), EDGE * dpi);
                let share = |dial| dials.get(dial) as f32 / 1000.0;
                let point = (
                    screen.left as f32 + edge + ((screen.right - screen.left) as f32 - edge * 2.0) * share(Dial::X),
                    screen.top as f32 + edge + ((screen.bottom - screen.top) as f32 - edge * 2.0) * share(Dial::Y),
                );
                let at = overlay.at.get_or_insert([point.0, point.1, scale]);
                moving |= glide(&mut at[0], point.0, 0.3) | glide(&mut at[1], point.1, 0.3) | glide(&mut at[2], scale, 0.002);
                let (point, scale) = ((at[0], at[1]), at[2]);
                let (left, top) = ((point.0 + area.x * scale).floor(), (point.1 + area.y * scale).floor());
                let size = ((area.w * scale).ceil() as i32 + 1, (area.h * scale).ceil() as i32 + 1);
                let (strokes, colors) = (&overlay.strokes, self.palette());
                // A failure leaves the last picture, and the next frame tries again.
                let _ = overlay.layer.paint(&strokes.tools, (left as i32, top as i32), size, dials.part(Dial::Strength), |pen| {
                    pen.zoomed(point.0 - left, point.1 - top, scale, || strokes.draw(pen, &dials, &colors));
                });
            } else {
                overlay.layer.hide();
                overlay.at = None;
            }
            unsafe {
                match overlay.strokes.rest(&dials, now).filter(|_| !moving) {
                    Some(rest) => _ = SetTimer(self.window, STAGE_TIMER, rest, None),
                    None => _ = KillTimer(self.window, STAGE_TIMER),
                }
            }
            // The window goes once keys are off and the last one has left.
            self.overlay = (dials.on(Dial::Shown) || !overlay.strokes.is_empty()).then_some(overlay);
        }
        if let Some(pointer) = &mut self.pointer {
            let mut at = POINT::default();
            let _ = unsafe { GetCursorPos(&mut at) };
            let inside = |area: &RECT| at.x >= area.left && at.x < area.right && at.y >= area.top && at.y < area.bottom;
            let scale = screens().into_iter().find(|(area, _)| inside(area)).map_or(1.0, |(_, scale)| scale);
            moving |= pointer.frame(&dials, scale, still);
        }
        let (demo_dials, (demo_scale, drop)) = (self.demo_dials(), self.demo_fit());
        if let Some(demo) = &mut self.demo {
            demo.strokes.room = (PREVIEW.w - 40.0) / demo_scale;
            let resized = glide(&mut demo.scale, demo_scale, 0.002) | glide(&mut demo.drop, drop, 0.2);
            let passed = now.duration_since(std::mem::replace(&mut demo.last, now)).as_secs_f32().min(0.034);
            let changed = if self.tab == STROKES {
                demo.strokes.step(&demo_dials, now, still) || resized
            } else {
                demo.look.get_mut().step(passed, demo.down, &demo_dials, still)
            };
            if changed {
                self.redraw(PREVIEW);
            }
            moving |= changed;
        }
        if moving {
            let _ = self.frames.send(());
        }
    }

    pub fn raise_stage(&self) {
        self.overlay.iter().for_each(|overlay| overlay.layer.raise());
        self.pointer.iter().for_each(Pointer::raise);
    }
}

/// A small picture of the part that a color belongs to. Each has a shape of its own, in the user's colors.
fn draw_paint(pen: &Pen, theme: &Theme, look: &Colors, paint: usize, face: Rect, hover: f32) {
    let (x, y) = (face.x + face.w / 2.0, face.y + face.h / 2.0);
    // The rest of a key is only hinted at, so that its colored part stands out.
    let cap = |area: Rect, down: f32, color: u32| {
        pen.fill(area.inset(0.0, 4.0, 0.0, -4.0), 5.0, Fill::Color(mix(color, BLACK, 110)));
        let top = area.inset(0.0, down, 0.0, -down);
        pen.fill(top, 5.0, Fill::Color(color));
        pen.outline(top, 5.0, theme.box_edge, 1.0);
        top
    };
    let word = |text: &str, area: Rect, size: f32, color| pen.text(text, area.inset(-6.0, -4.0, -6.0, -3.0), size, 600, Align::Center, color);
    match paint {
        0 => word("K", cap(rect(x - 13.0, y - 14.0, 26.0, 23.0), hover * 3.0, look.key), 13.0, look.ink),
        1 => word(CORNER, cap(rect(x - 23.0, y - 14.0, 46.0, 23.0), hover * 3.0, look.modifier), 12.5, look.modifier_ink),
        // Close to the words, as if through a lens, with the line that marks the color of text everywhere.
        2 | 3 => {
            let (text, size, wide, back, ink) = if paint == 2 { ("K", 21.0, 18.0, look.key, look.ink) } else { (CORNER, 18.0, 36.0, look.modifier, look.modifier_ink) };
            pen.fill(face, 9.0, Fill::Color(back));
            word(text, rect(face.x, face.y + 2.0, face.w, 25.0), size, ink);
            let wide = wide + hover * 14.0;
            pen.fill(rect(x - wide / 2.0, face.y + 30.0, wide, 3.0), 1.5, Fill::Color(ink));
        }
        // A key from the front, with a large side.
        4 => pen.shifted(x - 24.0, y - 14.0, || {
            pen.path("M8,0 H40 L48,11 H0 Z", (0.0, 3.0 * hover), (48.0, 11.0), Fill::Color(mix(look.key, theme.panel, 110)));
            pen.path("M0,12 H48 V24 Q48,28 44,28 H4 Q0,28 0,24 Z", (0.0, 3.0 * hover), (48.0, 28.0), Fill::Color(look.edge));
            pen.line("M0,12 H48 V24 Q48,28 44,28 H4 Q0,28 0,24 Z", (0.0, 3.0 * hover), 1.0, theme.box_edge, 1.0);
        }),
        // An arrow pushes the key down.
        PRESSED => {
            pen.line("M5,0 V8 M1,4.5 L5,8.5 9,4.5", (x - 5.0, y - 16.0 + 2.5 * hover), 1.0, theme.ink, 1.7);
            word("K", cap(rect(x - 14.0, y - 5.0, 28.0, 17.0), 1.0 + hover * 3.0, look.accent), 12.0, on(look.accent));
        }
        _ => {
            let area = rect(x - 29.0, y - 13.0, 58.0, 26.0).inset(-2.0 * hover, -1.5 * hover, -2.0 * hover, -1.5 * hover);
            pen.fill(area, 7.0, Fill::Color(look.behind));
            pen.outline(area, 7.0, theme.box_edge, 1.0);
            for (left, wide, color) in [(-22.0, 25.0, look.modifier), (7.0, 15.0, look.key)] {
                pen.fill(rect(x + left, y - 7.0, wide, 14.0), 3.5, Fill::Color(mix(color, look.behind, 110)));
            }
        }
    }
}

fn palette_name(palette: u32) -> &'static str {
    match palette as usize {
        0 => "App",
        n if n <= WORN => THEMES[n - 1].0,
        n if palette < CUSTOM => PAIRS[n - 1 - WORN].0,
        _ => "Yours",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_palette_can_be_read() {
        let light = |color: u32| -> f32 {
            let part = |shift: u32| ((color >> shift & 0xff) as f32 / 255.0).powf(2.2);
            0.2126 * part(24) + 0.7152 * part(16) + 0.0722 * part(8)
        };
        let contrast = |a: u32, b: u32| (light(a).max(light(b)) + 0.05) / (light(a).min(light(b)) + 0.05);
        let dials = Dials::load(|_| None);
        for palette in 0..=CUSTOM {
            let look = colors(&dials, palette, &THEMES[1].1);
            for (ink, back) in [(look.ink, look.key), (look.modifier_ink, look.modifier), (on(look.accent), look.accent)] {
                assert!(contrast(ink, back) >= 3.6, "{}: {ink:x} on {back:x} is {}", palette_name(palette), contrast(ink, back));
            }
        }
    }
}
