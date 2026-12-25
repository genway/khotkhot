//! The window's layout and artwork. Colors come from assets/controls.css,
//! extension/src/popup.css and site/style.css.

mod looks;
pub mod menu;
pub mod stage;

use crate::update::{self, State};
use crate::strokes::spring;
use crate::App;
use crate::corners::LARGEST;
use crate::dials::Dial;
use crate::draw::{Align, Fill, Pen, Rect, Stop, rect};
use crate::hook;
use crate::keys;
use crate::motion::Part;
use crate::pack::{KINDS, MINE};
use crate::settings::{CHOICES, Flag, LEAST_TINT};
use std::sync::OnceLock;
use std::time::Instant;

use looks::{board_keys, draw_button, draw_note, draw_orange, draw_sound};
pub use looks::{KEYBOARDS, LOOKS, SIZES, key_area, key_change};

pub const WIDTH: f32 = 780.0;
pub const HEIGHT: f32 = 558.0;
/// The title bar, which is above the page's origin.
pub const TOP: f32 = 32.0;

struct Cap {
    side: &'static [Stop],
    front: &'static [Stop],
    top: &'static [Stop],
}

pub struct Theme {
    pub dark: bool,
    pub paper: u32,
    /// Raised areas: the controls, rows and cards.
    panel: u32,
    ink: u32,
    secondary: u32,
    pub line: u32,
    well: u32,
    box_edge: u32,
    arrow: u32,
    face: &'static [Stop],
    edge: u32,
    hover_edge: u32,
    lip: u32,
    rim: u32,
    glint: u32,
    case: &'static [Stop],
    case_rim: u32,
    wall: u32,
    base: u32,
    key_well: u32,
    well_rim: u32,
    key_hole: u32,
    key_glint: u32,
    home: u32,
    key: Cap,
    modifier: Cap,
}

const IVORY: &[Stop] = &[(0.0, 0xfffdf8ff), (1.0, 0xf5f0e6ff)];
const CHARCOAL: &[Stop] = &[(0.0, 0x41403dff), (1.0, 0x343330ff)];
const ORANGE: &[Stop] = &[(0.0, 0xf65915ff), (0.75, 0xff6d26ff), (1.0, 0xff813eff)];
const ACCENT: u32 = 0xe65010ff;
const BRIGHT: u32 = 0xff5916ff;
const ON_ORANGE: u32 = 0x291707ff;

macro_rules! cap {
    ($hi:literal $face:literal $upper:literal $left:literal $right:literal $bottom:literal) => {
        Cap {
            side: &[(0.0, $left), (0.2, $hi), (0.7, $face), (1.0, $right)],
            front: &[(0.0, $face), (0.57, $face), (0.86, $right), (1.0, $bottom)],
            top: &[(0.0, $upper), (0.65, $face), (1.0, $hi)],
        }
    };
    ($face:literal) => {
        Cap {
            side: &[(0.0, mix($face, BLACK, 12)), (0.2, mix($face, WHITE, 60)), (0.7, $face), (1.0, mix($face, BLACK, 50))],
            front: &[(0.0, $face), (0.57, $face), (0.86, mix($face, BLACK, 50)), (1.0, mix($face, BLACK, 110))],
            top: &[(0.0, mix($face, BLACK, 18)), (0.65, $face), (1.0, mix($face, WHITE, 20))],
        }
    };
}

pub const WHITE: u32 = 0xffffffff;
pub const BLACK: u32 = 0x000000ff;

/// Moves an opaque color toward another. 256 is all the way.
pub const fn mix(from: u32, to: u32, amount: u32) -> u32 {
    let (mut color, mut shift) = (0xff, 8);
    while shift < 32 {
        let (a, b) = (from >> shift & 0xff, to >> shift & 0xff);
        color |= (a * (256 - amount) + b * amount) / 256 << shift;
        shift += 8;
    }
    color
}

/// Works out a whole theme from a few colors. The base gives the lights and shades.
macro_rules! tinted {
    ($base:ident, paper $paper:literal, ink $ink:literal, secondary $secondary:literal, button $button:literal, key $key:literal, modifier $modifier:literal, case $case:literal) => {
        Theme {
            paper: $paper,
            panel: mix($paper, WHITE, if $base.dark { 16 } else { 140 }),
            ink: $ink,
            secondary: $secondary,
            line: mix($paper, $ink, 50),
            box_edge: $ink & 0xffffff00 | 0x52,
            arrow: $secondary,
            face: &[(0.0, $button), (1.0, mix($button, $paper, 90))],
            edge: mix($button, $ink, 44),
            hover_edge: mix($button, $ink, 96),
            lip: mix($button, BLACK, 60),
            rim: mix($button, BLACK, 100),
            case: &[(0.0, $case), (1.0, mix($case, BLACK, 50))],
            case_rim: mix($case, WHITE, 110) & 0xffffff00 | 0xb0,
            wall: mix($case, BLACK, 90),
            base: mix($case, BLACK, 140),
            key_well: mix($case, BLACK, 200),
            well_rim: mix($case, WHITE, 90) & 0xffffff00 | 0xa0,
            key_hole: mix($case, BLACK, 190),
            home: mix($key, $ink, 130),
            key: cap!($key),
            modifier: cap!($modifier),
            ..$base
        }
    };
}

/// The choices after `System`, in the order that settings count them.
/// Keys on the screen can wear the first of these. Saved choices count them, so new ones come after them.
pub const WORN: usize = 8;

pub static THEMES: [(&str, Theme); 11] = [
    ("Light", LIGHT),
    ("Dark", DARK),
    ("Dark Grey", tinted!(DARK, paper 0x2f2f31ff, ink 0xf4f3f1ff, secondary 0xc6c5c8ff, button 0x4a4a4eff, key 0x5d5d61ff, modifier 0x424246ff, case 0x7a7a80ff)),
    ("Midnight", tinted!(DARK, paper 0x1f2736ff, ink 0xeaf0fbff, secondary 0xb4c0d6ff, button 0x3a4761ff, key 0x4a5a78ff, modifier 0x34415aff, case 0x6b7da0ff)),
    ("Forest", tinted!(DARK, paper 0x202b25ff, ink 0xecf4e8ff, secondary 0xb5c7b6ff, button 0x3a4d42ff, key 0x4b6152ff, modifier 0x34463bff, case 0x6d8976ff)),
    ("Mocha", tinted!(DARK, paper 0x2e2420ff, ink 0xfaeee3ff, secondary 0xd0bcaeff, button 0x503f37ff, key 0x69534aff, modifier 0x4b3a33ff, case 0x8c7264ff)),
    ("Rose", tinted!(LIGHT, paper 0xfbeff0ff, ink 0x33202aff, secondary 0x765763ff, button 0xfffafaff, key 0xfbe3e6ff, modifier 0xe9bfc8ff, case 0xeabac4ff)),
    ("Sky", tinted!(LIGHT, paper 0xedf3f8ff, ink 0x1b2733ff, secondary 0x52647aff, button 0xfbfdffff, key 0xf0f5faff, modifier 0xc3d2e1ff, case 0xb5c8daff)),
    ("Steel", tinted!(LIGHT, paper 0xd5d8dbff, ink 0x1d2023ff, secondary 0x43474cff, button 0xf4f5f6ff, key 0xf4f5f6ff, modifier 0xa9aeb4ff, case 0x8d949cff)),
    ("Black", tinted!(DARK, paper 0x0e0f11ff, ink 0xf4f5f6ff, secondary 0xb4b9c1ff, button 0x2b2e33ff, key 0x34373dff, modifier 0x212327ff, case 0x4a4f57ff)),
    ("Azure", tinted!(LIGHT, paper 0xc9dbf5ff, ink 0x14233aff, secondary 0x35496aff, button 0xfbfdffff, key 0xfbfdffff, modifier 0x8fb0e2ff, case 0x5d86c6ff)),
];

const LIGHT: Theme = Theme {
    dark: false,
    paper: 0xf7f2e8ff,
    panel: 0xfcf9f3ff,
    ink: 0x24221dff,
    secondary: 0x665e52ff,
    line: 0xd6cebeff,
    well: 0x51401e0d,
    box_edge: 0x24221d52,
    arrow: 0x766e62ff,
    face: IVORY,
    edge: 0xd3cabbff,
    hover_edge: 0xb6aa96ff,
    lip: 0xd3cabbff,
    rim: 0xc4b9a7ff,
    glint: 0xffffffcc,
    case: &[(0.0, 0xf2e3cbff), (1.0, 0xd4bb99ff)],
    case_rim: 0xfff9e9b0,
    wall: 0xb49c7eff,
    base: 0x897053ff,
    key_well: 0x372517ff,
    well_rim: 0xfff4daa0,
    key_hole: 0x392b1eff,
    key_glint: 0xffffff66,
    home: 0x917950ff,
    key: cap!(0xfff6e4ff 0xf7e9ceff 0xecdbc0ff 0xead9b9ff 0xc5ae8bff 0x98734eff),
    modifier: cap!(0xe7d7bcff 0xd5c4a7ff 0xcbb99aff 0xd5c3a4ff 0xab9476ff 0x847152ff),
};

/// The website's dark page.
const DARK: Theme = Theme {
    dark: true,
    paper: 0x1c1b19ff,
    panel: 0x262522ff,
    ink: 0xf6efdfff,
    secondary: 0xc5bcadff,
    line: 0x423f39ff,
    well: 0x00000033,
    box_edge: 0xf6efdf52,
    arrow: 0xc9c3b9ff,
    face: CHARCOAL,
    edge: 0x4a4843ff,
    hover_edge: 0x7d7a72ff,
    lip: 0x242320ff,
    rim: 0x100f0eff,
    glint: 0xffffff20,
    case: &[(0.0, 0x56544fff), (1.0, 0x393733ff)],
    case_rim: 0x8b888160,
    wall: 0x34332eff,
    base: 0x181714ff,
    key_well: 0x100f0eff,
    well_rim: 0x76726b80,
    key_hole: 0x171614ff,
    key_glint: 0xffffff33,
    home: 0x88857dff,
    key: cap!(0x666560ff 0x595954ff 0x4c4c48ff 0x51514cff 0x383733ff 0x22221fff),
    modifier: cap!(0x494842ff 0x3e3d39ff 0x353430ff 0x3c3b36ff 0x262522ff 0x181715ff),
};

static ACCENT_CAP: Cap = cap!(0xff7a36ff 0xff5916ff 0xea460bff 0xfd6215ff 0xd13e00ff 0x9a2900ff);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Logo,
    Power,
    Page,
    Previous,
    Next,
    Voice,
    Play,
    Volume,
    /// A keyboard on the page of sounds.
    Row(usize),
    /// A type of sound, `FAVORITES` or `ALL`.
    Kind(usize),
    /// The scroll bar beside the sounds. It is for the mouse only.
    Scroll,
    /// A part of the settings.
    Tab(usize),
    Flag(Flag),
    Theme(u32),
    /// Adds the last used app to the quiet list.
    Quiet,
    Unquiet(usize),
    Key(u16),
    /// Marks a keyboard as a favorite.
    Star(usize),
    /// Plays a sample of a keyboard without choosing it.
    Listen(usize),
    /// Adds the user's own sounds.
    Import,
    /// Moves one of the user's own sounds to the recycle bin.
    Forget(usize),
    Backdrop(u32),
    Tint,
    Corners,
    /// Locks the keys, or unlocks them.
    Clean,
    /// Opens the Windows page that has the transparency switch.
    Transparency,
    /// Opens one of `LINKS`.
    Link(usize),
    Minimize,
    Close,
    /// These two are in the menu of the tray icon.
    Open,
    Quit,
    /// A number, a choice or a switch about the keys and the mouse on the screen.
    Dial(Dial),
    Choice(Dial, u32),
    Turn(Dial),
    /// A part of the page about keys on the screen.
    Part(u32),
    /// One of the colors to change, and its hue, saturation and brightness.
    Paint(usize),
    Shade(usize),
    /// Saturation and brightness together. It is for the mouse only, as is the small screen.
    Square,
    Spot,
    /// The next screen.
    Screen,
    /// Puts back how the keys look, or the mouse.
    Reset,
    /// Plays the preview again.
    Replay,
    /// Looks for a new version, installs it, or restarts into it.
    Update,
    /// Whether that happens by itself.
    Updates(bool),
    /// One of `LOOKS`.
    Look(u32),
    /// One of `SIZES`.
    Size(u32),
    /// From the sounds to the keyboard.
    Back,
    /// To the favorites among the sounds.
    Favorites,
    /// The volume, in one of the looks.
    Knob,
    /// One of `KEYBOARDS`.
    Keyboard(u32),
}

impl Id {
    /// Whether this scrolls with the page of sounds. The star is on the page of keys too.
    pub fn in_row(self) -> bool {
        matches!(self, Id::Row(_) | Id::Listen(_) | Id::Star(_) | Id::Import | Id::Forget(_))
    }

    pub fn is_slider(self) -> bool {
        matches!(self, Id::Volume | Id::Knob | Id::Tint | Id::Corners | Id::Dial(_) | Id::Shade(_))
    }

    /// Whether the mouse drags something here.
    pub fn is_dragged(self) -> bool {
        self.is_slider() || matches!(self, Id::Square | Id::Spot)
    }

    /// A stable number for assistive technology. 0 is the window.
    pub fn code(self) -> u64 {
        let (kind, value) = match self {
            Id::Logo => (42, 0),
            Id::Power => (1, 0),
            Id::Page => (2, 0),
            Id::Previous => (3, 0),
            Id::Next => (4, 0),
            Id::Voice => (5, 0),
            Id::Play => (6, 0),
            Id::Volume => (7, 0),
            Id::Row(i) => (8, i as u64),
            Id::Flag(flag) => (9, flag as u64),
            Id::Theme(i) => (10, i as u64),
            Id::Quiet => (11, 0),
            Id::Unquiet(i) => (12, i as u64),
            Id::Key(scan) => (13, scan as u64),
            Id::Kind(i) => (14, i as u64),
            Id::Star(i) => (15, i as u64),
            Id::Backdrop(i) => (16, i as u64),
            Id::Tint => (17, 0),
            Id::Transparency => (18, 0),
            Id::Minimize => (19, 0),
            Id::Close => (20, 0),
            Id::Scroll => (21, 0),
            Id::Tab(i) => (22, i as u64),
            Id::Listen(i) => (23, i as u64),
            Id::Import => (24, 0),
            Id::Forget(i) => (25, i as u64),
            Id::Link(i) => (26, i as u64),
            Id::Corners => (27, 0),
            Id::Clean => (28, 0),
            Id::Open => (29, 0),
            Id::Quit => (30, 0),
            Id::Dial(dial) => (31, dial as u64),
            Id::Choice(dial, value) => (32, (dial as u64) << 16 | value as u64),
            Id::Turn(dial) => (33, dial as u64),
            Id::Part(i) => (34, i as u64),
            Id::Paint(i) => (35, i as u64),
            Id::Shade(i) => (36, i as u64),
            Id::Square => (37, 0),
            Id::Spot => (38, 0),
            Id::Screen => (39, 0),
            Id::Reset => (40, 0),
            Id::Replay => (41, 0),
            Id::Update => (43, 0),
            Id::Updates(on) => (44, on as u64),
            Id::Look(i) => (45, i as u64),
            Id::Size(i) => (46, i as u64),
            Id::Back => (47, 0),
            Id::Favorites => (48, 0),
            Id::Knob => (49, 0),
            Id::Keyboard(i) => (50, i as u64),
        };
        kind << 32 | value
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Button,
    Switch(bool),
    Radio(bool),
    /// The value, and the ends of its range.
    Slider(u32, u32, u32),
    List,
    Row(bool),
    Tab(bool),
}

pub struct Item {
    pub id: Id,
    pub area: Rect,
    pub kind: Kind,
    pub label: String,
}

const VOLUME: Rect = rect(496.0, 490.0, 130.0, 24.0);
const VOICE: Rect = rect(136.0, 481.0, 226.0, 42.0);
/// The mouse wheel works all around the slider.
pub const VOLUME_ZONE: Rect = rect(464.0, 472.0, 214.0, 60.0);
const TINT: Rect = rect(532.0, 446.0, 150.0, 24.0);
const TINT_ZONE: Rect = rect(516.0, 430.0, 234.0, 56.0);
const CORNERS: Rect = rect(532.0, 98.0, 150.0, 24.0);
const CORNERS_ZONE: Rect = rect(516.0, 82.0, 234.0, 56.0);
/// A small screen that shows how round the corners are.
const SCREEN: Rect = rect(334.0, 178.0, 288.0, 162.0);
/// The pages of sounds after all types.
pub const FAVORITES: usize = KINDS.len();
pub const ALL: usize = KINDS.len() + 1;
/// Below the four switches of its page.
const QUIET_LIST: Rect = rect(206.0, 296.0, 544.0, 56.0);
const BROOM: &str = "M10,3 V17 M3,10 H17 M5,5 L15,15 M15,5 L5,15";
const STAR: &str = "M8,1.5 L9.9,5.6 14.4,6.2 11.1,9.3 12,13.8 8,11.6 4,13.8 4.9,9.3 1.6,6.2 6.1,5.6 Z";
/// The parts of the settings, each with its icon.
pub const TABS: [(&str, &str); 9] = [
    ("Effects", "M3,8 V12 H6 L10,15.5 V4.5 L6,8 Z M13,7.5 Q15,10 13,12.5 M15.5,5 Q19,10 15.5,15"),
    ("Quiet", "M3,8 V12 H6 L10,15.5 V4.5 L6,8 Z M13,8 L17,12 M17,8 L13,12"),
    ("Keystrokes", "M2,7 Q2,5 4,5 H16 Q18,5 18,7 V13 Q18,15 16,15 H4 Q2,15 2,13 Z M5,8.2 H7 M9,8.2 H11 M13,8.2 H15 M6,11.8 H14"),
    ("Mouse", "M4,3 L16,9 10.8,10.8 9,16 Z M12.5,12.5 L16.5,16.5"),
    ("Look", "M3,4 H17 V16 H3 Z M3,10 H17 M10,10 V16"),
    ("Theme", "M10,3 Q17,3 17,10 17,17 10,17 3,17 3,10 3,3 10,3 Z M10,3 V17 M10,7 H16 M10,10 H17 M10,13 H16"),
    ("Corners", "M3,7 Q3,4 6,4 H14 Q17,4 17,7 V11 Q17,14 14,14 H6 Q3,14 3,11 Z M7,17 H13"),
    ("General", "M3,4.5 H17 V15.5 H3 Z M3,8 H17"),
    ("About", "M10,3 Q17,3 17,10 17,17 10,17 3,17 3,10 3,3 10,3 Z M10,9 V14 M10,6 V6.8"),
];
/// What the pages are about, each with the first of its pages.
const GROUPS: [(&str, usize); 4] = [("Sound", EFFECTS), ("On the screen", STROKES), ("Appearance", LOOK), ("App", APP)];
const EFFECTS: usize = 0;
const QUIET_APPS: usize = 1;
pub const STROKES: usize = 2;
pub const POINTER: usize = 3;
pub const LOOK: usize = 4;
pub const APPEARANCE: usize = 5;
const SCREENS: usize = 6;
const APP: usize = 7;
pub const ABOUT: usize = 8;
/// The switches of the pages, in cards with a title.
const SWITCHES: [(usize, &str, &[Flag]); 5] = [
    (EFFECTS, "Room and stereo", &[Flag::Stereo, Flag::Room, Flag::Follow]),
    (EFFECTS, "Keys and mouse", &[Flag::Vary, Flag::Release, Flag::Even, Flag::Mouse]),
    (QUIET_APPS, "", &[Flag::Headphones, Flag::Calls, Flag::Music, Flag::Passwords]),
    (APP, "Window", &[Flag::Startup, Flag::Minimize, Flag::Close]),
    (APP, "Keyboard", &[Flag::Shortcut, Flag::Ding]),
];
/// The card about the size of the window, and its choices.
const SIZE: Rect = rect(206.0, 418.0, 544.0, 56.0);
const SIZE_CHOICES: Rect = rect(434.0, 430.0, 300.0, 32.0);
/// The links on the About page, with their places: a button and a name.
pub const LINKS: [(&str, &str, Rect); 2] = [
    ("Source Code", "https://github.com/genway/khotkhot", rect(222.0, 158.0, 124.0, 34.0)),
    ("GenWay", "https://github.com/GenWay", rect(318.0, 208.0, 53.0, 24.0)),
];
/// The card about new versions, and its two choices.
const UPDATES: Rect = rect(206.0, 254.0, 544.0, 122.0);
const MODES: Rect = rect(514.0, 328.0, 220.0, 32.0);
/// The first of `LINKS` that is a name.
const NAMES: usize = 1;
const HEART: &str = "M6,11 C2.5,8.3 0,6.2 0,3.5 C0,1.5 1.4,0.3 3,0.3 C4.3,0.3 5.4,1 6,2.2 C6.6,1 7.7,0.3 9,0.3 C10.6,0.3 12,1.5 12,3.5 C12,6.2 9.5,8.3 6,11 Z";
const BACKDROPS: [&str; 4] = ["Solid", "Mica", "Mica Alt", "Acrylic"];
/// The logo in the title.
const LOGO: Rect = rect(28.0, 9.0, 190.0, 54.0);
/// The way back is where Windows has it too, before the title.
const BACK: Rect = rect(30.0, 16.0, 40.0, 40.0);
/// How long it plays, and when its key goes down, in seconds.
const LOGO_TIME: f32 = 1.4;
const LOGO_PRESSES: [f32; 2] = [0.34, 0.72];
/// The part of it that is over when it plays again: its key is already there.
pub const LOGO_AGAIN: f32 = 0.27 / LOGO_TIME;
/// Eight rows of sounds, none of them cut off.
pub const CONTENT: Rect = rect(206.0, 82.0, 544.0, 378.0);
const TAB: Rect = rect(30.0, 82.0, 160.0, 32.0);
/// Sounds are in two columns of rows.
const ROW: Rect = rect(206.0, 82.0, 260.0, 42.0);
const ROW_STEP: (f32, f32) = (270.0, 48.0);
const FLAG_HEIGHT: f32 = 50.0;
/// One for each of `CHOICES`, drawn like those of the tabs.
const FLAG_ICONS: [&str; CHOICES.len()] = [
    "M5,4.5 Q1,10 5,15.5 M15,4.5 Q19,10 15,15.5 M7.4,10 H8.4 M11.6,10 H12.6",
    "M3,9 L10,3.5 17,9 V16.5 H3 Z M8,16.5 V12 H12 V16.5",
    "M3,10 H17 M6,7 L3,10 6,13 M14,7 L17,10 14,13",
    "M2,10 Q4,4 6,10 Q8,16 10,10 Q12,4 14,10 Q16,16 18,10",
    "M10,16.5 V7 M6,10.5 L10,6.5 14,10.5 M4,3.5 H16",
    "M4,13 V7 M8,13 V7 M12,13 V7 M16,13 V7",
    "M10,3 V9.5 M6.2,5.6 Q3.5,8 3.5,11 Q3.5,17 10,17 Q16.5,17 16.5,11 Q16.5,8 13.8,5.6",
    "M3,16.5 H17 M10,3.5 V12.5 M6,8.8 L10,12.8 14,8.8",
    "M10,10 Q7,6 5,6 Q2,6 2,10 Q2,14 5,14 Q7,14 10,10 Q13,6 15,6 Q18,6 18,10 Q18,14 15,14 Q13,14 10,10",
    "M3,5 H17 V15 H3 Z M6,8.3 H7 M9.5,8.3 H10.5 M13,8.3 H14 M7,11.8 H13",
    "M5.5,13.5 V9 Q5.5,4.5 10,4.5 Q14.5,4.5 14.5,9 V13.5 L16,15 H4 Z M8.7,17.3 H11.3 M3,3 L17,17",
    "M5,9 H15 V16.5 H5 Z M7,9 V6.5 Q7,3.5 10,3.5 Q13,3.5 13,6.5 V9",
    "M10,2.8 Q14.5,2.8 14.5,7.5 V12.5 Q14.5,17.2 10,17.2 Q5.5,17.2 5.5,12.5 V7.5 Q5.5,2.8 10,2.8 M10,6 V8.5",
    "M3.5,14 V10.5 Q3.5,4 10,4 Q16.5,4 16.5,10.5 V14 M3.5,11.5 H6 V16 H3.5 Z M14,11.5 H16.5 V16 H14 Z",
    "M10,3 Q12.5,3 12.5,5.5 V9.5 Q12.5,12 10,12 Q7.5,12 7.5,9.5 V5.5 Q7.5,3 10,3 M4.8,9.5 Q4.8,14.5 10,14.5 Q15.2,14.5 15.2,9.5 M10,14.5 V17.2",
    "M7.5,14.5 V4.5 L15.5,3 V13 M7.5,14.5 Q7.5,16.8 5.2,16.8 Q3,16.8 3,14.8 Q3,12.8 5.2,12.8 Q7.5,12.8 7.5,14.5 M15.5,13 Q15.5,15.2 13.2,15.2 Q11,15.2 11,13.2 Q11,11.2 13.2,11.2 Q15.5,11.2 15.5,13",
];
/// The quiet list has no scrolling, so it stops here.
pub const QUIET_LIMIT: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Keys,
    Sounds,
    Settings,
}

/// The value of a slider under a mouse position.
pub fn slider_at(id: Id, x: f32) -> u32 {
    let (area, least, most) = match id {
        Id::Tint => (TINT, LEAST_TINT as f32, 100.0),
        _ => (CORNERS, 0.0, LARGEST as f32),
    };
    value_at(area, least, most, x)
}

fn value_at(area: Rect, least: f32, most: f32, x: f32) -> u32 {
    (least + (x - area.x - 9.0) / (area.w - 18.0) * (most - least)).round().clamp(least, most) as u32
}

/// `chrome.exe` becomes `Chrome`.
pub fn app_label(file: &str) -> String {
    let name = file.strip_suffix(".exe").unwrap_or(file);
    let mut letters = name.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// Six switches fill a page.
/// A row of a card: an icon, and two lines of text.
fn draw_row(pen: &Pen, theme: &Theme, area: Rect, icon: &'static str, ink: u32, title: &str, detail: &str) {
    pen.line(icon, (area.x + 17.0, area.y + area.h / 2.0 - 10.0), 1.0, ink, 1.4);
    let text = rect(area.x + 50.0, area.y + area.h / 2.0 - 19.0, area.w - 124.0, 19.0);
    pen.text(title, text, 13.5, 600, Align::Left, theme.ink);
    pen.text(detail, text.inset(0.0, 19.0, 0.0, -17.0), 12.0, 400, Align::Left, theme.secondary);
}

/// The cards with switches on a page: their titles, places and switches.
fn switch_cards(tab: usize) -> Vec<(&'static str, Rect, Vec<Flag>)> {
    let mut y = CONTENT.y;
    let mut cards = Vec::new();
    for (_, title, flags) in SWITCHES.iter().filter(|(page, ..)| *page == tab) {
        // Only Windows dings at keys that go nowhere.
        let flags: Vec<Flag> = flags.iter().copied().filter(|&flag| cfg!(windows) || flag != Flag::Ding).collect();
        y += if title.is_empty() { 0.0 } else { 28.0 };
        let area = rect(CONTENT.x, y, CONTENT.w, FLAG_HEIGHT * flags.len() as f32);
        y += area.h + 14.0;
        cards.push((*title, area, flags));
    }
    if let Some((_, area, _)) = cards.last_mut().filter(|_| tab == APP) {
        // Cleaning the keyboard is the last row.
        area.h += FLAG_HEIGHT;
    }
    cards
}

fn flag_area(card: Rect, row: usize) -> Rect {
    rect(card.x, card.y + FLAG_HEIGHT * row as f32, card.w, FLAG_HEIGHT)
}

/// The last row of the page about the app.
fn clean_area() -> Rect {
    switch_cards(APP).last().map_or(CONTENT, |(_, card, flags)| flag_area(*card, flags.len()))
}

fn tab_area(i: usize) -> Rect {
    let groups = GROUPS.iter().filter(|(_, first)| *first <= i).count() as f32;
    rect(TAB.x, TAB.y + (TAB.h + 1.0) * i as f32 + 34.0 * groups - 10.0, TAB.w, TAB.h)
}

/// The types of sound are closer together, because there are more of them.
fn kind_area(n: usize) -> Rect {
    rect(TAB.x, TAB.y + 29.2 * n as f32, TAB.w, 28.0)
}

impl App {
    /// Everything that can be clicked, focused or read aloud, in tab order. Later items are on top.
    pub fn items(&self) -> Vec<Item> {
        self.items_of(self.view)
    }

    fn items_of(&self, view: View) -> Vec<Item> {
        let item = |id, area, kind, label: &str| Item { id, area, kind, label: label.into() };
        let page = if view == View::Settings { "Back to the keyboard" } else { "Settings" };
        let mut items = vec![
            item(Id::Minimize, rect(WIDTH - 92.0, -TOP, 46.0, TOP), Kind::Button, "Minimize"),
            item(Id::Close, rect(WIDTH - 46.0, -TOP, 46.0, TOP), Kind::Button, "Close"),
            item(Id::Page, if view == View::Settings { BACK } else { rect(626.0, 17.0, 38.0, 38.0) }, Kind::Button, page),
            item(Id::Power, rect(674.0, 18.0, 76.0, 36.0), Kind::Switch(!self.settings.paused), "Typing sounds"),
        ];
        if view == View::Settings {
            items.extend(TABS.iter().enumerate().map(|(i, (name, _))| item(Id::Tab(i), tab_area(i), Kind::Tab(i == self.tab), name)));
            for (_, card, flags) in switch_cards(self.tab) {
                for (row, flag) in flags.into_iter().enumerate() {
                    items.push(item(Id::Flag(flag), flag_area(card, row), Kind::Switch(self.settings.get(flag)), CHOICES[flag as usize].title));
                }
            }
            items.extend(self.stage_items());
            if self.tab == LOOK {
                for (i, name) in LOOKS.iter().enumerate() {
                    let area = rect(CONTENT.x + 186.0 * i as f32, 112.0, 172.0, 153.0);
                    items.push(item(Id::Look(i as u32), area, Kind::Radio(self.settings.look == i as u32), &format!("{name} look")));
                }
                for (i, name) in KEYBOARDS.iter().enumerate() {
                    let area = rect(CONTENT.x + 139.0 * i as f32, 310.0, 127.0, 82.0);
                    items.push(item(Id::Keyboard(i as u32), area, Kind::Radio(self.settings.keyboard == i as u32), &format!("{name} keyboard")));
                }
                let width = SIZE_CHOICES.w / SIZES.len() as f32;
                for (i, (name, size)) in SIZES.iter().enumerate() {
                    let area = rect(SIZE_CHOICES.x + width * i as f32, SIZE_CHOICES.y, width, SIZE_CHOICES.h);
                    items.push(item(Id::Size(i as u32), area, Kind::Radio(self.settings.size == *size), name));
                }
            }
            if self.tab == APPEARANCE {
                for (i, name) in ["System"].into_iter().chain(THEMES.iter().map(|(name, _)| *name)).enumerate() {
                    let area = rect(CONTENT.x + 92.4 * (i % 6) as f32, 112.0 + 94.0 * (i / 6) as f32, 82.0, 82.0);
                    items.push(item(Id::Theme(i as u32), area, Kind::Radio(self.settings.theme == i as u32), &format!("{name} theme")));
                }
                for (i, name) in BACKDROPS.iter().enumerate().filter(|_| cfg!(windows)) {
                    let area = rect(CONTENT.x + 139.0 * i as f32, 334.0, 127.0, 84.0);
                    items.push(item(Id::Backdrop(i as u32), area, Kind::Radio(self.settings.backdrop == i as u32), &format!("{name} background")));
                }
                if self.glass {
                    items.push(item(Id::Tint, TINT, Kind::Slider(self.settings.tint, LEAST_TINT, 100), "Tint"));
                } else if self.settings.backdrop > 0 && !self.transparency {
                    items.push(item(Id::Transparency, rect(508.0, 440.0, 226.0, 36.0), Kind::Button, "Open Windows color settings"));
                }
            }
            if self.tab == APP {
                let label = if hook::locked() > 0 { "Unlock the keys" } else { "Lock the keys" };
                items.push(item(Id::Clean, rect(604.0, clean_area().y + 9.0, 130.0, 32.0), Kind::Button, label));
            }
            if self.tab == SCREENS {
                items.push(item(Id::Corners, CORNERS, Kind::Slider(self.settings.corners, 0, LARGEST), "Rounded screen corners"));
            }
            if self.tab == ABOUT {
                items.extend(LINKS.iter().enumerate().map(|(i, (name, _, area))| item(Id::Link(i), *area, Kind::Button, name)));
                items.push(item(Id::Update, rect(574.0, 272.0, 160.0, 36.0), Kind::Button, &update_button()));
                for (i, name) in ["Manual", "Automatic"].into_iter().enumerate() {
                    let area = rect(MODES.x + MODES.w / 2.0 * i as f32, MODES.y, MODES.w / 2.0, MODES.h);
                    items.push(item(Id::Updates(i == 1), area, Kind::Radio(self.settings.updates == (i == 1)), name));
                }
            }
            if self.tab == QUIET_APPS {
                if let Some(app) = self.quiet_candidate() {
                    let label = format!("Stay quiet in {}", app_label(app));
                    items.push(item(Id::Quiet, rect(514.0, QUIET_LIST.y + 10.0, 220.0, 36.0), Kind::Button, &label));
                }
                for (i, app) in self.settings.quiet.iter().enumerate() {
                    let area = rect(CONTENT.x + 277.0 * (i % 2) as f32, QUIET_LIST.y + 66.0 + 42.0 * (i / 2) as f32, 267.0, 36.0);
                    items.push(item(Id::Unquiet(i), area, Kind::Button, &format!("Play in {} again", app_label(app))));
                }
            }
            return items;
        }
        let star = |i: usize, area| {
            let voice = &self.voices[i];
            item(Id::Star(i), area, Kind::Switch(self.is_favorite(i)), &format!("Favorite {}", voice.name))
        };
        if view == View::Sounds {
            for (n, kind) in [FAVORITES, ALL].into_iter().chain(0..KINDS.len()).enumerate() {
                let label = KINDS.get(kind).unwrap_or(if kind == ALL { &"All sounds" } else { &"Favorites" });
                items.push(item(Id::Kind(kind), kind_area(n), Kind::Tab(kind == self.kind), label));
            }
            if self.kind == MINE {
                items.push(item(Id::Import, rect(ROW.x, ROW.y - self.offset, ROW.w, ROW.h), Kind::Button, "Add your own sounds"));
            }
            for (n, i) in self.listed().into_iter().enumerate() {
                let area = self.row_area(n);
                items.push(item(Id::Row(i), area, Kind::Row(i == self.voice), &self.voices[i].name));
                let listen = match self.voices[i].away {
                    Some(_) => "Download and listen to",
                    None if self.is_heard(i) => "Stop",
                    None => "Listen to",
                };
                let label = format!("{listen} {}", self.voices[i].name);
                items.push(item(Id::Listen(i), rect(area.x, area.y, area.h, area.h), Kind::Button, &label));
                items.push(star(i, area.inset(area.w - 38.0, 0.0, 0.0, 0.0)));
                if self.kind == MINE {
                    let label = format!("Remove {}", self.voices[i].name);
                    items.push(item(Id::Forget(i), area.inset(area.w - 66.0, 0.0, 38.0, 0.0), Kind::Button, &label));
                }
            }
        }
        if view == View::Sounds {
            items.push(item(Id::Back, BACK, Kind::Button, "Back to the keyboard"));
        } else {
            items.push(item(Id::Logo, LOGO, Kind::Button, "Play the KhotKhot logo"));
        }
        items.push(item(Id::Previous, rect(40.0, 481.0, 42.0, 42.0), Kind::Button, "Previous keyboard"));
        items.push(item(Id::Next, rect(86.0, 481.0, 42.0, 42.0), Kind::Button, "Next keyboard"));
        // The name has the room of the slider when there is a knob.
        let knob = self.knob(view);
        let wider = if knob.is_some() { 210.0 } else { 0.0 };
        let voice = VOICE.inset(0.0, 0.0, -wider, 0.0);
        items.push(item(Id::Voice, voice, Kind::List, "Keyboard"));
        if view == View::Keys {
            items.push(star(self.voice, rect(voice.x + voice.w - 58.0, voice.y + 6.0, 28.0, 28.0)));
        }
        let play = if self.is_heard(self.voice) { "Stop sample" } else { "Play sample" };
        items.push(item(Id::Play, rect(370.0 + wider, 481.0, 42.0, 42.0), Kind::Button, play));
        items.push(item(Id::Favorites, rect(418.0 + wider, 481.0, 42.0, 42.0), Kind::Button, "Favorites"));
        let (id, area) = knob.map_or((Id::Volume, VOLUME), |knob| (Id::Knob, knob));
        items.push(item(id, area, Kind::Slider(self.settings.volume, 0, 200), "Volume"));
        let stereo = Kind::Switch(self.settings.get(Flag::Stereo));
        items.push(item(Id::Flag(Flag::Stereo), rect(680.0, 490.0, 60.0, 24.0), stereo, "Stereo"));
        if view == View::Keys {
            let neighbors = self.neighbors();
            items.extend(neighbors.into_iter().map(|(i, area)| item(Id::Row(i), area, Kind::Button, &format!("Use {}", self.voices[i].name))));
            items.extend(board_keys(self.board()).iter().map(|key| item(Id::Key(key.scan), key.area, Kind::Button, key.name)));
        }
        items
    }

    pub fn is_favorite(&self, voice: usize) -> bool {
        self.settings.favorites.iter().any(|id| *id == self.voices[voice].id)
    }

    /// Whether a sample of this keyboard is playing.
    pub fn is_heard(&self, voice: usize) -> bool {
        self.preview.as_ref().is_some_and(|preview| preview.voice == voice)
    }

    fn is_in(&self, voice: usize, kind: usize) -> bool {
        match kind {
            ALL => true,
            FAVORITES => self.is_favorite(voice),
            kind => self.voices[voice].kind == kind,
        }
    }

    /// The keyboards of the chosen type.
    pub fn listed(&self) -> Vec<usize> {
        (0..self.voices.len()).filter(|&i| self.is_in(i, self.kind)).collect()
    }

    /// Where the sounds are drawn once scrolling has settled.
    pub fn row_area(&self, n: usize) -> Rect {
        // The button that adds sounds is before the user's own.
        let n = n + (self.kind == MINE) as usize;
        let (x, y) = ((n % 2) as f32 * ROW_STEP.0, (n / 2) as f32 * ROW_STEP.1);
        rect(ROW.x + x, ROW.y + y - self.offset, ROW.w, ROW.h)
    }

    /// The height of all rows of sounds.
    pub fn rows_height(&self) -> f32 {
        (self.listed().len() + (self.kind == MINE) as usize).div_ceil(2) as f32 * ROW_STEP.1 - (ROW_STEP.1 - ROW.h)
    }

    /// The scroll bar's thumb, when there is something to scroll.
    pub fn thumb(&self, offset: f32) -> Option<Rect> {
        let share = CONTENT.h / self.rows_height();
        let bar = rect(CONTENT.x + CONTENT.w - 6.0, CONTENT.y + offset * share, 6.0, CONTENT.h * share);
        (self.view == View::Sounds && (0.0..1.0).contains(&share)).then_some(bar)
    }

    /// The topmost item under the mouse.
    pub fn item_at(&self, x: f32, y: f32) -> Option<Id> {
        // The scroll bar is thin, so the space around it counts too.
        if self.thumb(0.0).is_some() && CONTENT.inset(CONTENT.w - 14.0, 0.0, -6.0, 0.0).contains(x, y) {
            return Some(Id::Scroll);
        }
        let shown = |id: Id| self.view != View::Sounds || !id.in_row() || CONTENT.contains(x, y);
        self.items().into_iter().rfind(|item| item.area.contains(x, y) && shown(item.id)).map(|item| item.id)
    }

    /// The slider that the mouse wheel would move here.
    pub fn slider_near(&self, x: f32, y: f32) -> Option<Id> {
        match self.view {
            View::Settings if matches!(self.tab, STROKES | POINTER) => self.dial_near(x, y),
            View::Settings if self.tab == SCREENS => CORNERS_ZONE.contains(x, y).then_some(Id::Corners),
            View::Settings => (self.glass && self.tab == APPEARANCE && TINT_ZONE.contains(x, y)).then_some(Id::Tint),
            view if self.knob(view).is_some() => self.knob(view).filter(|knob| knob.contains(x, y)).map(|_| Id::Knob),
            _ => VOLUME_ZONE.contains(x, y).then_some(Id::Volume),
        }
    }

    /// Whether the window can be dragged from here.
    pub fn is_grip(&self, x: f32, y: f32) -> bool {
        y < 66.0 && self.item_at(x, y).is_none()
    }

    /// Where a part is on its way to `to`. While it moves, the next frame draws `area` again.
    fn glide(&self, part: Part, id: Id, to: f32, ms: u64, area: Rect) -> f32 {
        // The small copies in the settings stand still.
        if self.shown.get().is_some() {
            return to;
        }
        let (value, moving) = self.motion.borrow_mut().ease(part, id.code(), to, ms, area, Instant::now());
        if moving {
            let _ = self.frames.send(());
        }
        value
    }

    pub fn corner_radius(&self) -> f32 {
        self.glide(Part::Corners, Id::Corners, self.settings.corners as f32, 300, SCREEN)
    }

    /// How far a control has moved toward a state, from 0 to 1.
    fn ease(&self, part: Part, id: Id, on: bool, ms: u64, area: Rect) -> f32 {
        self.glide(part, id, on as u32 as f32, ms, area)
    }

    pub fn draw(&self, pen: &Pen, area: Rect) {
        let theme = self.theme;
        let window = rect(0.0, -TOP, WIDTH, HEIGHT + TOP);
        let tint = if self.glass { self.settings.tint * 255 / 100 } else { 0xff };
        pen.fill(window, 0.0, Fill::Color(theme.paper & 0xffffff00 | tint));

        let shown = self.glide(Part::Page, Id::Page, 1.0, 280, window);
        // The title and the lower controls stay in place between the keyboard and the sounds.
        let steady = self.view != View::Settings && self.from != View::Settings;
        if shown < 1.0 {
            let paper = (!self.glass).then_some(theme.paper);
            let forward = if self.view == View::Keys { -1.0 } else { 1.0 };
            let (x, y) = if steady { (0.0, 26.0 * forward) } else { (56.0 * forward, 0.0) };
            // Both pages move together. The old one is mostly gone before the new one is clear, so their words never mix.
            let (old, new) = ((1.0 - shown * 1.8).max(0.0), ((shown - 0.2) / 0.8).max(0.0));
            for (view, is_old, strength, by) in [(self.from, true, old, -shown), (self.view, false, new, 1.0 - shown)] {
                pen.picture((self.turn, is_old), paper, strength, (x * by, y * by), |pen| {
                    self.draw_page(pen, view, window);
                    if !steady {
                        self.draw_shared(pen, view, window);
                    }
                });
            }
        } else {
            pen.forget_pictures();
            self.draw_page(pen, self.view, area);
        }
        if steady || shown >= 1.0 {
            self.draw_shared(pen, self.view, area);
        }

        self.draw_frame(pen, theme, area);
        let items = self.items();
        let buttons = items.iter().filter(|item| matches!(item.id, Id::Minimize | Id::Close));
        buttons.filter(|item| near(item.id, item.area, area)).for_each(|item| self.draw_item(pen, theme, item));
        if let Some(focus) = self.focus.and_then(|id| items.iter().find(|item| item.id == id)) {
            let row = self.view == View::Sounds && focus.id.in_row();
            let (late, space) = if row { (self.late(), CONTENT.inset(-4.0, -4.0, -4.0, -4.0)) } else { (0.0, window) };
            pen.clip(space, || pen.outline(focus.area.inset(-3.0, late - 3.0, -3.0, -3.0 - late), 10.0, ACCENT, 2.0));
        }
        // A quiet edge in the theme's own color. The corners follow Windows 11.
        pen.outline(window, 8.0, theme.line, 1.0);
    }

    /// The lines below the title, and the controls beside it.
    fn draw_frame(&self, pen: &Pen, theme: &Theme, area: Rect) {
        for y in [66.0, 68.0] {
            pen.fill(rect(30.0, y, 720.0, 1.0), 0.0, Fill::Color(theme.ink & 0xffffff00 | 0xb0));
        }
        let items = if self.shown.get().is_some() { self.items_of(View::Keys) } else { self.items() };
        let frame = items.iter().filter(|item| matches!(item.id, Id::Page | Id::Power | Id::Back));
        frame.filter(|item| near(item.id, item.area, area)).for_each(|item| self.draw_item(pen, theme, item));
    }

    /// The title, and the controls below the keyboard and the sounds.
    fn draw_shared(&self, pen: &Pen, view: View, area: Rect) {
        let theme = self.theme;
        if view == View::Settings {
            return pen.path(include_str!("settings-title.txt"), (84.0, 14.0), (106.0, 44.0), Fill::Color(theme.ink));
        }
        if view == View::Sounds {
            // The name stays, and the way back takes the place of the logo.
            for x in [84.0, 143.7] {
                pen.path(include_str!("khot.txt"), (x, 10.5), (60.0, 44.0), Fill::Color(theme.ink));
            }
        } else {
            self.draw_title(pen, theme);
        }
        let deck = rect(30.0, 471.0, 720.0, 62.0);
        pen.fill(deck.inset(0.0, 1.0, 0.0, -2.0), 12.0, Fill::Color(0x00000018));
        self.card(pen, deck, 12.0);
        if self.knob(view).is_none() {
            pen.line(TABS[0].1, (468.0, 492.0), 1.0, theme.secondary, 1.5);
            let percent = format!("{}%", self.settings.volume);
            pen.text(&percent, rect(634.0, 481.0, 42.0, 42.0), 13.0, 400, Align::Left, theme.secondary);
        }

        for item in self.items_of(view).iter().filter(|item| item.area.y > deck.y && near(item.id, item.area, area)) {
            if matches!(item.id, Id::Previous | Id::Next | Id::Voice | Id::Play | Id::Favorites | Id::Volume | Id::Flag(_)) || view == View::Keys {
                self.draw_item(pen, theme, item);
            }
        }
    }

    /// The logo types its own name: each time its key goes down, a sound leaves it and a word comes out.
    fn draw_title(&self, pen: &Pen, theme: &Theme) {
        let left = LOGO_TIME * (1.0 - self.logo_from);
        let value = self.glide(Part::Logo, Id::Logo, 1.0, (left * 1000.0) as u64, LOGO.inset(-6.0, -4.0, 0.0, 2.0));
        self.draw_logo_name(pen, theme, value);
    }

    fn draw_logo_name(&self, pen: &Pen, theme: &Theme, value: f32) {
        // Everything below counts seconds, so the easing of the glide is taken back.
        let time = if value >= 1.0 { f32::MAX } else { LOGO_TIME * (1.0 - (1.0 - value).cbrt()) };
        let since = |start: f32, long: f32| ((time - start) / long).clamp(0.0, 1.0);
        let calm = |share: f32| 1.0 - (1.0 - share).powi(3);

        let key = rect(LOGO.x + 2.0, LOGO.y + 3.0, 46.0, 46.0);
        let middle = (key.x + key.w / 2.0, key.y + key.h / 2.0);
        let here = since(0.0, 0.32);
        pen.faded((here * 3.0).min(1.0), || {
            for start in LOGO_PRESSES {
                let away = since(start, 0.5);
                if away > 0.0 && away < 1.0 {
                    let out = 11.0 * calm(away);
                    let ring = key.inset(1.0 - out, 1.0 - out, 1.0 - out, 2.0 - out);
                    pen.outline(ring, 10.0 + out, BRIGHT & 0xffffff00 | ((1.0 - away) * 170.0) as u32, 2.0);
                }
            }
            pen.zoomed(middle.0, middle.1, 0.55 + 0.45 * spring(here), || {
                let down = LOGO_PRESSES.map(|start| since(start - 0.06, 0.06) * (1.0 - calm(since(start + 0.05, 0.24))));
                let last = if time >= LOGO_PRESSES[1] { LOGO_PRESSES[1] } else { LOGO_PRESSES[0] };
                let waves = [0.0, 0.09].map(|late| since(last + late, 0.26));
                draw_logo_at(pen, (-key.w / 2.0, -key.h / 2.0), key.w, down[0].max(down[1]), waves);
            });
        });
        // Both words are the same drawing.
        for (start, x) in LOGO_PRESSES.into_iter().zip([key.x + key.w + 12.0, key.x + key.w + 12.0 + 59.72]) {
            let come = since(start, 0.36);
            if come > 0.0 {
                let ink = mix(BRIGHT, theme.ink, (calm(since(start + 0.12, 0.5)) * 256.0) as u32);
                pen.faded((come * 4.0).min(1.0), || {
                    pen.zoomed(x + 30.0 - 20.0 * (1.0 - spring(come)), middle.1 - 2.5, 0.78 + 0.22 * spring(come), || {
                        pen.path(include_str!("khot.txt"), (-30.0, -22.0), (60.0, 44.0), Fill::Color(ink));
                    });
                });
            }
        }
    }

    fn draw_page(&self, pen: &Pen, view: View, area: Rect) {
        let theme = self.theme;
        let items = self.items_of(view);
        let draw = |fits: fn(Id) -> bool| {
            items.iter().filter(|item| fits(item.id) && near(item.id, item.area, area)).for_each(|item| self.draw_item(pen, theme, item));
        };
        match view {
            View::Keys => self.draw_front(pen, theme, &items, area),
            View::Sounds => {
                draw(|id| matches!(id, Id::Kind(_)));
                self.draw_sounds(pen, theme, &items, area);
            }
            View::Settings => {
                for (name, first) in GROUPS {
                    let area = tab_area(first);
                    pen.text(name, rect(area.x + 12.0, area.y - 24.0, area.w - 12.0, 20.0), 11.5, 600, Align::Left, theme.secondary);
                }
                draw(|id| matches!(id, Id::Tab(_)));
                self.arriving(pen, |pen| {
                    self.draw_settings(pen, theme, area);
                    draw(|id| !matches!(id, Id::Tab(_) | Id::Minimize | Id::Close | Id::Page | Id::Power));
                });
            }
        }
    }

    /// What a tab brought in rises into place.
    fn arriving(&self, pen: &Pen, draw: impl FnOnce(&Pen)) {
        let fresh = self.glide(Part::Fresh, Id::Page, 1.0, 200, CONTENT.inset(-4.0, -4.0, -4.0, -90.0));
        pen.faded(fresh, || pen.shifted(0.0, 14.0 * (1.0 - fresh), || draw(pen)));
    }

    /// How far below their places the sounds still are while they scroll.
    fn late(&self) -> f32 {
        self.offset - self.glide(Part::Scroll, Id::Scroll, self.offset, 220, CONTENT)
    }

    /// A raised area. On glass it lets a little through.
    fn card(&self, pen: &Pen, area: Rect, radius: f32) {
        pen.fill(area, radius, Fill::Color(self.theme.panel & 0xffffff00 | if self.glass { 0xa0 } else { 0xff }));
        pen.outline(area, radius, self.theme.line, 1.0);
    }

    /// What the user has to know now.
    fn news(&self) -> Option<String> {
        let quiet = || self.quiet_now().map(|app| format!("Staying quiet in {}.", app_label(app)));
        self.notice.clone().or_else(quiet)
    }

    fn draw_sounds(&self, pen: &Pen, theme: &Theme, items: &[Item], area: Rect) {
        let late = self.late();
        pen.clip(CONTENT, || {
            self.arriving(pen, |pen| {
                pen.shifted(0.0, late, || {
                    for item in items.iter().filter(|item| item.id.in_row()) {
                        let place = item.area.inset(0.0, late, 0.0, -late);
                        if place.touches(&CONTENT) && near(item.id, place, area) {
                            self.draw_item(pen, theme, item);
                        }
                    }
                });
                if items.iter().all(|item| !matches!(item.id, Id::Row(_))) {
                    let text = match self.kind {
                        MINE => "Use any sound file, or a sound pack made for Mechvibes.",
                        _ => "Click the star beside a sound to keep it here.",
                    };
                    pen.text(text, CONTENT, 13.0, 400, Align::Center, theme.secondary);
                }
            });
            if let Some(text) = self.news() {
                draw_note(pen, theme, 412.0, &text);
            }
            if let Some(thumb) = self.thumb(self.offset - late) {
                pen.fill(rect(thumb.x, CONTENT.y, thumb.w, CONTENT.h), 3.0, Fill::Color(theme.line & 0xffffff00 | 0x60));
                pen.fill(thumb, 3.0, Fill::Color(if self.active == Some(Id::Scroll) { theme.secondary } else { theme.hover_edge }));
            }
        });
    }

    fn draw_settings(&self, pen: &Pen, theme: &Theme, part: Rect) {
        let titled = |area: Rect, width: f32, title: &str, detail: &str| {
            self.card(pen, area, 10.0);
            let text = rect(area.x + 16.0, area.y + area.h / 2.0 - 19.0, width, 19.0);
            pen.text(title, text, 13.5, 600, Align::Left, theme.ink);
            pen.text(detail, text.inset(0.0, 20.0, 0.0, -18.0), 12.0, 400, Align::Left, theme.secondary);
        };
        for (title, card, _) in switch_cards(self.tab) {
            pen.text(title, rect(card.x, card.y - 28.0, 300.0, 22.0), 14.0, 700, Align::Left, theme.ink);
            self.card(pen, card, 12.0);
            for row in 1..(card.h / FLAG_HEIGHT) as usize {
                pen.fill(rect(card.x + 50.0, flag_area(card, row).y, card.w - 66.0, 1.0), 0.0, Fill::Color(theme.line));
            }
        }
        match self.tab {
            STROKES | POINTER => self.draw_stage(pen, theme, part),
            LOOK => {
                for (y, text) in [(82.0, "Look"), (280.0, "Keyboard")] {
                    pen.text(text, rect(CONTENT.x, y, 200.0, 22.0), 14.0, 700, Align::Left, theme.ink);
                }
                titled(SIZE, 210.0, "Window size", if cfg!(windows) { "Or drag an edge of the window" } else { "Everything grows with it" });
                let size = self.settings.size;
                let chosen = (0..SIZES.len()).min_by_key(|&i| SIZES[i].1.abs_diff(size)).unwrap_or(0);
                self.draw_segments(pen, theme, SIZE_CHOICES, Id::Size(0), (chosen as u32, SIZES.len()));
            }
            APPEARANCE => {
                for (y, text) in [(82.0, "Theme"), (304.0, "Background")].into_iter().take(if cfg!(windows) { 2 } else { 1 }) {
                    pen.text(text, rect(CONTENT.x, y, 200.0, 22.0), 14.0, 700, Align::Left, theme.ink);
                }
                let row = rect(CONTENT.x, 430.0, CONTENT.w, 56.0);
                if self.glass {
                    titled(row, 300.0, "Tint", "How much of the theme's color covers it");
                    let percent = format!("{}%", self.settings.tint);
                    pen.text(&percent, rect(690.0, TINT.y, 44.0, TINT.h), 13.0, 400, Align::Right, theme.secondary);
                } else if self.settings.backdrop > 0 && !self.transparency {
                    titled(row, 280.0, "Transparency is off in Windows", "Every background looks solid until you turn it on");
                } else if self.settings.backdrop > 0 {
                    titled(row, 500.0, "This needs Windows 11 22H2", "The background stays solid on this version");
                }
            }
            QUIET_APPS => {
                let detail = match self.settings.quiet.len() {
                    QUIET_LIMIT => "The list is full. Click an app to remove it.",
                    _ => "KhotKhot is silent while one of these is in front",
                };
                titled(QUIET_LIST, 290.0, "Quiet apps", detail);
                if self.settings.quiet.is_empty() {
                    let text = "No quiet apps yet. Use an app, then come back here to add it.";
                    pen.text(text, rect(CONTENT.x, QUIET_LIST.y + 70.0, CONTENT.w, 40.0), 13.0, 400, Align::Center, theme.secondary);
                }
            }
            SCREENS => {
                titled(rect(CONTENT.x, CONTENT.y, CONTENT.w, 56.0), 300.0, "Rounded screen corners", "A softer edge around everything on your screens");
                let size = if self.settings.corners == 0 { "Off".into() } else { format!("{} px", self.settings.corners) };
                pen.text(&size, rect(690.0, CORNERS.y, 44.0, CORNERS.h), 13.0, 400, Align::Right, theme.secondary);
                self.card(pen, rect(CONTENT.x, 146.0, CONTENT.w, 226.0), 12.0);
                pen.fill(SCREEN.inset(-7.0, -7.0, -7.0, -7.0), 8.0, Fill::Color(0x000000ff));
                // Larger than on a real screen, where the difference would be too small to see.
                pen.fill(SCREEN, self.corner_radius(), Fill::Down(theme.case, 0.0));
                let window = rect(SCREEN.x + 74.0, SCREEN.y + 30.0, 140.0, 86.0);
                pen.fill(window, 6.0, Fill::Color(theme.paper));
                pen.fill(rect(window.x + 12.0, window.y + 14.0, 60.0, 5.0), 2.5, Fill::Color(theme.ink));
                for y in [30.0, 42.0, 54.0] {
                    pen.fill(rect(window.x + 12.0, window.y + y, 116.0 - y / 2.0, 4.0), 2.0, Fill::Color(theme.line));
                }
            }
            ABOUT => {
                self.card(pen, rect(CONTENT.x, CONTENT.y, CONTENT.w, 164.0), 12.0);
                draw_logo(pen, (222.0, 97.0), 46.0);
                let line = |x, y, text, size, weight, ink| pen.text(text, rect(x, y, 440.0, 24.0), size, weight, Align::Left, ink);
                line(284.0, 97.0, concat!("KhotKhot ", env!("CARGO_PKG_VERSION")), 15.0, 700, theme.ink);
                line(284.0, 119.0, if cfg!(windows) { "Keyboard sounds for every Windows program, built with Rust" } else { "Keyboard sounds for every program, built with Rust" }, 13.0, 400, theme.secondary);
                pen.path(HEART, (222.0, 215.0), (12.0, 11.0), Fill::Color(BRIGHT));
                // Other fonts are wider, and must stay in front of the name.
                let width = if cfg!(windows) { 440.0 } else { 72.0 };
                pen.text("KhotKhot by", rect(242.0, 208.0, width, 24.0), 13.0, 400, Align::Left, theme.secondary);
                self.card(pen, UPDATES, 12.0);
                line(222.0, 269.0, "Updates", 13.5, 600, theme.ink);
                pen.text(&update_text(), rect(222.0, 290.0, 344.0, 20.0), 12.0, 400, Align::Left, theme.secondary);
                pen.fill(rect(222.0, 318.0, 512.0, 1.0), 0.0, Fill::Color(theme.line));
                let (title, detail) = match (self.settings.updates, update::OWN) {
                    (false, _) => ("Only when you ask", "KhotKhot never looks by itself"),
                    (true, false) => ("By itself", "Looks once a day, and restarts while you are away"),
                    (true, true) => ("By itself", "Looks once a day, and tells you"),
                };
                line(222.0, 324.0, title, 13.0, 400, theme.ink);
                pen.text(detail, rect(222.0, 344.0, 288.0, 20.0), 12.0, 400, Align::Left, theme.secondary);
                self.draw_segments(pen, theme, MODES, Id::Updates(false), (self.settings.updates as u32, 2));
            }
            _ => {}
        }
        if self.tab == APP {
            let detail = match hook::locked() {
                0 => "Holds back every key for a minute while you wipe".into(),
                left => format!("Keys come back in {left} s, or when you click Unlock"),
            };
            draw_row(pen, theme, clean_area(), BROOM, theme.secondary, "Clean the keyboard", &detail);
        }
    }

    /// What can be chosen gives way a little while the mouse holds it. Buttons and keys go down by themselves.
    fn draw_item(&self, pen: &Pen, theme: &Theme, item: &Item) {
        let gives = matches!(item.kind, Kind::Radio(_) | Kind::Tab(_) | Kind::Row(_)) || matches!(item.id, Id::Star(_) | Id::Import | Id::Unquiet(_) | Id::Link(_));
        if !gives {
            return self.draw_steady(pen, theme, item);
        }
        let area = item.area;
        let held = self.active == Some(item.id) && self.hover == Some(item.id);
        let give = self.ease(Part::Press, item.id, held, if held { 60 } else { 180 }, area);
        let (x, y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
        // The same two pixels for small and large ones.
        pen.zoomed(x, y, 1.0 - 4.0 * give / area.w, || pen.shifted(-x, -y, || self.draw_steady(pen, theme, item)));
    }

    fn draw_steady(&self, pen: &Pen, theme: &Theme, item: &Item) {
        let area = item.area;
        let down = self.active == Some(item.id) && self.hover == Some(item.id);
        let changing = if matches!(item.id, Id::Key(_)) { key_change(0, area) } else { area };
        let hover = self.ease(Part::Hover, item.id, self.hover == Some(item.id), 120, changing);
        let edge = mix(theme.edge, theme.hover_edge, (hover * 256.0) as u32);
        let toggle = |on| self.ease(Part::Travel, item.id, on, 170, area);
        let button = |area: Rect| draw_button(pen, theme, area, hover, down);
        match (item.id, item.kind) {
            (Id::Minimize | Id::Close, _) => {
                let strength = (hover * 255.0) as u32;
                let back = if item.id == Id::Close { 0xc42b1c00 } else { theme.line & 0xffffff00 };
                pen.fill(area, 0.0, Fill::Color(back | strength));
                let ink = if self.in_front { theme.ink } else { theme.secondary };
                let ink = if item.id == Id::Close { mix(ink, WHITE, strength) } else { ink };
                let icon = if item.id == Id::Close { "M0,0 L10,10 M10,0 L0,10" } else { "M0,5 L10,5" };
                pen.line(icon, (area.x + 18.0, area.y + area.h / 2.0 - 5.0), 1.0, ink, 1.1);
            }
            (Id::Star(_), Kind::Switch(on)) => {
                let ink = mix(theme.secondary, theme.ink, (hover * 256.0) as u32);
                let at = (area.x + area.w / 2.0 - 8.0, area.y + area.h / 2.0 - 8.0);
                if on {
                    pen.path(STAR, at, (16.0, 16.0), Fill::Color(BRIGHT));
                } else {
                    pen.line(STAR, at, 1.0, ink, 1.2);
                }
            }
            (Id::Power, Kind::Switch(on)) => draw_switch(pen, theme, area, toggle(on), true),
            (Id::Flag(Flag::Stereo), Kind::Switch(on)) if area.h < FLAG_HEIGHT => {
                let mark = rect(area.x, area.y + 4.0, 16.0, 16.0);
                if on {
                    pen.fill(mark, 4.0, Fill::Color(BRIGHT));
                    pen.line("M3,8.2 L6.3,11.5 13,4.9", (mark.x, mark.y), 1.0, 0xfffdf8ff, 1.7);
                } else {
                    pen.fill(mark, 4.0, Fill::Color(theme.well));
                    pen.outline(mark, 4.0, theme.box_edge, 1.0);
                }
                pen.text("Stereo", area.inset(22.0, 0.0, -4.0, 0.0), 13.0, 400, Align::Left, theme.secondary);
            }
            (Id::Flag(flag), Kind::Switch(on)) => {
                pen.fill(area.inset(5.0, 5.0, 5.0, 4.0), 8.0, Fill::Color(theme.line & 0xffffff00 | (hover * 80.0) as u32));
                let ink = mix(theme.secondary, theme.ink, (toggle(on) * 256.0) as u32);
                let taken = flag == Flag::Shortcut && on && !self.shortcut_ready;
                let detail = if taken { "Another app already uses this shortcut" } else { CHOICES[flag as usize].detail };
                draw_row(pen, theme, area, FLAG_ICONS[flag as usize], ink, &item.label, detail);
                draw_switch(pen, theme, rect(area.x + area.w - 60.0, area.y + area.h / 2.0 - 12.0, 44.0, 24.0), toggle(on), false);
            }
            (Id::Kind(_) | Id::Tab(_), Kind::Tab(on)) => {
                let lit = toggle(on);
                let strength = lit * 200.0 + hover * (1.0 - lit) * 90.0;
                pen.fill(area, 8.0, Fill::Color(theme.line & 0xffffff00 | strength as u32));
                pen.fill(rect(area.x, area.y + area.h / 2.0 - 8.0 * lit, 3.0, 16.0 * lit), 1.5, Fill::Color(BRIGHT));
                let ink = mix(theme.secondary, theme.ink, (lit.max(hover) * 256.0) as u32);
                let mut left = 14.0;
                match item.id {
                    Id::Tab(i) => {
                        pen.line(TABS[i].1, (area.x + 12.0, area.y + area.h / 2.0 - 9.0), 0.9, ink, 1.4);
                        left = 40.0;
                    }
                    Id::Kind(kind) => {
                        let count = (0..self.voices.len()).filter(|&i| self.is_in(i, kind)).count().to_string();
                        pen.text(&count, area.inset(0.0, 0.0, 12.0, 1.0), 12.0, 400, Align::Right, ink);
                    }
                    _ => {}
                }
                let weight = if on { 600 } else { 400 };
                pen.text(&item.label, area.inset(left, 0.0, 34.0, 1.0), 13.0, weight, Align::Left, ink);
                if item.id == Id::Kind(FAVORITES) {
                    let after = area.x + left + pen.measure(&item.label, 13.0, weight) + 7.0;
                    pen.zoomed(after, area.y + area.h / 2.0 - 7.0, 0.8, || pen.path(STAR, (0.0, 0.0), (16.0, 16.0), Fill::Color(BRIGHT)));
                }
            }
            (Id::Import, _) => {
                pen.fill(area, 9.0, Fill::Color(theme.line & 0xffffff00 | (hover * 120.0) as u32));
                pen.outline(area, 9.0, edge, 1.0);
                pen.line("M5,0 V10 M0,5 H10", (area.x + 18.0, area.y + area.h / 2.0 - 5.0), 1.0, theme.ink, 1.6);
                pen.text(&item.label, area.inset(44.0, 0.0, 10.0, 1.0), 13.0, 600, Align::Left, theme.ink);
            }
            (Id::Forget(_), _) => {
                let ink = mix(theme.secondary, theme.ink, (hover * 256.0) as u32);
                pen.line("M0,0 L8,8 M8,0 L0,8", (area.x + area.w / 2.0 - 4.0, area.y + area.h / 2.0 - 4.0), 1.0, ink, 1.4);
            }
            (Id::Listen(i), _) => {
                let heard = self.is_heard(i);
                let voice = &self.voices[i];
                let lit = if heard { 256 } else { (hover * 256.0) as u32 };
                let (x, y) = (area.x + 23.0, area.y + area.h / 2.0);
                // The picture makes way for the button under the mouse, on the whole row.
                let row = self.ease(Part::Hover, Id::Row(i), self.hover == Some(Id::Row(i)), 120, rect(area.x, area.y, ROW.w, ROW.h));
                let seen = if heard || self.focus == Some(item.id) { 1.0 } else { hover.max(row) };
                if seen < 1.0 {
                    let draw = || draw_sound(pen, rect(x - 15.0, y - 15.5, 30.0, 30.6), &voice.name, voice.kind, 0.0, theme.dark);
                    if seen > 0.0 { pen.faded(1.0 - seen, draw) } else { draw() }
                }
                if seen > 0.0 {
                    pen.faded(seen, || {
                        pen.dot((x, y), 12.0 + hover - down as u32 as f32 * 2.0, mix(theme.line, BRIGHT, lit));
                        let ink = mix(theme.ink, ON_ORANGE, lit);
                        if voice.away.is_some() {
                            pen.line("M5,0 V7 M1.5,4 L5,7.5 8.5,4 M1,10.5 H9", (x - 5.0, y - 5.5), 1.0, ink, 1.5);
                        } else if heard {
                            pen.fill(rect(x - 4.0, y - 4.0, 8.0, 8.0), 1.0, Fill::Color(ink));
                        } else {
                            pen.path("M0,0 L8,4.5 0,9 Z", (x - 3.0, y - 4.5), (8.0, 9.0), Fill::Color(ink));
                        }
                    });
                }
            }
            (Id::Row(i), Kind::Row(chosen)) => {
                // The user's own sounds have one more button.
                let buttons = if self.kind == MINE { 66.0 } else { 38.0 };
                if chosen {
                    pen.fill(area, 9.0, Fill::Color(chosen_row(theme)));
                    pen.outline(area, 9.0, BRIGHT, 1.5);
                    pen.line("M3,8.2 L6.3,11.5 13,4.9", (area.x + area.w - buttons - 16.0, area.y + area.h / 2.0 - 8.0), 1.0, BRIGHT, 1.8);
                } else {
                    self.card(pen, area, 9.0);
                    pen.outline(area, 9.0, theme.hover_edge & 0xffffff00 | (hover * 255.0) as u32, 1.0);
                }
                let name = area.inset(44.0, 0.0, buttons + if chosen { 20.0 } else { 2.0 }, 1.0);
                let voice = &self.voices[i];
                // Types are mixed on some pages, so each row names its own there.
                let kind = (self.kind >= FAVORITES).then(|| KINDS[voice.kind].to_owned());
                let coming = self.fetching.is_some_and(|(fetched, _)| fetched == i);
                let size = voice.away.map(|size| if coming { "Downloading…".into() } else { format!("{} KB to download", size.div_ceil(1024)) });
                let detail: Vec<String> = kind.into_iter().chain(size).collect();
                if !detail.is_empty() {
                    pen.text(&item.label, name.inset(0.0, 4.0, 0.0, 18.0), 13.0, 600, Align::Left, theme.ink);
                    pen.text(&detail.join(" · "), name.inset(0.0, 21.0, 0.0, 4.0), 11.0, 400, Align::Left, theme.secondary);
                } else {
                    pen.text(&item.label, name, 13.0, 600, Align::Left, theme.ink);
                }
            }
            (Id::Theme(_) | Id::Backdrop(_), Kind::Radio(on)) => {
                let face = area.inset(0.0, 0.0, 0.0, 24.0);
                let name = match item.id {
                    Id::Theme(0) => {
                        // System is half light and half dark.
                        draw_preview(pen, &LIGHT, face);
                        pen.clip(rect(area.x + area.w / 2.0, area.y, area.w / 2.0, area.h), || draw_preview(pen, &DARK, face));
                        "System"
                    }
                    Id::Theme(i) => {
                        let (name, look) = &THEMES[i as usize - 1];
                        draw_preview(pen, look, face);
                        name
                    }
                    Id::Backdrop(i) => {
                        // How much of the desktop's picture each material lets through.
                        const DESKTOP: &[Stop] = &[(0.0, 0x3a78d8ff), (0.5, 0x8d5fd3ff), (1.0, 0xf0894dff)];
                        pen.fill(face, 8.0, Fill::Down(DESKTOP, 1.0));
                        let page = face.inset(15.0, 10.0, 15.0, 0.0);
                        let paper = [theme.paper, mix(theme.paper, 0x8d5fd3ff, 40), mix(theme.paper, 0x8d5fd3ff, 95), theme.paper & 0xffffff99][i as usize];
                        pen.clip(face, || {
                            pen.fill(page.inset(0.0, 0.0, 0.0, -8.0), 6.0, Fill::Color(paper));
                            pen.fill(rect(page.x + 10.0, page.y + 11.0, 34.0, 4.0), 2.0, Fill::Color(theme.ink));
                            pen.fill(rect(page.x + 10.0, page.y + 21.0, 62.0, 3.0), 1.5, Fill::Color(theme.secondary));
                            pen.fill(rect(page.x + 10.0, page.y + 29.0, 50.0, 3.0), 1.5, Fill::Color(theme.secondary));
                            pen.fill(rect(page.x + page.w - 22.0, page.y + 10.0, 12.0, 6.0), 3.0, Fill::Color(BRIGHT));
                        });
                        BACKDROPS[i as usize]
                    }
                    _ => return,
                };
                pen.outline(face, 8.0, mix(theme.edge, theme.ink, (hover * 180.0) as u32), 1.0);
                let lit = toggle(on);
                pen.outline(face.inset(-4.0, -4.0, -4.0, -4.0), 11.0, BRIGHT & 0xffffff00 | (lit * 255.0) as u32, 2.0);
                let ink = mix(theme.secondary, theme.ink, (lit.max(hover) * 256.0) as u32);
                pen.text(name, rect(area.x, area.y + area.h - 19.0, area.w, 19.0), 12.0, if on { 600 } else { 400 }, Align::Center, ink);
            }
            (Id::Favorites, _) => {
                let face = button(area);
                let (x, y) = (face.x + face.w / 2.0, face.y + face.h / 2.0);
                // A list with a star.
                pen.line("M9.5,4.5 H18 M12,10 H18 M9.5,15.5 H18", (x - 10.0, y - 10.0), 1.0, theme.ink, 1.7);
                pen.zoomed(x - 11.5, y - 6.0, 0.72, || pen.path(STAR, (0.0, 0.0), (16.0, 16.0), Fill::Color(BRIGHT)));
            }
            (Id::Look(_) | Id::Keyboard(_), Kind::Radio(on)) => {
                let face = area.inset(0.0, 0.0, 0.0, 23.0);
                let name = match item.id {
                    Id::Keyboard(i) => {
                        self.draw_small_keyboard(pen, theme, i as usize, face);
                        KEYBOARDS[i as usize]
                    }
                    Id::Look(i) => {
                        self.draw_look(pen, theme, i as usize, face);
                        LOOKS[i as usize]
                    }
                    _ => return,
                };
                pen.outline(face, 8.0, mix(theme.edge, theme.ink, (hover * 180.0) as u32), 1.0);
                let lit = toggle(on);
                pen.outline(face.inset(-4.0, -4.0, -4.0, -4.0), 11.0, BRIGHT & 0xffffff00 | (lit * 255.0) as u32, 2.0);
                let ink = mix(theme.secondary, theme.ink, (lit.max(hover) * 256.0) as u32);
                pen.text(name, rect(area.x, area.y + area.h - 18.0, area.w, 18.0), 12.5, if on { 600 } else { 400 }, Align::Center, ink);
            }
            (Id::Update, _) => {
                // Orange once there is something to gain.
                let calls = matches!(update::state(), State::Found(_) | State::Ready(_));
                let face = button(area);
                if calls {
                    pen.fill(face, 7.0, Fill::Down(ORANGE, 0.0));
                    pen.fill(face, 7.0, Fill::Color(0xffffff00 | (hover * 30.0) as u32));
                }
                let ink = if calls { ON_ORANGE } else { theme.ink };
                pen.text(&item.label, face.inset(8.0, 0.0, 8.0, 1.0), 13.0, if calls { 600 } else { 500 }, Align::Center, ink);
            }
            (Id::Dial(_) | Id::Choice(..) | Id::Updates(_) | Id::Size(_) | Id::Turn(_) | Id::Part(_) | Id::Paint(_) | Id::Shade(_) | Id::Square | Id::Spot | Id::Replay, _) => {
                self.draw_stage_item(pen, theme, item, hover, toggle);
            }
            (_, Kind::Slider(value, least, most)) => {
                draw_slider(pen, theme, area, (value - least) as f32 / (most - least) as f32, hover);
            }
            (Id::Voice, _) => {
                let face = button(area);
                let voice = &self.voices[self.voice];
                pen.text(&voice.name, face.inset(12.0, 4.0, 58.0, 18.0), 13.0, 600, Align::Left, theme.ink);
                pen.text(KINDS[voice.kind], face.inset(12.0, 20.0, 34.0, 5.0), 11.0, 400, Align::Left, theme.secondary);
                let arrow = if self.view == View::Sounds { "M0,5 L5,0 10,5" } else { "M0,0 L5,5 10,0" };
                pen.line(arrow, (face.x + face.w - 24.0, face.y + 17.0), 1.0, theme.arrow, 1.6);
            }
            (Id::Play, _) => {
                let playing = self.is_heard(self.voice);
                let face = draw_orange(pen, area, 0.0, down || playing);
                let (x, y) = (face.x + 16.0, face.y + 14.0);
                if playing {
                    pen.fill(rect(x, y, 10.0, 10.0), 0.0, Fill::Color(ON_ORANGE));
                } else {
                    pen.path("M1,0 L11,6 1,12 Z", (x, y), (11.0, 12.0), Fill::Color(ON_ORANGE));
                }
            }
            (Id::Logo, _) => {}
            (Id::Previous | Id::Next | Id::Page | Id::Back, _) => {
                let face = button(area);
                let icon = match item.id {
                    Id::Back => "M17 10H3m6-6-6 6 6 6",
                    Id::Previous => "M12.5,5 L7.5,10 12.5,15",
                    Id::Next => "M7.5,5 L12.5,10 7.5,15",
                    _ if self.view == View::Settings && self.shown.get().is_none() => "M17 10H3m6-6-6 6 6 6",
                    _ => "M2,6H9M15,6H18M12,3V9M2,14H5M11,14H18M8,11V17",
                };
                let at = (face.x + face.w / 2.0 - 10.0, face.y + face.h / 2.0 - 10.0);
                pen.line(icon, at, 1.0, theme.ink, 1.7);
            }
            (Id::Quiet | Id::Transparency | Id::Clean | Id::Screen | Id::Reset, _) => {
                let face = button(area);
                pen.text(&item.label, face.inset(10.0, 0.0, 10.0, 1.0), 13.0, 500, Align::Center, theme.ink);
            }
            (Id::Link(i), _) if i >= NAMES => {
                let ink = accent_ink(theme);
                pen.text(&item.label, area, 13.0, 600, Align::Left, ink);
                pen.fill(rect(area.x, area.y + 20.0, area.w - 3.0, 1.0), 0.0, Fill::Color(ink & 0xffffff00 | (hover * 255.0) as u32));
            }
            (Id::Link(_), _) => {
                pen.fill(area, 17.0, Fill::Color(mix(theme.panel, theme.line, 150 + (hover * 106.0) as u32)));
                let at = (area.x + 14.0, area.y + 9.5);
                pen.line("M6,2 H3 Q1,2 1,4 V12 Q1,14 3,14 H11 Q13,14 13,12 V9 M9,1 H14 V6 M14,1 L7,8", at, 1.0, theme.ink, 1.4);
                pen.text(&item.label, area.inset(36.0, 0.0, 0.0, 1.0), 13.0, 600, Align::Left, theme.ink);
            }
            (Id::Unquiet(i), _) => {
                let ink = mix(theme.secondary, theme.ink, (hover * 256.0) as u32);
                self.card(pen, area, 9.0);
                pen.outline(area, 9.0, theme.hover_edge & 0xffffff00 | (hover * 255.0) as u32, 1.0);
                pen.text(&app_label(&self.settings.quiet[i]), area.inset(16.0, 0.0, 110.0, 1.0), 13.0, 600, Align::Left, theme.ink);
                pen.text("Remove", area.inset(area.w - 110.0, 0.0, 38.0, 1.0), 12.0, 400, Align::Right, ink);
                pen.line("M0,0 L8,8 M8,0 L0,8", (area.x + area.w - 26.0, area.y + area.h / 2.0 - 4.0), 1.0, ink, 1.4);
            }
            (Id::Key(scan), _) => {
                // The website's timing, with a slower return.
                let down = self.pressed.contains(&scan);
                let travel = self.ease(Part::Travel, item.id, down, if down { 45 } else { 130 }, changing);
                draw_key(pen, theme, &item.label, area, travel, hover);
            }
            _ => {}
        }
    }
}

/// Whether an item needs drawing when `area` changes. Keys stay inside their own bounds.
fn near(id: Id, place: Rect, area: Rect) -> bool {
    let spread = if matches!(id, Id::Key(_)) { 0.0 } else { -5.0 };
    place.inset(spread, spread, spread, spread).touches(&area)
}

/// What the user can do about a new version now.
fn update_button() -> String {
    match update::state() {
        State::Looking => "Looking…".into(),
        State::Bringing(_) => "Downloading…".into(),
        State::Found(_) if update::OWN => "Open its page".into(),
        State::Failed(update::LOCKED) => "Open its page".into(),
        State::Found(release) => format!("Update to {}", release.version),
        State::Ready(_) => "Restart now".into(),
        State::Rest | State::Newest | State::Failed(_) => "Check for updates".into(),
    }
}

pub fn update_text() -> String {
    let megabytes = |release: &update::Release| release.size.div_ceil(1 << 20);
    match update::state() {
        State::Rest => concat!("You have version ", env!("CARGO_PKG_VERSION")).into(),
        State::Looking => "Asking GitHub for the newest version".into(),
        State::Newest => concat!("You have the newest version, ", env!("CARGO_PKG_VERSION")).into(),
        State::Found(release) if update::OWN => format!("Version {} is out. This copy keeps its own sounds.", release.version),
        State::Found(release) => format!("Version {} is out, {} MB", release.version, megabytes(&release)),
        State::Bringing(release) => format!("Version {} is on its way, {} MB", release.version, megabytes(&release)),
        State::Ready(release) => format!("Version {} is installed, and starts after a restart", release.version),
        State::Failed(reason) => reason.into(),
    }
}

/// A small window in a theme's own colors.
fn draw_preview(pen: &Pen, look: &Theme, area: Rect) {
    pen.fill(area, 8.0, Fill::Color(look.paper));
    let case = area.inset(13.0, 11.0, 13.0, 11.0);
    pen.fill(case, 5.0, Fill::Down(look.case, 0.0));
    let width = (case.w - 8.0) / 6.0;
    for (row, column) in (0..3).flat_map(|row| (0..6).map(move |column| (row, column))) {
        let key = rect(case.x + 4.0 + width * column as f32, case.y + 4.0 + 9.0 * row as f32, width - 1.5, 7.5);
        let cap = if column % 5 == 0 { &look.modifier } else { &look.key };
        pen.fill(key, 2.0, Fill::Color(if (row, column) == (1, 5) { BRIGHT } else { cap.top[1].1 }));
    }
}

/// Orange that can be read as text.
const fn accent_ink(theme: &Theme) -> u32 {
    if theme.dark { 0xff8a4aff } else { 0xad3a05ff }
}

/// The row of the sound in use.
const fn chosen_row(theme: &Theme) -> u32 {
    mix(theme.panel, BRIGHT, 30)
}

/// `share` is from 0 to 1.
fn draw_slider(pen: &Pen, theme: &Theme, area: Rect, share: f32, hover: f32) {
    let track = rect(area.x, area.y + 9.0, area.w, 6.0);
    let x = area.x + 9.0 + (area.w - 18.0) * share;
    pen.fill(track, 3.0, Fill::Color(theme.line));
    pen.fill(rect(track.x, track.y, x - track.x, 6.0), 3.0, Fill::Across(&[(0.0, ACCENT), (1.0, 0xff813eff)]));
    let size = 9.0 + hover * 1.5;
    let thumb = rect(x - size, area.y + 12.0 - size, size * 2.0, size * 2.0);
    pen.fill(thumb, 6.0, Fill::Down(IVORY, 0.0));
    pen.outline(thumb, 6.0, 0xc4b9a7ff, 1.0);
}

/// The extension's on and off switch. The small one has no words.
fn draw_switch(pen: &Pen, theme: &Theme, area: Rect, travel: f32, words: bool) {
    let on = travel > 0.5;
    let (radius, gap) = if words { (10.0, 4.0) } else { (8.0, 3.0) };
    if travel < 1.0 {
        pen.fill(area, radius, Fill::Down(CHARCOAL, 0.0));
    }
    pen.faded(travel, || pen.fill(area, radius, Fill::Down(ORANGE, 0.0)));
    pen.outline(area, radius, if on || !theme.dark { 0x00000055 } else { theme.hover_edge }, 1.0);
    pen.glint(area.inset(1.0, 1.0, 1.0, 1.0), radius - 1.0, 0xffffff33);
    let width = if words { 30.0 } else { 18.0 };
    let x = area.x + gap + (area.w - gap * 2.0 - width) * travel;
    let knob = rect(x, area.y + gap, width, area.h - gap * 2.0);
    pen.fill(knob.inset(0.0, 1.0, 0.0, -1.0), radius - 3.0, Fill::Color(0xb9ac97ff));
    pen.fill(knob, radius - 3.0, Fill::Down(IVORY, 0.0));
    if words {
        let (text, x, ink) = if on { ("ON", area.x + 4.0, ON_ORANGE) } else { ("OFF", area.x + 34.0, 0xffffffff) };
        pen.text(text, rect(x, area.y, 38.0, area.h - 1.0), 11.0, 700, Align::Center, ink);
    }
}

fn draw_logo(pen: &Pen, at: (f32, f32), size: f32) {
    draw_logo_at(pen, at, size, 0.0, [1.0; 2]);
}

/// The same drawing as `khotkhot.ico`, on its grid of 256. `travel` is 1 while the key is down, and the waves come out of the letter.
fn draw_logo_at(pen: &Pen, (x, y): (f32, f32), size: f32, travel: f32, waves: [f32; 2]) {
    const FACE: &[Stop] = &[(0.0, 0x4a4845ff), (1.0, 0x2b2a28ff)];
    const LETTER: (u32, f32) = (0xfff6e8ff, 25.0);
    const WAVE: (u32, f32) = (0xff6a22ff, 19.0);
    let unit = size / 256.0;
    let part = |height: f32| rect(x + 6.0 * unit, y + 6.0 * unit, 244.0 * unit, height * unit);
    pen.fill(part(244.0), 54.0 * unit, Fill::Color(0x171615ff));
    let y = y + 26.0 * unit * travel;
    let cap = rect(x + 6.0 * unit, y + 6.0 * unit, 244.0 * unit, 212.0 * unit);
    pen.fill(cap, 54.0 * unit, Fill::Down(FACE, 0.0));
    pen.outline(cap, 54.0 * unit, 0xffffff29, 5.0 * unit);
    let letter = [(66.0, 58.0), (66.0, 166.0), (128.0, 58.0), (128.0, 166.0)];
    for (path, ends, (color, width), here) in [
        ("M66 58V166M128 58L82 112L128 166", &letter[..], LETTER, 1.0),
        ("M158 82Q178 112 158 142", &[(158.0, 82.0), (158.0, 142.0)], WAVE, waves[0]),
        ("M188 60Q222 112 188 164", &[(188.0, 60.0), (188.0, 164.0)], WAVE, waves[1]),
    ] {
        pen.faded(here, || {
            let x = x - 26.0 * unit * (1.0 - here).powi(2);
            pen.line(path, (x, y), unit, color, width * unit);
            // Lines end flat, so dots round them.
            ends.iter().for_each(|(left, top)| pen.dot((x + left * unit, y + top * unit), width / 2.0 * unit, color));
        });
    }
}

/// The sign on the command key of a Mac.
pub const COMMAND: &str = "M7,7 H13 V13 H7 Z M7,7 H5 Q3,7 3,5 3,3 5,3 7,3 7,5 V7 M13,7 V5 Q13,3 15,3 17,3 17,5 17,7 15,7 H13 M13,13 H15 Q17,13 17,15 17,17 15,17 13,17 13,15 V13 M7,13 V15 Q7,17 5,17 3,17 3,15 3,13 5,13 H7";

/// What a Mac writes on the keys that have more than a letter. Backspace is called delete there, and Enter return.
fn mac_word(name: &str) -> Option<&'static str> {
    let word = match name {
        _ if !keys::MAC => return None,
        "ctrlLeft" | "ctrlRight" => "control",
        "optionLeft" | "optionRight" => "option",
        "command" | "commandRight" => "command",
        "backspace" => "delete",
        "enter" => "return",
        "capsLock" => "caps lock",
        _ => return None,
    };
    Some(word)
}

fn draw_key(pen: &Pen, theme: &Theme, name: &str, area: Rect, travel: f32, hover: f32) {
    let (cap, ink) = match name {
        "enter" | "backspace" => (&ACCENT_CAP, 0xfff6e6ff),
        "space" => (&theme.key, theme.ink),
        _ if name.len() > 1 => (&theme.modifier, theme.ink),
        _ => (&theme.key, theme.ink),
    };
    pen.fill(area, 6.0, Fill::Color(theme.key_hole));
    // The cap travels down inside the key's own bounds.
    pen.clip(area, || {
        let area = rect(area.x, area.y + 8.0 * travel, area.w, area.h);
        pen.fill(area, 6.0, Fill::Across(cap.side));
        pen.clip(rect(area.x, area.y + 17.0, area.w, area.h - 17.0), || {
            pen.fill(area.inset(1.0, 11.0, 1.0, 0.0), 6.0, Fill::Down(cap.front, 0.0));
        });
        let face = area.inset(4.0, 2.0, 4.0, area.h * 0.28);
        pen.fill(face, 7.0, Fill::Down(cap.top, 0.08));
        pen.fill(face, 7.0, Fill::Color(0xffffff00 | (hover * 24.0) as u32));
        pen.glint(face, 7.0, theme.key_glint);

        draw_legend(pen, name, face, ink, Some(theme.home));
    });
}

/// What is written on a key. `home` colors the bars on F and J.
fn draw_legend(pen: &Pen, name: &str, face: Rect, ink: u32, home: Option<u32>) {
        let icon = match name {
            "enter" | "backspace" if keys::MAC => "",
            "enter" => "M17 4v8H4.5M8 7l-5 5 5 5",
            "backspace" => "M7 4H18V16H7L1.5 10ZM10 8l4 4m0-4-4 4",
            "ctrlLeft" | "ctrlRight" if keys::MAC => "M5 12l5-5 5 5",
            "optionLeft" | "optionRight" if keys::MAC => "M3 5h4.5l5 10H17M12.5 5H17",
            "command" | "commandRight" if keys::MAC => COMMAND,
            "arrLeft" => "M17 10H3m6-6-6 6 6 6",
            "arrRight" => "M3 10h14m-6-6 6 6-6 6",
            "arrUp" => "M10 17V3m-6 6 6-6 6 6",
            "arrDown" => "M10 3v14m-6-6 6 6 6-6",
            _ => "",
        };
        if let Some(word) = mac_word(name) {
            // As on the real ones: the word below its sign.
            if !icon.is_empty() {
                pen.line(icon, (face.x + face.w / 2.0 - 6.0, face.y + 1.5), 0.6, ink, 1.5);
            }
            let line = if icon.is_empty() { face } else { face.inset(0.0, 12.0, 0.0, 0.0) };
            return pen.text(word, line, 9.5, 600, Align::Center, ink);
        }
        if !icon.is_empty() {
            let at = (face.x + face.w / 2.0 - 9.0, face.y + face.h / 2.0 - 9.0);
            return pen.line(icon, at, 0.9, ink, 1.7);
        }
        let (text, size, weight) = match name {
            "capsLock" => ("caps", 11.0, 600),
            "shiftLeft" | "shiftRight" => ("shift", 11.0, 600),
            "ctrlLeft" | "ctrlRight" => ("ctrl", 11.0, 600),
            "optionLeft" | "optionRight" => ("alt", 11.0, 600),
            "command" | "commandRight" => (if cfg!(windows) { "win" } else { "super" }, 11.0, 600),
            "space" => return,
            "-" => ("−", 15.0, 700),
            _ if name.len() > 1 => (name, 11.0, 600),
            _ => (name, 15.0, 700),
        };
        pen.text(&if name.len() == 1 { text.to_uppercase() } else { text.into() }, face, size, weight, Align::Center, ink);
        if let Some(home) = home.filter(|_| name == "f" || name == "j") {
            pen.fill(rect(face.x + face.w / 2.0 - 4.5, face.y + face.h - 3.0, 9.0, 1.0), 0.0, Fill::Color(home));
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_is_readable() {
        let light = |color: u32| -> f32 {
            let part = |shift: u32| {
                let value = (color >> shift & 0xff) as f32 / 255.0;
                if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(24) + 0.7152 * part(16) + 0.0722 * part(8)
        };
        let contrast = |a: u32, b: u32| (light(a).max(light(b)) + 0.05) / (light(a).min(light(b)) + 0.05);
        for (name, theme) in &THEMES {
            // Roughly how far the materials stray from their usual grey or white, under the thinnest tint.
            for behind in if theme.dark { [BLACK, 0x484848ff] } else { [0xe0e0e0ff, WHITE] } {
                let back = mix(behind, theme.paper, LEAST_TINT * 256 / 100);
                assert!(contrast(theme.secondary, back) >= 4.5, "{name} on glass {back:x}: {}", contrast(theme.secondary, back));
            }
            assert!(contrast(accent_ink(theme), theme.panel) >= 4.5, "{name} link: {}", contrast(accent_ink(theme), theme.panel));
            for back in [theme.paper, theme.panel, theme.line, chosen_row(theme)] {
                assert!(contrast(theme.ink, back) >= 4.5, "{name} ink on {back:x}");
            }
            for back in [theme.paper, theme.panel, theme.face[0].1, theme.face[1].1, chosen_row(theme)] {
                assert!(contrast(theme.secondary, back) >= 4.5, "{name} secondary on {back:x}: {}", contrast(theme.secondary, back));
            }
            for part in ["k", "tab"] {
                let (tile, ink) = looks::tile(theme, part);
                assert!(contrast(ink, tile) >= 4.5, "{name} tile {part}: {}", contrast(ink, tile));
            }
            for stop in theme.key.top.iter().chain(theme.modifier.top) {
                assert!(contrast(theme.ink, stop.1) >= 4.5, "{name} legend on {:x}: {}", stop.1, contrast(theme.ink, stop.1));
            }
        }
    }

    #[test]
    fn volume_follows_the_mouse() {
        assert_eq!([0.0, VOLUME.x + VOLUME.w / 2.0, WIDTH].map(|x| value_at(VOLUME, 0.0, 200.0, x)), [0, 100, 200]);
        assert_eq!([0.0, TINT.x + TINT.w / 2.0, WIDTH].map(|x| slider_at(Id::Tint, x)), [LEAST_TINT, 70, 100]);
        assert_eq!([0.0, CORNERS.x + CORNERS.w / 2.0, WIDTH].map(|x| slider_at(Id::Corners, x)), [0, LARGEST / 2, LARGEST]);
    }
}
