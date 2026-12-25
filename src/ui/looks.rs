//! The looks of the page of keys. Each has the same controls and keys, in places and shapes of its own.

use super::*;
use crate::draw::{Face, has_new_pictures};

pub const LOOKS: [&str; 6] = ["Classic", "Console", "Stage", "Switches", "Studio", "Booth"];
const CONSOLE: usize = 1;
const STAGE: usize = 2;
const SWITCHES: usize = 3;
const STUDIO: usize = 4;
const BOOTH: usize = 5;

/// The sizes of the window that have a button, in percent.
pub const SIZES: [(&str, u32); 4] = [("Small", 100), ("Medium", 120), ("Large", 140), ("Largest", 165)];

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

/// Where the controls are.
#[derive(Clone, Copy)]
pub struct Place {
    pub page: Rect,
    pub power: Rect,
    pub logo: Rect,
    pub previous: Rect,
    pub next: Rect,
    pub voice: Rect,
    pub star: Rect,
    pub play: Rect,
    pub volume: Rect,
    /// The words beside the volume.
    percent: Rect,
    pub stereo: Rect,
    /// Goes straight to the favorites. The first look has them one click further.
    pub favorites: Option<Rect>,
}

const BOARDS: [Board; LOOKS.len()] = [
    Board { x: 51.0, y: 111.0, w: 680.0, step: 42.0, tall: 40.0, gap: 2.0, lean: 1.6, caps: Caps::Carved },
    Board { x: 24.0, y: 228.0, w: 734.0, step: 50.0, tall: 48.0, gap: 2.0, lean: 0.0, caps: Caps::Raised },
    Board { x: 24.0, y: 204.0, w: 735.0, step: 55.0, tall: 52.0, gap: 3.0, lean: 0.0, caps: Caps::Flat },
    Board { x: 34.0, y: 234.0, w: 714.0, step: 42.0, tall: 40.0, gap: 2.0, lean: 0.0, caps: Caps::Raised },
    Board { x: 24.0, y: 212.0, w: 735.0, step: 54.0, tall: 51.0, gap: 3.0, lean: 0.0, caps: Caps::Flat },
    Board { x: 24.0, y: 232.0, w: 734.0, step: 49.0, tall: 47.0, gap: 2.0, lean: 0.0, caps: Caps::Raised },
];

const CLASSIC_PLACE: Place = Place {
    page: rect(626.0, 17.0, 38.0, 38.0),
    power: rect(674.0, 18.0, 76.0, 36.0),
    logo: LOGO,
    previous: rect(40.0, 481.0, 42.0, 42.0),
    next: rect(86.0, 481.0, 42.0, 42.0),
    voice: VOICE,
    star: rect(VOICE.x + VOICE.w - 58.0, VOICE.y + 6.0, 28.0, 28.0),
    play: rect(370.0, 481.0, 42.0, 42.0),
    volume: VOLUME,
    percent: rect(634.0, 481.0, 42.0, 42.0),
    stereo: rect(680.0, 490.0, 60.0, 24.0),
    favorites: None,
};

/// The other looks have everything about the app in one tall title bar.
const HEAD: Place = Place { page: rect(578.0, -26.0, 40.0, 40.0), power: rect(628.0, -19.0, 48.0, 26.0), logo: rect(18.0, -29.0, 170.0, 48.0), ..CLASSIC_PLACE };

const PLACES: [Place; LOOKS.len()] = [
    CLASSIC_PLACE,
    Place {
        previous: rect(20.0, 160.0, 48.0, 44.0),
        play: rect(76.0, 160.0, 58.0, 44.0),
        next: rect(142.0, 160.0, 48.0, 44.0),
        star: rect(198.0, 160.0, 48.0, 44.0),
        stereo: rect(254.0, 160.0, 100.0, 44.0),
        favorites: Some(rect(362.0, 160.0, 48.0, 44.0)),
        voice: rect(418.0, 160.0, 142.0, 44.0),
        volume: rect(598.0, 28.0, 146.0, 146.0),
        percent: rect(598.0, 180.0, 146.0, 20.0),
        ..HEAD
    },
    Place {
        star: rect(18.0, 24.0, 40.0, 40.0),
        voice: rect(24.0, 60.0, 566.0, 80.0),
        previous: rect(604.0, 78.0, 44.0, 44.0),
        play: rect(654.0, 78.0, 44.0, 44.0),
        next: rect(704.0, 78.0, 44.0, 44.0),
        volume: rect(58.0, 157.0, 400.0, 24.0),
        percent: rect(466.0, 157.0, 46.0, 24.0),
        favorites: Some(rect(524.0, 151.0, 122.0, 36.0)),
        stereo: rect(656.0, 151.0, 100.0, 36.0),
        ..HEAD
    },
    Place {
        previous: rect(50.0, 84.0, 44.0, 44.0),
        next: rect(686.0, 84.0, 44.0, 44.0),
        voice: rect(212.0, 180.0, 356.0, 42.0),
        star: rect(166.0, 180.0, 42.0, 42.0),
        play: rect(570.0, 180.0, 42.0, 42.0),
        volume: rect(66.0, 507.0, 320.0, 24.0),
        percent: rect(394.0, 507.0, 46.0, 24.0),
        favorites: Some(rect(514.0, 501.0, 122.0, 36.0)),
        stereo: rect(646.0, 501.0, 100.0, 36.0),
        ..HEAD
    },
    Place {
        voice: rect(232.0, 58.0, 350.0, 54.0),
        previous: rect(226.0, 130.0, 44.0, 44.0),
        play: rect(274.0, 130.0, 44.0, 44.0),
        next: rect(322.0, 130.0, 44.0, 44.0),
        star: rect(370.0, 130.0, 44.0, 44.0),
        favorites: Some(rect(418.0, 130.0, 44.0, 44.0)),
        stereo: rect(476.0, 134.0, 100.0, 36.0),
        volume: rect(606.0, 28.0, 146.0, 146.0),
        percent: rect(606.0, 178.0, 146.0, 20.0),
        ..HEAD
    },
    Place {
        previous: rect(20.0, 167.0, 44.0, 44.0),
        play: rect(72.0, 167.0, 44.0, 44.0),
        next: rect(124.0, 167.0, 44.0, 44.0),
        star: rect(176.0, 167.0, 44.0, 44.0),
        volume: rect(264.0, 177.0, 158.0, 24.0),
        percent: rect(428.0, 177.0, 42.0, 24.0),
        stereo: rect(474.0, 167.0, 100.0, 44.0),
        favorites: Some(rect(582.0, 167.0, 44.0, 44.0)),
        voice: rect(634.0, 167.0, 126.0, 44.0),
        ..HEAD
    },
];

/// The dark display of the console and the booth.
const DISPLAYS: [Rect; 2] = [rect(20.0, 30.0, 540.0, 118.0), rect(20.0, 30.0, 740.0, 126.0)];
const GLASS: u32 = 0x211a17ff;
const GLOW: u32 = 0xff8a4fff;
const DIM: u32 = 0xd98a63ff;

/// A picture of a sound: its width, how far it is from the middle one, and its strength.
type Slot = (f32, f32, f32);

/// The pictures beside each other, from the middle to the side: the middle one's place and bottom edge, then the slots. The last is out of sight.
fn slots(look: usize) -> Option<((f32, f32), &'static [Slot])> {
    match look {
        SWITCHES => Some(((390.0, 178.0), &[(144.0, 0.0, 1.0), (92.0, 150.0, 0.85), (62.0, 246.0, 0.55), (34.0, 300.0, 0.0)])),
        STUDIO => Some(((116.0, 184.0), &[(136.0, 0.0, 1.0), (44.0, 80.0, 0.5), (24.0, 96.0, 0.0)])),
        BOOTH => Some(((92.0, 146.0), &[(102.0, 0.0, 1.0), (70.0, 40.0, 0.0)])),
        _ => None,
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

pub(super) fn board_keys(look: usize) -> &'static [BoardKey] {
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
    &KEYS.get_or_init(|| BOARDS.iter().map(lay).collect())[look]
}

pub fn key_area(look: usize, scan: u16) -> Option<Rect> {
    board_keys(look).iter().find(|key| key.scan == scan).map(|key| key.area)
}

/// What to redraw for a key. It leaves out most of the margin that `redraw` adds, and so the keys around it. Light falls on those.
pub fn key_change(look: usize, area: Rect) -> Rect {
    if BOARDS[look].caps == Caps::Flat { area } else { area.inset(6.0, 6.0, 6.0, 6.0) }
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

/// The largest size, up to `most`, at which a name fits.
fn fitting(pen: &Pen, face: Face, text: &str, most: f32, width: f32) -> f32 {
    most * (width / pen.measure_in(face, text, most, 700).max(1.0)).clamp(0.4, 1.0)
}

/// Where each step of the volume is around the knob.
fn around(area: Rect, share: f32, radius: f32) -> (f32, f32) {
    let angle = (share * 270.0 - 135.0).to_radians();
    (area.x + area.w / 2.0 + angle.sin() * radius, area.y + area.h / 2.0 - angle.cos() * radius)
}

impl App {
    /// The look that is drawn now, which can be a small one in the settings.
    pub fn look(&self) -> usize {
        self.shown.get().unwrap_or(self.settings.look as usize)
    }

    /// Only the page of keys has looks.
    pub(super) fn place(&self, view: View) -> Place {
        let mut place = PLACES[if view == View::Keys { self.look() } else { 0 }];
        if view == View::Keys && self.look() == SWITCHES {
            // The star and the sample stay near the name, whose width is a guess here.
            let half = (self.voices[self.voice].name.chars().count() as f32 * 6.8 + 26.0).clamp(80.0, 210.0);
            place.voice = rect(390.0 - half, place.voice.y, half * 2.0, place.voice.h);
            place.star.x = 390.0 - half - 48.0;
            place.play.x = 390.0 + half + 4.0;
        }
        place
    }

    pub fn has_knob(&self) -> bool {
        self.view != View::Settings && self.place(self.view).volume.h > 100.0
    }

    /// The volume and its words. The mouse wheel works all around them.
    pub fn volume_zone(&self) -> Rect {
        let place = self.place(self.view);
        if place.logo == LOGO {
            return VOLUME_ZONE;
        }
        let (a, b) = (place.volume, place.percent);
        rect(a.x - 8.0, a.y - 4.0, (b.x + b.w).max(a.x + a.w) - a.x + 8.0, b.y + b.h - a.y + 8.0)
    }

    /// The volume under a mouse position.
    pub fn volume_at(&self, x: f32, y: f32) -> u32 {
        let area = self.place(self.view).volume;
        if !self.has_knob() {
            return value_at(area, 0.0, 200.0, x);
        }
        let (dx, dy) = (x - area.x - area.w / 2.0, area.y + area.h / 2.0 - y);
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
    pub fn beating(&self) -> Option<Rect> {
        match self.look() {
            0 => Some(LAMP),
            CONSOLE => Some(DISPLAYS[0].inset(12.0, 60.0, 12.0, 8.0)),
            BOOTH => Some(DISPLAYS[1].inset(8.0, 8.0, 8.0, 8.0)),
            look => slots(look).map(|(middle, list)| picture_area(middle, list[0])),
        }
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
        let look = self.look();
        let Some((middle, list)) = slots(look) else { return };
        let first = picture_area(middle, list[0]);
        let reach = list.last().map_or(0.0, |slot| slot.1);
        let whole = rect(middle.0 - reach - 20.0, first.y - 4.0, reach * 2.0 + 40.0, first.h + 8.0);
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
            pen.faded(lit.min(1.0), || draw_sound(pen, picture_area(middle, here), &voice.name, voice.kind, if by == 0 { down } else { 0.0 }, theme.dark || look == BOOTH));
        }
    }

    fn is_over(&self, id: Id) -> bool {
        self.shown.get().is_none() && self.hover == Some(id)
    }

    /// A quiet line of dots that swells where the key is on the keyboard, and settles again.
    fn draw_beat(&self, pen: &Pen, area: Rect, count: usize) {
        let held = !self.pressed.is_empty();
        let lit = self.ease(Part::Lamp, Id::Play, held, if held { 70 } else { 520 }, area.inset(-2.0, -2.0, -2.0, -2.0));
        let step = area.w / count as f32;
        for i in 0..count {
            let far = (i as f32 + 0.5) / count as f32 - self.beat;
            let swell = (-far * far * 90.0).exp() * (0.72 + 0.28 * (far * 60.0).cos()) * lit;
            let height = 3.0 + (area.h - 6.0) * swell;
            let bar = rect(area.x + step * i as f32 + step / 2.0 - 1.5, area.y + (area.h - height) / 2.0, 3.0, height);
            pen.fill(bar, 1.5, Fill::Color(mix(0x7a5340ff, GLOW, (swell * 400.0).min(256.0) as u32)));
        }
    }

    fn draw_display(&self, pen: &Pen, theme: &Theme, look: usize) {
        let area = DISPLAYS[(look == BOOTH) as usize];
        let voice = &self.voices[self.voice];
        let on = !self.settings.paused;
        pen.fill(area.inset(0.0, 1.0, 0.0, -1.0), 9.0, Fill::Color(theme.glint));
        pen.fill(area, 9.0, Fill::Color(GLASS));
        pen.outline(area, 9.0, 0x0a0706ff, 1.0);
        let text = area.inset(if look == BOOTH { 150.0 } else { 18.0 }, 14.0, 18.0, 14.0);
        let name = fitting(pen, Face::Machine, &voice.name, if look == BOOTH { 32.0 } else { 27.0 }, text.w - 96.0);
        let line = |text: &str, area, size, weight, align, ink| pen.text_in(Face::Machine, text, area, size, weight, align, ink);
        line(&voice.name, rect(text.x, text.y, text.w - 90.0, 34.0), name, 700, Align::Left, if on { GLOW } else { 0x9a6a52ff });
        line(KINDS[voice.kind], rect(text.x, text.y, text.w, 34.0), 14.0, 400, Align::Right, DIM);
        let words = if on { format!("{}%", self.settings.volume) } else { "off".into() };
        line(&words, rect(text.x, text.y + text.h - 20.0, text.w, 20.0), 14.0, 400, Align::Right, DIM);
        self.draw_beat(pen, rect(text.x, text.y + 42.0, text.w - 70.0, text.h - 44.0), if look == BOOTH { 72 } else { 58 });
    }

    /// The page of keys in every look but the first.
    pub(super) fn draw_front(&self, pen: &Pen, theme: &Theme, items: &[Item], area: Rect) {
        let (look, place) = (self.look(), self.place(View::Keys));
        let voice = &self.voices[self.voice];
        let board = &BOARDS[look];
        if matches!(look, CONSOLE | BOOTH) && DISPLAYS[(look == BOOTH) as usize].touches(&area) {
            self.draw_display(pen, theme, look);
        }
        self.draw_pictures(pen, theme, area);
        if board.caps == Caps::Raised {
            let case = rect(board.x - 10.0, board.y - 10.0, board.w - board.gap + 20.0, board.step * 6.0 - board.gap + 20.0);
            pen.fill(case.inset(0.0, 1.0, 0.0, -1.0), 13.0, Fill::Color(theme.glint));
            pen.fill(case, 13.0, if look == SWITCHES { Fill::Down(theme.case, 0.0) } else { Fill::Color(theme.key_well) });
        }
        let small = |text: &str, area, align, ink| pen.text(text, area, 13.0, 400, align, ink);
        match look {
            STAGE => small(KINDS[voice.kind], rect(60.0, 24.0, 300.0, 40.0), Align::Left, theme.secondary),
            STUDIO => small(KINDS[voice.kind], rect(234.0, 38.0, 300.0, 22.0), Align::Left, theme.secondary),
            _ => {}
        }
        if self.volume_zone().touches(&area) {
            let knob = place.volume.h > 100.0;
            let words = if knob { format!("Volume {}%", self.settings.volume) } else { format!("{}%", self.settings.volume) };
            small(&words, place.percent, if knob { Align::Center } else { Align::Left }, theme.secondary);
            if !knob {
                pen.line(TABS[0].1, (place.volume.x - 28.0, place.volume.y + 2.0), 1.0, theme.secondary, 1.5);
            }
        }
        self.draw_title(pen, theme, View::Keys);

        let shown = || items.iter().filter(|item| near(item.id, item.area, area));
        shown().filter(|item| !matches!(item.id, Id::Key(_) | Id::Row(_) | Id::Minimize | Id::Close)).for_each(|item| self.draw_control(pen, theme, look, item));
        let mut lit = Vec::new();
        for item in shown() {
            let Id::Key(scan) = item.id else { continue };
            let change = key_change(look, item.area);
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
        // Only what the user has to know comes in front of the keys.
        if let Some(text) = self.news().or_else(|| self.hush().map(str::to_owned)) {
            draw_note(pen, theme, 496.0, &text);
        }
    }

    fn draw_control(&self, pen: &Pen, theme: &Theme, look: usize, item: &Item) {
        let area = item.area;
        let down = self.active == Some(item.id) && self.is_over(item.id);
        let hover = self.ease(Part::Hover, item.id, self.is_over(item.id), 120, area);
        let ink = mix(theme.secondary, theme.ink, 128 + (hover * 128.0) as u32);
        // Machines have raised buttons, and the other looks bare signs.
        let raised = matches!(look, CONSOLE | BOOTH);
        let middle = |face: Rect| (face.x + face.w / 2.0, face.y + face.h / 2.0);
        let bare = |face: Rect, still: u32| {
            let radius = face.w.min(face.h) / 2.0;
            pen.fill(face, radius, Fill::Color(mix(theme.paper, theme.ink, still + (hover * 24.0) as u32) & if still == 0 { 0xffffff00 | (hover * 255.0) as u32 } else { u32::MAX }));
            face
        };
        match item.id {
            Id::Power => {
                let Kind::Switch(on) = item.kind else { return };
                draw_switch(pen, theme, area, self.ease(Part::Travel, item.id, on, 170, area), false);
            }
            Id::Page => {
                let (x, y) = middle(bare(area, 0));
                pen.line("M2,6H9M15,6H18M12,3V9M2,14H5M11,14H18M8,11V17", (x - 9.0, y - 9.0), 0.9, ink, 1.6);
            }
            Id::Previous | Id::Next => {
                let face = if raised { draw_button(pen, theme, area, hover, down) } else { bare(area, 0) };
                let (x, y) = middle(face);
                let icon = if item.id == Id::Previous { "M12.5,4.5 L7,10 12.5,15.5" } else { "M7.5,4.5 L13,10 7.5,15.5" };
                pen.line(icon, (x - 10.0, y - 10.0), 1.0, ink, 1.9);
            }
            Id::Play => {
                let playing = self.is_heard(self.voice);
                let (back, ink) = if raised { (0, ON_ORANGE) } else { (theme.ink, theme.paper) };
                let face = if raised {
                    draw_orange(pen, area, hover, down || playing)
                } else {
                    let (x, y) = middle(area);
                    pen.dot((x, y), 22.0 + hover - down as u32 as f32 * 2.0, back);
                    area
                };
                let (mut x, y) = middle(face);
                if face.w > 80.0 {
                    let word = if playing { "Stop" } else { "Listen" };
                    pen.text(word, face.inset(44.0, 0.0, 4.0, 1.0), 13.5, 600, Align::Left, ink);
                    x = face.x + 28.0;
                }
                if playing {
                    pen.fill(rect(x - 5.0, y - 5.0, 10.0, 10.0), 1.0, Fill::Color(ink));
                } else {
                    pen.path("M0,0 L11,6.5 0,13 Z", (x - 4.0, y - 6.5), (11.0, 13.0), Fill::Color(ink));
                }
            }
            Id::Favorites => {
                let count = self.settings.favorites.len();
                let face = if raised { draw_button(pen, theme, area, hover, down) } else { bare(area, if area.w > 60.0 { 14 } else { 0 }) };
                let words = area.w > 60.0;
                let (x, y) = if words { (face.x + 25.0, face.y + face.h / 2.0) } else { middle(face) };
                // A list with a star.
                pen.line("M9.5,4.5 H18 M12,10 H18 M9.5,15.5 H18", (x - 10.0, y - 10.0), 1.0, ink, 1.7);
                pen.zoomed(x - 11.5, y - 6.0, 0.72, || pen.path(STAR, (0.0, 0.0), (16.0, 16.0), Fill::Color(BRIGHT)));
                if words {
                    pen.text("Favorites", face.inset(42.0, 0.0, 4.0, 1.0), 13.5, 600, Align::Left, theme.ink);
                } else if count > 0 {
                    // How many there are.
                    let spot = (face.x + face.w - 7.0, face.y + 7.0);
                    pen.dot(spot, 8.0, BRIGHT);
                    pen.text(&count.min(99).to_string(), rect(spot.0 - 10.0, spot.1 - 8.0, 20.0, 15.0), 10.0, 700, Align::Center, ON_ORANGE);
                }
            }
            Id::Star(_) => {
                let face = if raised { draw_button(pen, theme, area, hover, down) } else { bare(area, 0) };
                let (x, y) = middle(face);
                if item.kind == Kind::Switch(true) {
                    pen.path(STAR, (x - 8.0, y - 8.0), (16.0, 16.0), Fill::Color(BRIGHT));
                } else {
                    pen.line(STAR, (x - 9.0, y - 9.0), 1.1, ink, 1.5);
                }
            }
            Id::Flag(_) => {
                let on = item.kind == Kind::Switch(true);
                let face = if raised {
                    draw_button(pen, theme, area, hover, down)
                } else {
                    let face = bare(area, if on { 26 } else { 0 });
                    pen.outline(face, face.h / 2.0, mix(theme.paper, theme.ink, if on { 120 } else { 60 }), 1.5);
                    face
                };
                let ink = if on { theme.ink } else { theme.secondary };
                let (x, y) = (face.x + (face.w - 78.0) / 2.0, face.y + face.h / 2.0);
                // Two speakers, which only play together in stereo.
                pen.line("M5,4.5 Q1,10 5,15.5 M15,4.5 Q19,10 15,15.5", (x, y - 10.0), 1.0, if on { BRIGHT } else { ink & 0xffffff70 }, 1.8);
                for left in [7.5, 12.5] {
                    pen.dot((x + left, y), if on { 2.2 } else { 1.8 }, ink);
                }
                pen.text("Stereo", rect(x + 27.0, face.y, 60.0, face.h - 1.0), 13.5, if on { 600 } else { 400 }, Align::Left, ink);
            }
            Id::Voice => {
                let name = &self.voices[self.voice].name;
                let arrow = "M0,0 L6,6 12,0";
                match look {
                    STAGE => {
                        let size = fitting(pen, Face::Narrow, name, 84.0, area.w - 40.0);
                        pen.text_in(Face::Narrow, name, area.inset(4.0, -14.0, 0.0, -14.0), size, 700, Align::Left, theme.ink);
                        let wide = pen.measure_in(Face::Narrow, name, size, 700);
                        pen.line(arrow, (area.x + wide + 20.0, area.y + area.h / 2.0), 1.3, ink, 2.0);
                    }
                    STUDIO => {
                        let size = fitting(pen, Face::Narrow, name, 50.0, area.w - 34.0);
                        pen.text_in(Face::Narrow, name, area.inset(2.0, -8.0, 0.0, -8.0), size, 700, Align::Left, theme.ink);
                        let wide = pen.measure_in(Face::Narrow, name, size, 700);
                        pen.line(arrow, (area.x + wide + 14.0, area.y + area.h / 2.0), 1.0, ink, 1.8);
                    }
                    SWITCHES => {
                        let size = fitting(pen, Face::Plain, name, 27.0, area.w - 26.0);
                        let wide = pen.measure_in(Face::Plain, name, size, 700);
                        pen.text(name, area.inset(0.0, 0.0, 24.0, 2.0), size, 700, Align::Center, theme.ink);
                        pen.line(arrow, (area.x + (area.w - 24.0 + wide) / 2.0 + 10.0, area.y + area.h / 2.0 - 2.0), 1.0, ink, 1.9);
                    }
                    _ => {
                        let face = draw_button(pen, theme, area, hover, down);
                        let x = face.x + (face.w - 98.0) / 2.0;
                        pen.line("M7,5 H17 M7,10 H17 M7,15 H17 M2.5,5 H3.5 M2.5,10 H3.5 M2.5,15 H3.5", (x, face.y + face.h / 2.0 - 9.0), 0.9, ink, 1.7);
                        pen.text("All sounds", rect(x + 25.0, face.y, 90.0, face.h - 1.0), 13.5, 600, Align::Left, theme.ink);
                    }
                }
            }
            Id::Volume if area.h > 100.0 => self.draw_knob(pen, theme, area, hover),
            Id::Volume => {
                let share = self.settings.volume as f32 / 200.0;
                let (y, x) = (area.y + 12.0, area.x + 9.0 + (area.w - 18.0) * share);
                pen.fill(rect(area.x, y - 2.5, area.w, 5.0), 2.5, Fill::Color(mix(theme.paper, theme.ink, 60)));
                pen.fill(rect(area.x, y - 2.5, x - area.x, 5.0), 2.5, Fill::Color(BRIGHT));
                pen.dot((x, y), 9.5 + hover, theme.paper);
                pen.dot((x, y), 7.5 + hover, theme.ink);
            }
            _ => {}
        }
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
        let scale = face.w / WIDTH;
        let whole = rect(0.0, -TOP, WIDTH, HEIGHT + TOP);
        pen.fill(face, 8.0, Fill::Color(theme.paper));
        self.shown.set(Some(look));
        pen.clip(face.inset(1.0, 1.0, 1.0, 1.0), || {
            pen.zoomed(face.x, face.y + TOP * scale, scale, || {
                self.draw_page(pen, View::Keys, whole);
                self.draw_shared(pen, View::Keys, whole);
                if look == 0 {
                    self.draw_frame(pen, theme, whole);
                }
            });
        });
        self.shown.set(None);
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
        for look in 0..LOOKS.len() {
            let keys = board_keys(look);
            assert_eq!(keys.len(), 77);
            for (i, a) in keys.iter().enumerate() {
                assert!(a.area.x > 14.0 && a.area.x + a.area.w < WIDTH - 14.0, "{} {}", LOOKS[look], a.name);
                assert!(keys[i + 1..].iter().all(|b| !a.area.touches(&b.area)), "{} {}", LOOKS[look], a.name);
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
