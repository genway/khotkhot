//! The looks of the page of keys, and its keyboards. The title and the controls below are the same in all of them.

use super::*;
use crate::draw::{Face, has_new_pictures};
use std::hash::{DefaultHasher, Hash, Hasher};

pub const LOOKS: [&str; 3] = ["Classic", "Switches", "Studio"];
const STUDIO: usize = 2;

pub const KEYBOARDS: [&str; 4] = ["Classic", "Console", "Booth", "Stage"];
const BOOTH: usize = 2;

/// The sizes of the window that have a button, in percent.
pub const SIZES: [(&str, u32); 3] = [("Small", 100), ("Medium", 120), ("Large", 140)];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Caps {
    /// Tall caps on a tilted board.
    Carved,
    /// Low caps that sink.
    Raised,
    /// Tiles that light up.
    Flat,
}

/// Where the keys are. `w` is that of the front row, with one gap after the last key.
pub struct Board {
    x: f32,
    y: f32,
    w: f32,
    step: f32,
    tall: f32,
    gap: f32,
    /// How much further in each row begins than the one before it.
    lean: f32,
    pub caps: Caps,
}

/// The keyboards without anything above them, and then below the pictures. All are as wide as the title and the controls.
const BOARDS: [Board; 2 * KEYBOARDS.len()] = [
    Board { x: 51.0, y: 111.0, w: 680.0, step: 42.0, tall: 40.0, gap: 2.0, lean: 1.6, caps: Caps::Carved },
    Board { x: 40.0, y: 94.0, w: 702.0, step: 52.0, tall: 50.0, gap: 2.0, lean: 0.0, caps: Caps::Raised },
    Board { x: 40.0, y: 94.0, w: 702.0, step: 52.0, tall: 50.0, gap: 2.0, lean: 0.0, caps: Caps::Raised },
    Board { x: 30.0, y: 86.0, w: 723.0, step: 55.0, tall: 52.0, gap: 3.0, lean: 0.0, caps: Caps::Flat },
    Board { x: 51.0, y: 216.0, w: 680.0, step: 34.0, tall: 32.0, gap: 2.0, lean: 1.6, caps: Caps::Carved },
    Board { x: 40.0, y: 212.0, w: 702.0, step: 40.0, tall: 38.0, gap: 2.0, lean: 0.0, caps: Caps::Raised },
    Board { x: 40.0, y: 212.0, w: 702.0, step: 40.0, tall: 38.0, gap: 2.0, lean: 0.0, caps: Caps::Raised },
    Board { x: 30.0, y: 203.0, w: 723.0, step: 43.0, tall: 40.0, gap: 3.0, lean: 0.0, caps: Caps::Flat },
];

/// The bottom edge of the pictures and the knob. What they are is written below it.
const SHELF: f32 = 164.0;
/// The knob for the volume, as tall as the pictures beside it.
const KNOB: Rect = rect(662.0, 80.0, 88.0, 88.0);

/// A picture of a sound: its width, how far it is from the middle one, and its strength.
type Slot = (f32, f32, f32);

/// The pictures beside each other, from the middle to the side: the middle one's place and bottom edge, then the slots. The last is out of sight.
fn slots(look: usize) -> Option<((f32, f32), &'static [Slot])> {
    match look {
        0 => None,
        STUDIO => Some(((336.0, SHELF), &[(76.0, 0.0, 1.0), (62.0, 126.0, 0.85), (50.0, 240.0, 0.6), (30.0, 300.0, 0.0)])),
        _ => Some(((390.0, SHELF), &[(76.0, 0.0, 1.0), (62.0, 146.0, 0.85), (50.0, 280.0, 0.6), (30.0, 340.0, 0.0)])),
    }
}

/// The slot at a place between two of them.
fn slot(list: &[Slot], at: f32) -> Slot {
    let far = at.abs().min(list.len() as f32 - 1.0);
    let (a, b) = (list[far as usize], list[(far as usize + 1).min(list.len() - 1)]);
    let mix = |a: f32, b: f32| a + (b - a) * far.fract();
    (mix(a.0, b.0), mix(a.1, b.1) * at.signum(), mix(a.2, b.2))
}

fn picture_area((x, bottom): (f32, f32), (width, away, _): Slot) -> Rect {
    rect(x + away - width / 2.0, bottom - width * 1.02, width, width * 1.02)
}

pub(super) struct BoardKey {
    pub name: &'static str,
    pub scan: u16,
    pub area: Rect,
}

/// The keys of one of `BOARDS`.
pub(super) fn board_keys(board: usize) -> &'static [BoardKey] {
    static KEYS: OnceLock<Vec<Vec<BoardKey>>> = OnceLock::new();
    // The keys fill every row, without gaps.
    const ROWS: [&str; 6] = [
        "esc f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12",
        "` 1 2 3 4 5 6 7 8 9 0 - = backspace:2.5",
        "tab:1.5 q w e r t y u i o p [ ] \\:2",
        "capsLock:1.75 a s d f g h j k l ; ' enter:2.75",
        "shiftLeft:2.25 z x c v b n m , . / shiftRight:1.25 arrUp:2",
        if keys::MAC {
            "fn ctrlLeft:1.1 optionLeft:1.1 command:1.35 space:5.25 commandRight:1.35 optionRight:1.1 arrLeft arrDown arrRight"
        } else {
            "ctrlLeft:1.25 command:1.25 optionLeft:1.25 space:5.75 optionRight fn ctrlRight arrLeft arrDown arrRight"
        },
    ];
    let lay = |board: &Board| {
        let mut list = Vec::new();
        for (r, row) in ROWS.iter().enumerate() {
            // Rows widen toward the front, like the website's tilted board.
            let inside = (5 - r) as f32 * board.lean;
            let mut x = board.x + inside;
            let sizes = row.split(' ').map(|entry| entry.split_once(':').map_or((entry, 1.0), |(name, units)| (name, units.parse().unwrap())));
            let unit = (board.w - 2.0 * inside) / sizes.clone().map(|(_, units)| units).sum::<f32>();
            for (name, units) in sizes {
                let area = rect(x, board.y + r as f32 * board.step, unit * units - board.gap, board.tall);
                list.push(BoardKey { name, scan: keys::scan(name), area });
                x += unit * units;
            }
        }
        list
    };
    &KEYS.get_or_init(|| BOARDS.iter().map(lay).collect())[board]
}

pub fn key_area(board: usize, scan: u16) -> Option<Rect> {
    board_keys(board).iter().find(|key| key.scan == scan).map(|key| key.area)
}

/// What to redraw for a key. It leaves out most of the margin that `redraw` adds, and so the keys around it. Light falls on those.
pub fn key_change(board: usize, area: Rect) -> Rect {
    if BOARDS[board].caps == Caps::Flat { area } else { area.inset(6.0, 6.0, 6.0, 6.0) }
}

/// The colors that names of switches tell, and some that fit.
const TONES: [(&str, u32); 27] = [
    ("navy", 0x2c4a94ff),
    ("blue", 0x2f6bd0ff),
    ("turquoise", 0x2fb0acff),
    ("teal", 0x2fb0acff),
    ("red", 0xc8352eff),
    ("brown", 0x7a5139ff),
    ("yellow", 0xe6b422ff),
    ("green", 0x3f9a5aff),
    ("pink", 0xe58aa8ff),
    ("alpaca", 0xe99ab2ff),
    ("purple", 0x7d55c7ff),
    ("lavender", 0xa78bdcff),
    ("orange", 0xee7d26ff),
    ("panda", 0xe0803aff),
    ("cream", 0xecdcb8ff),
    ("white", 0xeef0f2ff),
    ("silver", 0xb4bac2ff),
    ("gold", 0xd9a93aff),
    ("grey", 0x8b9198ff),
    ("gray", 0x8b9198ff),
    ("mint", 0x8fd6b4ff),
    ("jade", 0x3f9a7aff),
    ("coral", 0xf0745eff),
    ("lime", 0x9bc53dff),
    ("ruby", 0xb3203cff),
    ("clear", 0xd8e2eaff),
    ("black", 0x3b4048ff),
];

/// The color of a sound's picture. Names without one still get a color of their own.
fn tone(name: &str) -> u32 {
    let name = name.to_lowercase();
    let known = TONES.iter().find(|(word, _)| name.split(|c: char| !c.is_alphanumeric()).any(|part| part.starts_with(word)));
    known.map_or_else(|| TONES[name.bytes().fold(7usize, |sum, byte| sum * 31 % 9973 + byte as usize) % 17].1, |(_, color)| *color)
}

/// What sounds are about, by the words in their names. A second picture is for systems without the first. The first match counts.
#[rustfmt::skip]
const SUBJECTS: &[(&str, &str, &str)] = &[
    // Longer names, before a word of theirs that means something else alone.
    ("typewriter bell", "🔔", ""), ("typewriter", "", ""), ("finger snap", "🫰", "👌"), ("finger slap", "✋", ""), ("bubble", "🫧", "🎈"), ("mouth pop", "👄", ""),
    ("animal farm", "🐾", ""), ("music box", "🎼", ""), ("toy piano", "🎹", ""), ("wood block", "🪵", "🌳"), ("glass marble", "🔮", ""), ("folk drum", "🪘", "🥁"),
    ("air horn", "📢", ""), ("clown", "🤡", ""), ("party", "🥳", ""), ("water drop", "💧", ""), ("record", "💿", ""), ("retro game", "👾", ""), ("slide whistle", "📯", ""),
    ("squeaky toy", "🧸", ""), ("tongue", "👅", ""), ("level up", "🏆", ""), ("metal pipe", "🔧", ""), ("wrong", "❌", ""), ("pew", "🛸", ""), ("arcade", "🕹\u{fe0f}", ""),
    ("camera latch", "📷", ""), ("game", "🎮", ""), ("handheld", "🎮", ""), ("gx boy", "🎮", ""), ("grand piano", "🎹", ""), ("spaced", "🚀", ""), ("cyberdeck", "🤖", ""),
    // Animals.
    ("bird", "🐦", ""), ("cat", "🐱", ""), ("chicken", "🐔", ""), ("cow", "🐮", ""), ("duck", "🦆", ""), ("quack", "🦆", ""), ("frog", "🐸", ""), ("monkey", "🐵", ""),
    ("pig", "🐷", ""), ("puppy", "🐶", ""), ("dog", "🐶", ""), ("sheep", "🐑", ""), ("horse", "🐴", ""), ("lion", "🦁", ""), ("goat", "🐐", ""), ("bee", "🐝", ""),
    // Music.
    ("bongo", "🪘", "🥁"), ("drum", "🥁", ""), ("piano", "🎹", ""), ("synth", "🎛\u{fe0f}", ""), ("guitar", "🎸", ""), ("nylon", "🎸", ""), ("pizzicato", "🎻", ""), ("violin", "🎻", ""),
    ("kalimba", "🎶", ""), ("tonal", "🎵", ""), ("mallet", "🔨", ""), ("bell", "🔔", ""), ("horn", "📯", ""), ("chiptune", "👾", ""), ("music", "🎵", ""), ("song", "🎵", ""),
    // People.
    ("fart", "💨", ""), ("পাদ", "💨", ""), ("slap", "✋", ""), ("snap", "🫰", "👌"), ("clap", "👏", ""), ("punch", "👊", ""), ("bruh", "😑", ""), ("burp", "🥤", ""), ("gasp", "😱", ""),
    ("hey", "👋", ""), ("hiccup", "🥴", ""), ("huh", "🤔", ""), ("kiss", "💋", ""), ("nope", "🙅", ""), ("oof", "🤕", ""), ("sneeze", "🤧", ""), ("uh-oh", "😬", ""), ("wow", "😮", ""),
    ("yay", "🙌", ""), ("ta-da", "🎉", ""), ("scream", "😱", ""), ("laugh", "😂", ""), ("meme", "😂", ""), ("joy", "😄", ""), ("silent", "🤫", ""),
    // Things.
    ("boing", "🏀", ""), ("bonk", "🏏", ""), ("camera", "📸", ""), ("cha-ching", "💰", ""), ("coin", "🪙", "💰"), ("crunch", "🍪", ""), ("ding", "🛎\u{fe0f}", ""), ("boom", "💥", ""),
    ("jump", "🍄", ""), ("squish", "🧽", ""), ("zap", "⚡", ""), ("laser", "🔦", ""), ("shotgun", "🔫", ""), ("gun", "🔫", ""), ("sci-fi", "👽", ""), ("droplet", "💧", ""), ("rain", "🌧\u{fe0f}", ""),
    ("hitmarker", "🎯", ""), ("osu", "⭕", ""), ("pop", "🎈", ""), ("click", "👆", ""), ("mouse", "🖱\u{fe0f}", ""), ("ergo", "🖲\u{fe0f}", ""), ("microscope", "🔬", ""),
    ("treadmill", "👟", ""), ("remote", "📺", ""), ("lamp", "💡", ""), ("lock", "🔒", ""), ("dice", "🎲", ""), ("radio", "📻", ""), ("beep", "📟", ""), ("phone", "📱", ""),
    ("macbook", "💻", ""), ("laptop", "💻", ""), ("commodore", "🖥\u{fe0f}", ""), ("electric", "🔌", ""), ("old pc", "🖥\u{fe0f}", ""), ("pudding", "🍮", ""), ("marshmallow", "☁\u{fe0f}", ""), ("velvet", "🧣", ""), ("cozy", "🧸", ""),
];

/// The picture that says what a sound is, unless it is a kind of key.
fn subject(name: &str, kind: usize) -> Option<&'static str> {
    // Switches have names like Panda and Kangaroo.
    if kind < SOFT {
        return None;
    }
    let name = format!(" {}", name.to_lowercase());
    // Whole words, or more than one of the thing.
    let is_word = |word: &str| {
        name.match_indices(word).any(|(at, _)| {
            let after = name[at + word.len()..].trim_start_matches('s');
            name[..at].ends_with([' ', '-', '_', '(']) && !after.starts_with(char::is_alphabetic)
        })
    };
    let (_, new, old) = SUBJECTS.iter().find(|(word, ..)| is_word(word))?;
    let picture = if old.is_empty() || has_new_pictures() { new } else { old };
    (!picture.is_empty()).then_some(*picture)
}

const SOFT: usize = 5;
const RETRO: usize = 6;
const BUTTONS: usize = 7;
const FUN: usize = 8;

/// Words in front of a page.
pub(super) fn draw_note(pen: &Pen, theme: &Theme, y: f32, text: &str) {
    let wide = (pen.measure(text, 13.0, 600) + 36.0).min(720.0);
    let note = rect((WIDTH - wide) / 2.0, y, wide, 36.0);
    pen.fill(note.inset(0.0, 3.0, 0.0, -3.0), 12.0, Fill::Color(0x00000050));
    pen.fill(note, 12.0, Fill::Color(theme.ink));
    pen.text(text, note.inset(10.0, 0.0, 10.0, 1.0), 13.0, 600, Align::Center, theme.paper);
}

/// The picture of a sound.
pub(super) fn draw_sound(pen: &Pen, area: Rect, name: &str, kind: usize, down: f32, dark: bool) {
    let Some(picture) = subject(name, kind) else { return draw_picture(pen, area, kind, tone(name), down, dark) };
    pen.zoomed(area.x, area.y, area.w / 200.0, || {
        pen.path("M20,191 Q20,182 100,182 Q180,182 180,191 Q180,200 100,200 Q20,200 20,191 Z", (0.0, 0.0), (200.0, 204.0), Fill::Color(if dark { 0x00000060 } else { 0x00000026 }));
        // It gives way on the floor.
        pen.zoomed(100.0, 188.0, 1.0 - 0.09 * down, || {
            pen.text_in(Face::Picture, picture, rect(-150.0, -196.0, 300.0, 204.0), 132.0, 400, Align::Center, 0x808080ff);
        });
    });
}

/// Pictures are on a grid of 200 by 204. `down` is 1 while a key is held.
fn draw_picture(pen: &Pen, area: Rect, kind: usize, color: u32, down: f32, dark: bool) {
    let (deep, light) = (mix(color, BLACK, 70), mix(color, WHITE, 90));
    pen.zoomed(area.x, area.y, area.w / 200.0, || {
        let shape = |path: &'static str, y: f32, color: u32| pen.path(path, (0.0, y), (200.0, 204.0), Fill::Color(color));
        shape("M20,191 Q20,182 100,182 Q180,182 180,191 Q180,200 100,200 Q20,200 20,191 Z", 0.0, if dark { 0x00000060 } else { 0x00000026 });
        match kind {
            SOFT => {
                // A cap on its rubber dome.
                shape("M22,160 H178 L186,188 H14 Z", 0.0, 0x20262dff);
                shape("M22,160 H178 L180,167 H20 Z", 0.0, 0x4b5663ff);
                shape("M52,164 Q58,112 82,104 H118 Q142,112 148,164 Z", 0.0, 0x7b858fff);
                shape("M52,164 Q58,112 82,104 H94 Q74,116 70,164 Z", 0.0, 0x99a3adff);
                let y = 22.0 * down;
                shape("M50,40 H150 L176,104 Q178,116 166,116 H34 Q22,116 24,104 Z", y, deep);
                shape("M56,34 H144 Q152,34 154,42 L164,88 Q165,96 156,96 H44 Q35,96 36,88 L46,42 Q48,34 56,34 Z", y, color);
                shape("M62,42 H138 Q144,42 145,48 L146,54 H54 L55,48 Q56,42 62,42 Z", y, light);
            }
            RETRO => {
                // A typewriter, whose carriage moves with the keys.
                let x = -9.0 * down;
                let moved = |path: &'static str, color| pen.path(path, (x, 0.0), (200.0, 204.0), Fill::Color(color));
                moved("M62,8 H138 V84 H62 Z", 0xfffdf8ff);
                moved("M74,24 H126 V28 H74 Z M74,38 H126 V42 H74 Z M74,52 H108 V56 H74 Z", 0xb9b2a6ff);
                moved("M30,66 H170 Q176,66 176,72 V84 Q176,90 170,90 H30 Q24,90 24,84 V72 Q24,66 30,66 Z", 0x2b3037ff);
                moved("M12,70 H24 V86 H12 Z M176,70 H188 V86 H176 Z", 0x8b9198ff);
                shape("M46,88 H154 Q162,88 164,96 L184,166 Q188,186 170,186 H30 Q12,186 16,166 L36,96 Q38,88 46,88 Z", 0.0, deep);
                shape("M46,86 H154 Q162,86 164,94 L182,158 Q186,176 168,176 H32 Q14,176 18,158 L36,94 Q38,86 46,86 Z", 0.0, color);
                shape("M58,94 H142 L146,108 H54 Z", 0.0, 0x20262dff);
                for (row, (y, count)) in [(122.0, 7), (139.0, 8), (156.0, 9)].into_iter().enumerate() {
                    for i in 0..count {
                        let sinks = if row == 1 && i == 4 { 5.0 * down } else { 0.0 };
                        let at = (100.0 + (i as f32 - (count - 1) as f32 / 2.0) * 15.0, y + sinks);
                        pen.dot((at.0, at.1 + 2.0), 5.6, 0x20262dff);
                        pen.dot(at, 5.4, 0xfff6e4ff);
                    }
                }
            }
            BUTTONS => {
                // A button of an arcade.
                shape("M16,150 Q16,112 100,112 Q184,112 184,150 V162 Q184,192 100,192 Q16,192 16,162 Z", 0.0, 0x20262dff);
                shape("M16,150 Q16,112 100,112 Q184,112 184,150 Q184,186 100,186 Q16,186 16,150 Z", 0.0, 0x4b5663ff);
                shape("M40,146 Q40,122 100,122 Q160,122 160,146 Q160,170 100,170 Q40,170 40,146 Z", 0.0, 0x20262dff);
                let y = 26.0 * down;
                pen.clip(rect(0.0, -20.0, 200.0, 186.0), || {
                    shape("M46,84 Q46,56 100,56 Q154,56 154,84 V142 Q154,164 100,164 Q46,164 46,142 Z", y, deep);
                    shape("M46,84 Q46,56 100,56 Q154,56 154,84 Q154,112 100,112 Q46,112 46,84 Z", y, color);
                    shape("M62,78 Q66,64 100,63 Q86,70 82,80 Q70,86 62,78 Z", y, light);
                });
            }
            FUN..MINE => {
                // A note, for what has no picture of its own.
                pen.zoomed(100.0, 188.0, 1.0 - 0.09 * down, || {
                    let shape = |path, x: f32, color| pen.path(path, (x - 100.0, -188.0), (200.0, 204.0), Fill::Color(color));
                    for (x, color) in [(5.0, deep), (0.0, color)] {
                        shape("M70,40 L164,18 V44 L84,63 V150 H70 Z M150,40 H164 V128 H150 Z", x, color);
                        pen.dot((x - 48.0, -36.0), 24.0, color);
                        pen.dot((x + 46.0, -58.0), 24.0, color);
                    }
                });
            }
            MINE => {
                // A tape for the user's own sounds.
                shape("M24,50 H176 Q188,50 188,62 V166 Q188,178 176,178 H24 Q12,178 12,166 V62 Q12,50 24,50 Z", 5.0, 0x171b20ff);
                shape("M24,50 H176 Q188,50 188,62 V166 Q188,178 176,178 H24 Q12,178 12,166 V62 Q12,50 24,50 Z", 0.0, 0x353d47ff);
                shape("M32,62 H168 Q174,62 174,68 V136 H26 V68 Q26,62 32,62 Z", 0.0, color);
                shape("M32,62 H168 Q174,62 174,68 V78 H26 V68 Q26,62 32,62 Z", 0.0, 0xfffaf0ff);
                shape("M56,92 H144 Q156,92 156,106 Q156,120 144,120 H56 Q44,120 44,106 Q44,92 56,92 Z", 0.0, 0x20262dff);
                for x in [64.0, 136.0] {
                    pen.dot((x, 106.0), 11.0 + 2.0 * down, 0xe9ecefff);
                    pen.dot((x, 106.0), 5.0, 0x20262dff);
                }
                shape("M58,178 L66,152 H134 L142,178 Z", 0.0, 0x20262dff);
            }
            _ => {
                // A switch: its pins, the lower half, the edge, the upper half with its opening, and the stem.
                shape("M80,176 H88 V194 H80 Z M114,176 H122 V190 H114 Z", 0.0, 0xc98b45ff);
                shape("M28,118 H172 L164,172 Q163,180 154,180 H46 Q37,180 36,172 Z", 0.0, 0x262d35ff);
                shape("M20,106 H180 V120 H20 Z", 0.0, 0x343d48ff);
                shape("M44,52 H156 L176,106 H24 Z", 0.0, 0x4b5663ff);
                shape("M50,60 H150 L158,82 H42 Z", 0.0, 0x647281ff);
                shape("M64,48 H136 L142,92 H58 Z", 0.0, 0x1b2026ff);
                shape("M46,130 H154 V134 H46 Z", 0.0, 0x46505cff);
                pen.clip(rect(0.0, -20.0, 200.0, 112.0), || {
                    let y = 18.0 * down;
                    shape("M93,4 H107 V28 H93 Z", y, color);
                    shape("M82,10 H118 V20 H82 Z", y, light);
                    shape("M107,20 H118 V26 H107 Z", y, deep);
                    shape("M68,26 H132 V96 H68 Z", y, color);
                    shape("M116,26 H132 V96 H116 Z", y, deep);
                    shape("M68,26 H132 V33 H68 Z", y, light);
                });
            }
        }
    });
}

/// Where each step of the volume is around the knob.
fn around(area: Rect, share: f32, radius: f32) -> (f32, f32) {
    let angle = (share * 270.0 - 135.0).to_radians();
    (area.x + area.w / 2.0 + angle.sin() * radius, area.y + area.h / 2.0 - angle.cos() * radius)
}

impl App {
    /// The look that is drawn now, which can be a small one in the settings.
    fn look(&self) -> usize {
        self.shown.get().map_or(self.settings.look as usize, |(look, _)| look)
    }

    /// The one of `BOARDS` that is drawn now.
    pub fn board(&self) -> usize {
        let keyboard = self.shown.get().map_or(self.settings.keyboard as usize, |(_, keyboard)| keyboard);
        keyboard + if self.look() > 0 { KEYBOARDS.len() } else { 0 }
    }

    /// Takes the place of the slider below.
    pub fn knob(&self, view: View) -> Option<Rect> {
        (view == View::Keys && self.look() == STUDIO).then_some(KNOB)
    }

    /// The volume under a mouse position.
    pub fn volume_at(&self, id: Id, x: f32, y: f32) -> u32 {
        if id != Id::Knob {
            return value_at(VOLUME, 0.0, 200.0, x);
        }
        let (dx, dy) = (x - KNOB.x - KNOB.w / 2.0, KNOB.y + KNOB.h / 2.0 - y);
        let angle = dx.atan2(dy).to_degrees();
        if dx.hypot(dy) < 8.0 {
            return self.settings.volume;
        }
        // Below the knob is no value, so it stays at the end where it is.
        if angle.abs() > 135.0 {
            return if self.settings.volume > 100 { 200 } else { 0 };
        }
        ((angle + 135.0) / 270.0 * 200.0).round() as u32
    }

    /// What moves with every key, beside the key itself.
    pub fn beating(&self) -> impl Iterator<Item = Rect> {
        let lamp = (BOARDS[self.board()].caps == Caps::Carved).then(|| self.lamp());
        lamp.into_iter().chain(slots(self.look()).map(|(middle, list)| picture_area(middle, list[0])))
    }

    /// The light on the edge of the tilted board.
    fn lamp(&self) -> Rect {
        rect(381.0, if self.look() > 0 { 439.0 } else { 384.0 }, 18.0, 10.0)
    }

    /// The sounds beside the chosen one, which can be clicked.
    pub(super) fn neighbors(&self) -> Vec<(usize, Rect)> {
        let Some((middle, list)) = slots(self.look()) else { return Vec::new() };
        let count = self.voices.len() as isize;
        let reach = list.len() as isize - 2;
        let others = (-reach..=reach).filter(|by| *by != 0 && 2 * reach < count);
        others.map(|by| ((self.voice as isize + by).rem_euclid(count) as usize, picture_area(middle, slot(list, by as f32)))).collect()
    }

    /// Slides the pictures to a new sound.
    pub fn turn_to(&mut self, voice: usize) {
        let by = voice as f32 - self.voice as f32;
        // Around the end it is one step.
        let by = if by.abs() > self.voices.len() as f32 / 2.0 { -by.signum() } else { by.clamp(-2.0, 2.0) };
        if by != 0.0 {
            self.motion.get_mut().reset(Part::Turn, Id::Voice.code(), by);
        }
    }

    fn draw_pictures(&self, pen: &Pen, theme: &Theme, area: Rect) {
        let Some((middle, list)) = slots(self.look()) else { return };
        let first = picture_area(middle, list[0]);
        let reach = list.last().map_or(0.0, |slot| slot.1);
        let whole = rect(middle.0 - reach - 20.0, first.y - 4.0, reach * 2.0 + 40.0, first.h + 24.0);
        if !whole.touches(&area) {
            return;
        }
        let late = self.glide(Part::Turn, Id::Voice, 0.0, 320, whole);
        let down = self.ease(Part::Lamp, Id::Voice, !self.pressed.is_empty(), if self.pressed.is_empty() { 140 } else { 45 }, first);
        let count = self.voices.len() as isize;
        let reach = list.len() as isize;
        // The nearer ones are on top.
        let mut order: Vec<isize> = (-reach..=reach).collect();
        order.sort_by(|a, b| (*b as f32 + late).abs().total_cmp(&(*a as f32 + late).abs()));
        for by in order {
            let at = by as f32 + late;
            let here = slot(list, at);
            if here.2 <= 0.01 {
                continue;
            }
            let i = (self.voice as isize + by).rem_euclid(count) as usize;
            let (voice, id) = (&self.voices[i], Id::Row(i));
            let hover = if by == 0 { 0.0 } else { self.ease(Part::Hover, id, self.is_over(id), 120, whole) };
            let lit = here.2 + 0.15 * hover;
            let area = picture_area(middle, here);
            pen.faded(lit.min(1.0), || draw_sound(pen, area, &voice.name, voice.kind, if by == 0 { down } else { 0.0 }, theme.dark));
            // The names say where a click leads, so they stay clear until a picture leaves.
            pen.faded((here.2 * 1.8).min(1.0), || {
                let (weight, ink) = if by == 0 { (600, theme.ink) } else { (400, mix(theme.secondary, theme.ink, (hover * 256.0) as u32)) };
                let wide = if by == 0 { 150.0 } else { 110.0 };
                pen.text(&voice.name, rect(area.x + area.w / 2.0 - wide / 2.0, SHELF + 4.0, wide, 17.0), 11.5, weight, Align::Center, ink);
            });
        }
    }

    fn is_over(&self, id: Id) -> bool {
        self.shown.get().is_none() && self.hover == Some(id)
    }

    /// The page between the title and the controls.
    pub(super) fn draw_front(&self, pen: &Pen, theme: &Theme, items: &[Item], area: Rect) {
        self.draw_pictures(pen, theme, area);
        if let Some(knob) = self.knob(View::Keys).filter(|knob| knob.inset(0.0, 0.0, 0.0, -20.0).touches(&area)) {
            let hover = self.ease(Part::Hover, Id::Knob, self.is_over(Id::Knob), 120, knob);
            pen.zoomed(knob.x, knob.y, knob.w / 146.0, || self.draw_knob(pen, theme, rect(0.0, 0.0, 146.0, 146.0), hover));
            let words = format!("Volume {}%", self.settings.volume);
            pen.text(&words, rect(knob.x - 6.0, SHELF + 4.0, knob.w + 12.0, 17.0), 11.5, 400, Align::Center, theme.secondary);
        }
        self.draw_keyboard(pen, theme, items, area);

        let news = self.news().or_else(|| self.hush().map(str::to_owned));
        if self.look() == 0 {
            let hint = news.unwrap_or_else(|| "Type anywhere to hear it, or tap a key.".into());
            pen.text(&hint, rect(30.0, 430.0, 720.0, 20.0), 13.0, 400, Align::Center, theme.secondary);
        } else if let Some(text) = news {
            // Only what the user has to know comes in front of the keys.
            draw_note(pen, theme, 412.0, &text);
        }
    }

    fn draw_keyboard(&self, pen: &Pen, theme: &Theme, items: &[Item], area: Rect) {
        let which = self.board();
        let board = &BOARDS[which];
        let keys = items.iter().filter(|item| matches!(item.id, Id::Key(_)) && near(item.id, item.area, area));
        if board.caps == Caps::Carved {
            self.draw_case(pen, theme, area);
            return keys.for_each(|item| self.draw_item(pen, theme, item));
        }
        if board.caps == Caps::Raised {
            let case = rect(board.x - 10.0, board.y - 10.0, board.w - board.gap + 20.0, board.step * 6.0 - board.gap + 20.0);
            pen.fill(case.inset(0.0, 1.0, 0.0, -1.0), 13.0, Fill::Color(theme.glint));
            pen.fill(case, 13.0, if which % KEYBOARDS.len() == BOOTH { Fill::Down(theme.case, 0.0) } else { Fill::Color(theme.key_well) });
        }
        let mut lit = Vec::new();
        for item in keys {
            let Id::Key(scan) = item.id else { continue };
            let change = key_change(which, item.area);
            let down = self.pressed.contains(&scan);
            let travel = self.ease(Part::Travel, item.id, down, if down { 45 } else { 130 }, change);
            let hover = self.ease(Part::Hover, item.id, self.is_over(item.id), 120, change);
            // What glows is on top of the keys around it.
            if board.caps == Caps::Flat && travel > 0.0 {
                lit.push((item, travel, hover));
            } else {
                draw_cap(pen, theme, board.caps, item, travel, hover);
            }
        }
        lit.into_iter().for_each(|(item, travel, hover)| draw_cap(pen, theme, board.caps, item, travel, hover));
    }

    /// The tilted board that the tall caps stand on.
    fn draw_case(&self, pen: &Pen, theme: &Theme, area: Rect) {
        const CASE: [&str; 2] = [
            "M35,0 L685,0 Q708,0 709.5,24 L719,268 Q720,294 696,294 L24,294 Q0,294 1,268 L10.5,24 Q12,0 35,0 Z",
            "M35,0 L685,0 Q708,0 709.5,24 L719,216 Q720,242 696,242 L24,242 Q0,242 1,216 L10.5,24 Q12,0 35,0 Z",
        ];
        const WELL: [&str; 2] = [
            "M37,12 L683,12 Q697,12 697.5,26 L704.5,262 Q705,276 691,276 L29,276 Q15,276 15.5,262 L22.5,26 Q23,12 37,12 Z",
            "M37,12 L683,12 Q697,12 697.5,26 L704.5,210 Q705,224 691,224 L29,224 Q15,224 15.5,210 L22.5,26 Q23,12 37,12 Z",
        ];
        let low = (self.look() > 0) as usize;
        let (x, y, size) = (30.0, [93.0, 200.0][low], (720.0, [294.0, 242.0][low]));
        let (case, well) = (CASE[low], WELL[low]);
        // The soft shadow is outside the keys, so a moving key skips it.
        if area.h > 70.0 {
            for step in 1..=12 {
                pen.line(case, (x, y + 20.0), 1.0, 0x00000006, step as f32 * 3.0);
            }
        }
        pen.path(case, (x, y + 15.0), size, Fill::Color(theme.base));
        pen.path(case, (x, y + 13.0), size, Fill::Color(theme.wall));
        pen.path(case, (x, y), size, Fill::Down(theme.case, 0.4));
        pen.line(case, (x, y), 1.0, theme.case_rim, 1.0);
        pen.path(well, (x, y), size, Fill::Color(theme.key_well));
        pen.line(well, (x, y), 1.0, theme.well_rim, 1.0);
        let place = self.lamp();
        let lamp = (place.x + 9.0, place.y + 9.0);
        let glow = 0x18 + (self.ease(Part::Lamp, Id::Power, !self.pressed.is_empty(), 160, place) * 48.0) as u32;
        for radius in [5.0, 7.0, 9.0] {
            pen.dot(lamp, radius, 0xff943a00 | glow);
        }
        pen.dot(lamp, 3.5, 0xffad3bff);
        pen.dot(lamp, 1.8, 0xfff8d4ff);
    }

    fn draw_knob(&self, pen: &Pen, theme: &Theme, area: Rect, hover: f32) {
        let share = self.settings.volume as f32 / 200.0;
        for i in 0..=30 {
            let at = i as f32 / 30.0;
            let (radius, color) = if at <= share + 0.001 && share > 0.0 { (2.2, BRIGHT) } else { (1.7, mix(theme.paper, theme.ink, 90)) };
            pen.dot(around(area, at, 66.0), if i % 5 == 0 { radius + 0.9 } else { radius }, color);
        }
        let (x, y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        pen.dot((x, y + 5.0), 51.0, 0x00000038);
        pen.dot((x, y + 3.0), 50.0, 0x141619ff);
        pen.dot((x, y), 50.0, 0x33373bff);
        pen.dot((x, y), 43.0, 0x5a6066ff);
        pen.dot((x, y), 41.5, mix(0x43484dff, WHITE, (hover * 16.0) as u32));
        // A round line, made of dots.
        for step in 0..=14 {
            pen.dot(around(area, share, 23.0 + step as f32), 2.7, 0xff7a3cff);
        }
    }

    /// A small copy of the page of keys, in one of the looks.
    pub(super) fn draw_look(&self, pen: &Pen, theme: &Theme, look: usize, face: Rect) {
        let whole = rect(0.0, -TOP, WIDTH, HEIGHT + TOP);
        self.draw_small(pen, theme, (look, self.settings.keyboard as usize), face, whole, |pen| {
            self.draw_page(pen, View::Keys, whole);
            self.draw_shared(pen, View::Keys, whole);
            self.draw_frame(pen, theme, whole);
        });
    }

    /// A small copy of one of the keyboards.
    pub(super) fn draw_small_keyboard(&self, pen: &Pen, theme: &Theme, keyboard: usize, face: Rect) {
        let part = rect(20.0, 78.0, 740.0, 740.0 * face.h / face.w);
        self.draw_small(pen, theme, (0, keyboard), face, part, |pen| self.draw_keyboard(pen, theme, &self.items_of(View::Keys), part));
    }

    /// Fills `face` with `part` of the page of keys. That has hundreds of parts, so it is drawn again only when something in it changes.
    fn draw_small(&self, pen: &Pen, theme: &Theme, shown: (usize, usize), face: Rect, part: Rect, draw: impl FnOnce(&Pen)) {
        let mut key = DefaultHasher::new();
        let settings = &self.settings;
        let voice = (self.voice, self.is_favorite(self.voice), self.is_heard(self.voice), self.news(), self.hush());
        let state = (settings.volume, settings.paused, settings.get(Flag::Stereo), self.glass, self.pressed.is_empty());
        (shown, std::ptr::from_ref(theme) as usize, voice, state).hash(&mut key);
        let place = if part.x > 0.0 { LOOKS.len() + shown.1 } else { shown.0 };
        pen.kept(place as u32, key.finish(), face, |pen| {
            let scale = face.w / part.w;
            pen.fill(face, 8.0, Fill::Color(theme.paper));
            self.shown.set(Some(shown));
            pen.clip(face.inset(1.0, 1.0, 1.0, 1.0), || pen.zoomed(face.x - part.x * scale, face.y - part.y * scale, scale, || draw(pen)));
            self.shown.set(None);
        });
    }
}

/// A raised button, and its face.
pub(super) fn draw_button(pen: &Pen, theme: &Theme, area: Rect, hover: f32, down: bool) -> Rect {
    let face = area.inset(0.0, down as u32 as f32, 0.0, if down { 1.0 } else { 2.0 });
    pen.fill(area.inset(0.0, 2.0, 0.0, 0.0), 7.0, Fill::Color(theme.rim));
    pen.fill(area.inset(0.0, 1.0, 0.0, 1.0), 7.0, Fill::Color(theme.lip));
    pen.fill(face, 7.0, Fill::Down(theme.face, 0.0));
    pen.fill(face, 7.0, Fill::Color(0xffffff00 | (hover * 20.0) as u32));
    pen.outline(face, 7.0, mix(theme.edge, theme.hover_edge, (hover * 256.0) as u32), 1.0);
    pen.glint(face.inset(1.0, 1.0, 1.0, 1.0), 6.0, theme.glint);
    face
}

pub(super) fn draw_orange(pen: &Pen, area: Rect, hover: f32, down: bool) -> Rect {
    let face = area.inset(0.0, down as u32 as f32, 0.0, if down { 1.0 } else { 2.0 });
    pen.fill(area.inset(0.0, 2.0, 0.0, 0.0), 7.0, Fill::Color(0xac3908ff));
    pen.fill(face, 7.0, Fill::Down(ORANGE, 0.0));
    pen.fill(face, 7.0, Fill::Color(0xffffff00 | (hover * 24.0) as u32));
    pen.outline(face, 7.0, 0xd5551dff, 1.0);
    pen.glint(face.inset(1.0, 1.0, 1.0, 1.0), 6.0, 0xffffff55);
    face
}

/// The face and the letters of a flat key.
pub(super) const fn tile(theme: &Theme, name: &str) -> (u32, u32) {
    if name.len() > 1 && !matches!(name.as_bytes(), b"space") {
        (mix(theme.paper, theme.ink, 14), theme.secondary)
    } else {
        (mix(theme.paper, theme.ink, if theme.dark { 30 } else { 26 }), theme.ink)
    }
}

fn draw_cap(pen: &Pen, theme: &Theme, caps: Caps, item: &Item, travel: f32, hover: f32) {
    let (name, area) = (item.label.as_str(), item.area);
    let accent = matches!(name, "enter" | "backspace");
    if caps == Caps::Flat {
        let (tile, ink) = if accent { (BRIGHT, ON_ORANGE) } else { tile(theme, name) };
        let part = (travel * 256.0) as u32;
        for ring in 1..=5 {
            let out = ring as f32 * 1.3;
            pen.outline(area.inset(-out, -out, -out, -out), 6.0 + out, theme.ink & 0xffffff00 | (travel * (60.0 - ring as f32 * 10.0)) as u32, 1.4);
        }
        pen.fill(area, 6.0, Fill::Color(mix(mix(tile, theme.ink, (hover * 24.0) as u32), theme.ink, part)));
        pen.glint(area, 6.0, 0xffffff1c);
        return draw_legend(pen, name, area, mix(ink, theme.paper, part), None);
    }
    let cap = if accent {
        &ACCENT_CAP
    } else if name.len() > 1 && name != "space" {
        &theme.modifier
    } else {
        &theme.key
    };
    let color = if accent { BRIGHT } else { cap.top[1].1 };
    pen.fill(area, 6.0, Fill::Color(mix(color, BLACK, 90)));
    let face = area.inset(0.0, 3.0 * travel, 0.0, 4.0 - 3.0 * travel);
    pen.fill(face, 6.0, Fill::Color(mix(color, if theme.dark { WHITE } else { BLACK }, (hover * 14.0 + travel * 20.0) as u32)));
    pen.glint(face, 6.0, if accent { 0xffffff70 } else { theme.key_glint });
    draw_legend(pen, name, face, if accent { ON_ORANGE } else { theme.ink }, Some(theme.home));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_fit_every_board_without_overlap() {
        for board in 0..BOARDS.len() {
            let keys = board_keys(board);
            assert_eq!(keys.len(), 77);
            for (i, a) in keys.iter().enumerate() {
                assert!(a.area.x > 14.0 && a.area.x + a.area.w < WIDTH - 14.0, "{board} {}", a.name);
                assert!(keys[i + 1..].iter().all(|b| !a.area.touches(&b.area)), "{board} {}", a.name);
            }
        }
    }

    #[test]
    fn sounds_have_their_own_pictures() {
        let of = |name| subject(name, FUN);
        assert_eq!([of("Bird"), of("Fart"), of("Frog"), of("Duck"), of("Uh-Oh")].map(Option::unwrap), ["🐦", "💨", "🐸", "🦆", "😬"]);
        assert_ne!(of("Finger Snap"), of("Finger Slap"));
        // Only whole beginnings of words count, and typewriters and switches are drawn.
        assert_eq!((of("Dice Popper"), of("Beep"), of("Bongos")), (Some("🎲"), Some("📟"), of("Bongo")));
        assert_eq!((of("Scatter"), of("Vintage Typewriter"), subject("Glorious Panda", 1)), (None, None, None));
        for voice in crate::pack::voices().iter().filter(|voice| (FUN..MINE).contains(&voice.kind)) {
            assert!(of(&voice.name).is_some(), "{} has no picture", voice.name);
        }
    }

    #[test]
    fn sounds_have_the_colors_of_their_names() {
        assert_eq!([tone("Cherry MX Blue ABS"), tone("Kailh Box Navy"), tone("Gateron Ink Red")], [0x2f6bd0ff, 0x2c4a94ff, 0xc8352eff]);
        assert_eq!(tone("Topre"), tone("Topre"));
        // Halfway between two places.
        assert_eq!(slot(&[(10.0, 0.0, 1.0), (4.0, 20.0, 0.0)], -0.5), (7.0, -10.0, 0.5));
        assert_eq!(slot(&[(10.0, 0.0, 1.0), (4.0, 20.0, 0.0)], 9.0), (4.0, 20.0, 0.0));
    }
}
