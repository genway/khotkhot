//! Everything that can be changed about the keys and the mouse on the screen. Each choice is one number.

use crate::ui::THEMES;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dial {
    /// Whether keys are shown.
    Shown,
    Style,
    Size,
    Round,
    Gap,
    Strength,
    Panel,
    /// 0 follows the app, then come `THEMES` and `PAIRS`, and `CUSTOM` is the user's own.
    Palette,
    Key,
    Modifier,
    Ink,
    ModifierInk,
    /// The side of the caps, and their shadow.
    Edge,
    Accent,
    Behind,
    /// The place on the screen, in thousandths.
    X,
    Y,
    /// 0 is the screen with the mouse. The rest count from 1.
    Screen,
    /// Only shortcuts, and not what is typed.
    Only,
    Case,
    Legend,
    Words,
    Clicks,
    Count,
    Motion,
    /// Where a key comes from, and where it leaves to.
    From,
    To,
    Speed,
    /// Tenths of a second.
    Stay,
    /// The most keys at once.
    Keys,
    /// Whether new keys take the place of old ones, or old ones move aside.
    Arrange,
    /// A plus sign between the keys of a shortcut.
    Plus,
    /// What a key does each time it is pressed.
    Tap,
    /// How strong that is.
    Force,
    /// Whether the mouse is highlighted.
    Pointer,
    Shape,
    Reach,
    Veil,
    Thick,
    Full,
    Ring,
    Always,
    Ripple,
    /// Whether the user's own cursor takes the place of the one from Windows.
    Cursor,
    Tip,
    Span,
    Tint,
    /// Also over links and text.
    Everywhere,
}

/// In the order of `Dial`: the name in the registry, the value to start with, and the ends of the range.
#[rustfmt::skip]
const DIALS: [(Dial, &str, u32, u32, u32); 48] = [
    (Dial::Shown, "Shown", 0, 0, 1),
    (Dial::Style, "Style", 0, 0, STYLES.len() as u32 - 1),
    (Dial::Size, "Size", 110, 50, 250),
    (Dial::Round, "Round", 45, 0, 100),
    (Dial::Gap, "Gap", 35, 0, 100),
    (Dial::Strength, "Strength", 100, 20, 100),
    (Dial::Panel, "Panel", 1, 0, 1),
    (Dial::Palette, "Palette", 0, 0, CUSTOM),
    (Dial::Key, "Key", 0x595954, 0, 0xffffff),
    (Dial::Modifier, "Modifier", 0x3e3d39, 0, 0xffffff),
    (Dial::Ink, "Ink", 0xf6efdf, 0, 0xffffff),
    (Dial::ModifierInk, "ModifierInk", 0xf6efdf, 0, 0xffffff),
    (Dial::Edge, "Edge", 0x171614, 0, 0xffffff),
    (Dial::Accent, "Accent", 0xff5916, 0, 0xffffff),
    (Dial::Behind, "Behind", 0x262522, 0, 0xffffff),
    (Dial::X, "X", 500, 0, 1000),
    (Dial::Y, "Y", 940, 0, 1000),
    (Dial::Screen, "Screen", 0, 0, 16),
    (Dial::Only, "Only", 0, 0, 1),
    (Dial::Case, "Case", 0, 0, 1),
    (Dial::Legend, "Legend", 2, 0, 2),
    (Dial::Words, "Words", 1, 0, 1),
    (Dial::Clicks, "Clicks", 0, 0, 1),
    (Dial::Count, "Count", 1, 0, 1),
    (Dial::Motion, "Motion", 2, 0, MOTIONS.len() as u32 - 1),
    (Dial::From, "From", 1, 0, SIDES.len() as u32 - 1),
    (Dial::To, "To", 2, 0, SIDES.len() as u32 - 1),
    (Dial::Speed, "Speed", 100, 25, 300),
    (Dial::Stay, "Stay", 20, 5, 100),
    (Dial::Keys, "Keys", 3, 1, 10),
    (Dial::Arrange, "Arrange", 0, 0, 2),
    (Dial::Plus, "Plus", 1, 0, 1),
    (Dial::Tap, "Tap", 2, 0, TAPS.len() as u32 - 1),
    (Dial::Force, "Force", 100, 20, 200),
    (Dial::Pointer, "Pointer", 0, 0, 1),
    (Dial::Shape, "Shape", 0, 0, SHAPES.len() as u32 - 1),
    (Dial::Reach, "Reach", 30, 12, 90),
    (Dial::Veil, "Veil", 75, 10, 100),
    (Dial::Thick, "Thick", 3, 1, 12),
    (Dial::Full, "Full", 14, 0, 100),
    (Dial::Ring, "Ring", 0xff5916, 0, 0xffffff),
    (Dial::Always, "Always", 1, 0, 1),
    (Dial::Ripple, "Ripple", 1, 0, 1),
    (Dial::Cursor, "Cursor", 0, 0, 1),
    (Dial::Tip, "Tip", 1, 0, CURSORS.len() as u32 - 1),
    (Dial::Span, "Span", 32, 20, 128),
    (Dial::Tint, "Tint", 0xff5916, 0, 0xffffff),
    (Dial::Everywhere, "Everywhere", 1, 0, 1),
];

/// The second half looks like the caps of real keyboards.
#[rustfmt::skip]
pub const STYLES: [&str; 16] = [
    "Sculpted", "Low", "Flat", "Outline", "Glass", "Round", "Neon", "Text",
    "Cherry", "Domed", "Retro", "Typewriter", "Laptop", "Curved", "Pudding", "RGB",
];
pub const MOTIONS: [&str; 6] = ["None", "Fade", "Slide", "Spring", "Zoom", "Pop"];
pub const SIDES: [&str; 5] = ["Its place", "Below", "Above", "Left", "Right"];
pub const TAPS: [&str; 6] = ["Nothing", "Press", "Bounce", "Ripple", "Jump", "Shake"];
pub const SHAPES: [&str; 10] = ["Circle", "Square", "Diamond", "Double", "Dotted", "Glow", "Cross", "Target", "Dot aim", "Duo aim"];
/// In the order of `cursor::draw`.
#[rustfmt::skip]
pub const CURSORS: [&str; 18] = [
    "Arrow", "Rounded", "Dart", "Wedge", "Kite", "Pixel", "Hand", "Pencil", "Drop",
    "Dot", "Ring", "Double", "Dotted", "Cross", "Target", "Dot aim", "Duo aim", "Square",
];
/// The palette that holds the user's own colors.
pub const CUSTOM: u32 = (THEMES.len() + PAIRS.len()) as u32 + 1;
/// Palettes with colored modifiers beside dark keys.
pub const PAIRS: [(&str, u32); 8] = [
    ("Orange", 0xff6d26ff),
    ("Pink", 0xe0568cff),
    ("Red", 0xd9433fff),
    ("Yellow", 0xe8b721ff),
    ("Green", 0x4c9f55ff),
    ("Teal", 0x2bc4b2ff),
    ("Blue", 0x2f86e0ff),
    ("Purple", 0x8d4fd6ff),
];
/// The colors of a palette, in the order of `Colors`.
pub const PAINTS: [(Dial, &str); 7] = [
    (Dial::Key, "Keys"),
    (Dial::Modifier, "Modifiers"),
    (Dial::Ink, "Key text"),
    (Dial::ModifierInk, "Modifier text"),
    (Dial::Edge, "Sides"),
    (Dial::Accent, "When pressed"),
    (Dial::Behind, "Panel"),
];

#[derive(Clone, PartialEq)]
pub struct Dials([u32; DIALS.len()]);

impl Dials {
    pub fn load(read: impl Fn(&str) -> Option<u32>) -> Dials {
        Dials(DIALS.map(|(_, name, start, least, most)| read(&format!("Strokes.{name}")).map_or(start, |value| value.clamp(least, most))))
    }

    pub fn save(&self, write: impl Fn(&str, u32)) {
        DIALS.iter().zip(self.0).for_each(|((_, name, ..), value)| write(&format!("Strokes.{name}"), value));
    }

    pub fn get(&self, dial: Dial) -> u32 {
        self.0[dial as usize]
    }

    pub fn on(&self, dial: Dial) -> bool {
        self.get(dial) != 0
    }

    /// As a share, for dials that count in hundredths.
    pub fn part(&self, dial: Dial) -> f32 {
        self.get(dial) as f32 / 100.0
    }

    pub fn set(&mut self, dial: Dial, value: u32) {
        let (least, most) = range(dial);
        self.0[dial as usize] = value.clamp(least, most);
    }

    /// Puts back how the keys look, or the mouse. Whether they are shown stays.
    pub fn reset(&mut self, pointer: bool) {
        for (dial, _, start, ..) in DIALS {
            if !matches!(dial, Dial::Shown | Dial::Pointer | Dial::Cursor) && (dial as usize > Dial::Pointer as usize) == pointer {
                self.0[dial as usize] = start;
            }
        }
    }
}

pub fn range(dial: Dial) -> (u32, u32) {
    let (.., least, most) = DIALS[dial as usize];
    (least, most)
}

/// Opaque, as 0xRRGGBBAA.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Colors {
    pub key: u32,
    pub modifier: u32,
    pub ink: u32,
    pub modifier_ink: u32,
    pub edge: u32,
    pub accent: u32,
    pub behind: u32,
}

impl Colors {
    pub fn of([key, modifier, ink, modifier_ink, edge, accent, behind]: [u32; 7]) -> Colors {
        Colors { key, modifier, ink, modifier_ink, edge, accent, behind }
    }

    pub fn list(&self) -> [u32; 7] {
        [self.key, self.modifier, self.ink, self.modifier_ink, self.edge, self.accent, self.behind]
    }
}

/// Hue in degrees, and saturation and brightness in hundredths, to an opaque color.
pub fn from_hue([hue, saturation, value]: [u32; 3]) -> u32 {
    let (s, v) = (saturation as f32 / 100.0, value as f32 / 100.0);
    let part = |n: f32| {
        let k = (n + hue as f32 / 60.0) % 6.0;
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
    };
    part(5.0) << 24 | part(3.0) << 16 | part(1.0) << 8 | 0xff
}

pub fn to_hue(color: u32) -> [u32; 3] {
    let [r, g, b] = [24, 16, 8].map(|shift| (color >> shift & 0xff) as f32 / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let spread = most - least;
    let hue = if spread == 0.0 {
        0.0
    } else if most == r {
        (g - b) / spread
    } else if most == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    let saturation = if most == 0.0 { 0.0 } else { spread / most };
    [(hue * 60.0).round().rem_euclid(360.0) as u32, (saturation * 100.0).round() as u32, (most * 100.0).round() as u32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dials_keep_their_order_and_range() {
        for (i, (dial, name, start, least, most)) in DIALS.into_iter().enumerate() {
            assert!(dial as usize == i && (least..=most).contains(&start), "{name}");
        }
        // Someone can write anything into the registry.
        let mut dials = Dials::load(|_| Some(u32::MAX));
        assert_eq!((dials.get(Dial::Style), dials.get(Dial::X)), (STYLES.len() as u32 - 1, 1000));
        dials.reset(false);
        assert_eq!((dials.get(Dial::Style), dials.get(Dial::Shown), dials.get(Dial::Reach)), (0, 1, 90));
        dials.reset(true);
        assert_eq!((dials.get(Dial::Pointer), dials.get(Dial::Reach)), (1, 30));
    }

    #[test]
    fn hues_turn_into_colors_and_back() {
        assert_eq!([[0, 100, 100], [120, 100, 100], [240, 100, 100], [0, 0, 50]].map(from_hue), [0xff0000ff, 0x00ff00ff, 0x0000ffff, 0x808080ff]);
        for color in [0xff5916ff, 0x1f2736ff, 0xfbe3e6ff, 0x000000ff, 0xffffffff, 0x3a78d8ff] {
            let back = from_hue(to_hue(color));
            assert!([24, 16, 8].iter().all(|s| (color >> s & 0xff).abs_diff(back >> s & 0xff) <= 4), "{color:x} {back:x}");
        }
    }
}
