//! Plays mechanical keyboard sounds for every key typed in Windows.

#![cfg_attr(windows, windows_subsystem = "windows")]

// The same window code runs everywhere. On Linux and the Mac, this stands in for Windows.
#[cfg(unix)]
extern crate port as windows;

mod access;
mod corners;
mod cursor;
mod dials;
mod draw;
#[cfg_attr(unix, path = "unix/front.rs")]
mod front;
#[cfg_attr(unix, path = "unix/hook.rs")]
mod hook;
mod keys;
#[cfg_attr(unix, path = "unix/layer.rs")]
mod layer;
mod library;
mod mechvibes;
mod motion;
mod pack;
mod pointer;
mod settings;
#[cfg_attr(windows, path = "shell/windows.rs")]
#[cfg_attr(unix, path = "shell/unix.rs")]
mod shell;
mod sound;
mod strokes;
mod ui;
mod update;
mod watch;

use access::{Adapter, QueuedEvents};
use corners::Corners;
use dials::Dial;
use draw::{Canvas, Rect, Tools};
use front::PasswordWatch;
use keys::Typist;
use motion::{Motion, Part};
use pack::{FIRST, MINE, Pack, Voice};
use pointer::Pointer;
use settings::{CHOICES, Flag, LEAST_TINT, Settings};
use shell::Tray;
use sound::{Note, Player};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use ui::menu::{self, Menu};
use ui::stage::{Demo, Overlay};
use update::State;
use ui::{ALL, CONTENT, Id, Kind, QUIET_LIMIT, View};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const TRAY: u32 = WM_APP + 2;
const HIDE_MENU: u32 = WM_APP + 11;
const OPEN: u32 = WM_APP + 3;
const HIDE: u32 = WM_APP + 4;
const FRAME: u32 = WM_APP + 5;
/// The size of the window was chosen.
const RESIZE: u32 = WM_APP + 20;
/// A sound has arrived from the web, or has failed to.
const FETCHED: u32 = WM_APP + 6;
const IMPORT: u32 = WM_APP + 7;
const PREVIEW_TIMER: usize = 1;
const LOCK_TIMER: usize = 2;
/// A key on the screen has been there long enough.
const STAGE_TIMER: usize = 3;
const DEMO_TIMER: usize = 4;
/// Runs only with automatic updates.
const UPDATE_TIMER: usize = 5;
/// The sound of the mouse, and its parts in the order of `hook::CLICK`.
const MOUSE: &str = "mouse-razer-orochi-v2";
const PARTS: [&str; 6] = ["left", "right", "middle", "back", "forward", "wheel"];
/// A knob on a keyboard, turned step by step.
const KNOB: &[u8] = include_bytes!("../sounds/parts/volume-knob.zip");
const CLASS: PCWSTR = w!("KhotKhot.Window");

/// A sample that is playing.
struct Preview {
    voice: usize,
    pack: Arc<Pack>,
    /// Keys left to play, each with the wait after it.
    steps: std::vec::IntoIter<(u16, bool, u32)>,
}

pub struct App {
    window: HWND,
    adapter: Adapter,
    /// Accessibility events to send once the app is no longer borrowed.
    events: Vec<QueuedEvents>,
    /// Exists only while the window is open.
    surface: Option<(Tools, Canvas)>,
    dpi: f32,
    corners: Corners,
    /// The keys on the screen, the highlight of the mouse, and their preview in the settings.
    overlay: Option<Overlay>,
    pointer: Option<Pointer>,
    demo: Option<Demo>,
    /// The open part of the page about keys on the screen, the color that is changed there, and its hue, saturation and brightness.
    part: u32,
    paint: usize,
    shade: [u32; 3],
    /// Whether the hook listens to the mouse's buttons, and to its movements.
    hears: (bool, bool),
    /// When automatic updates look for a new version again.
    look_at: Instant,
    /// The user wants the new version at once.
    asked: bool,
    /// The version that a message beside the tray has named.
    told: String,
    /// How much of the logo's animation was over when it started.
    logo_from: f32,
    /// What the cursor on the screen was made from. None while it is the one from Windows.
    worn: Option<[u32; 4]>,
    /// When the last frame of these was drawn.
    staged: Instant,

    settings: Settings,
    player: Player,
    typist: Typist,
    pack: Arc<Pack>,
    mouse: Option<Arc<Pack>>,
    knob: Pack,
    menu: Option<Menu>,
    voices: Vec<Voice>,
    voice: usize,
    passwords: Option<PasswordWatch>,
    /// The program in front, and the last one that the user can silence.
    front: String,
    last_app: Option<String>,

    theme: &'static ui::Theme,
    /// The look of the small copy that is being drawn in the settings.
    shown: Cell<Option<(usize, usize)>>,
    /// The user is dragging an edge of the window.
    #[cfg(windows)]
    sizing: bool,
    /// The window on its way to a chosen size: where it was, where it will be, and since when.
    #[cfg(windows)]
    growing: Option<(RECT, RECT, Instant)>,
    /// The window is see-through, and Windows allows that.
    glass: bool,
    transparency: bool,
    motion: RefCell<Motion>,
    /// Asks for a `FRAME` message at the screen's next refresh.
    frames: Sender<()>,
    view: View,
    /// The page before this one, and how many times the page has changed.
    from: View,
    turn: u32,
    /// The open part of the settings.
    tab: usize,
    /// The type of the listed sounds, and how far they are scrolled.
    kind: usize,
    offset: f32,
    /// Where the mouse holds the scroll bar.
    grip: f32,
    /// The sound that the arrow keys have reached.
    highlight: usize,
    /// Wheel movement that is still too small for a step.
    wheel: i32,
    /// Set by the Tab key only, so that typing after a click changes nothing.
    focus: Option<Id>,
    hover: Option<Id>,
    /// Held by the mouse.
    active: Option<Id>,
    pressed: HashSet<u16>,
    in_front: bool,
    preview: Option<Preview>,
    /// The sound that is on its way from the web, and whether to choose it or only play it.
    fetching: Option<(usize, bool)>,
    /// Something that went wrong, shown until the next action.
    notice: Option<String>,
    shortcut_ready: bool,
    ding_muted: bool,
}

impl App {
    fn new(window: HWND) -> Result<App> {
        let mut settings = Settings::load();
        let voices = pack::voices();
        // The chosen sound may be gone, or still on the web.
        let find = |id: &str| {
            let voice = voices.iter().position(|voice| voice.id == id)?;
            Some((voice, voices[voice].load()?))
        };
        let (voice, pack) = find(&settings.voice).or_else(|| find(FIRST)).expect("the first sound is inside the app");
        settings.voice = voices[voice].id.clone();
        let mut app = App {
            window,
            adapter: Adapter::new(window, false, access::Handler::new(window)),
            events: Vec::new(),
            surface: None,
            dpi: 96.0,
            corners: Corners::default(),
            overlay: None,
            pointer: None,
            demo: None,
            part: 0,
            paint: 0,
            shade: [0; 3],
            hears: (false, false),
            logo_from: 0.0,
            look_at: Instant::now(),
            asked: false,
            told: String::new(),
            worn: None,
            staged: Instant::now(),
            player: Player::start()?,
            typist: Typist::default(),
            pack: Arc::new(pack),
            mouse: None,
            knob: Pack::read("volume-knob", KNOB).expect("the knob is inside the app"),
            menu: None,
            voices,
            voice,
            passwords: None,
            front: String::new(),
            last_app: None,
            theme: settings.colors(),
            shown: Cell::new(None),
            #[cfg(windows)]
            sizing: false,
            #[cfg(windows)]
            growing: None,
            glass: false,
            transparency: true,
            motion: RefCell::new(Motion::new()),
            frames: motion::clock(window, FRAME),
            view: View::Keys,
            from: View::Keys,
            turn: 0,
            tab: 0,
            kind: ALL,
            offset: 0.0,
            grip: 0.0,
            highlight: voice,
            wheel: 0,
            focus: None,
            hover: None,
            active: None,
            pressed: HashSet::new(),
            in_front: false,
            preview: None,
            fetching: None,
            notice: None,
            shortcut_ready: false,
            ding_muted: false,
            settings,
        };
        app.player.controls.volume.store(app.settings.volume, Relaxed);
        for choice in &CHOICES {
            app.apply(choice.flag);
        }
        app.restage();
        app.time_updates();
        Ok(app)
    }

    // Sound

    /// The app in front, when the user asked for silence there.
    fn quiet_now(&self) -> Option<&str> {
        self.settings.quiet.contains(&self.front).then_some(self.front.as_str())
    }

    fn quiet_candidate(&self) -> Option<&str> {
        let app = self.last_app.as_deref().filter(|_| self.settings.quiet.len() < QUIET_LIMIT)?;
        (!self.settings.quiet.iter().any(|name| name == app)).then_some(app)
    }

    /// Why the extras keep the app quiet now, for the page of keys.
    fn hush(&self) -> Option<&'static str> {
        #[cfg(unix)]
        if let Some(trouble) = hook::trouble() {
            return Some(trouble);
        }
        let reason = |flag, reason| self.settings.get(flag) && watch::found(reason);
        if reason(Flag::Calls, watch::CALL) {
            Some("Quiet, because an app is using the microphone.")
        } else if reason(Flag::Music, watch::MUSIC) {
            Some("Quiet, because music or a video is playing.")
        } else if reason(Flag::Headphones, watch::SPEAKERS) {
            Some("Quiet, because no headphones are in use.")
        } else {
            None
        }
    }

    fn silent(&self) -> bool {
        self.settings.paused || self.quiet_now().is_some() || self.hush().is_some()
    }

    fn typed(&mut self, scan: u16, down: bool, time: u32) {
        let silent = self.silent() || (self.settings.get(Flag::Passwords) && front::in_password());
        self.play_key(scan, down, time, silent);
        self.stroke(scan, down);
        self.try_key(scan, down);
    }

    fn play_key(&mut self, scan: u16, down: bool, time: u32, silent: bool) {
        if let keys::VOLUME_UP | keys::VOLUME_DOWN = scan {
            // Each step presses and releases at once, and a held volume key goes on like a knob.
            if down && !silent {
                let part = if scan == keys::VOLUME_UP { "up" } else { "down" };
                self.strike(&self.knob, Some(part), scan, keys::position(scan), true);
            }
            return;
        }
        if let Some(pack) = self.typist.key(scan, down, time, (!silent).then_some(&self.pack)) {
            self.sound(&pack, scan, down);
        }
        // The drawn keyboard does not follow typing in other apps.
        if self.in_front || !down {
            self.show(scan, down);
        }
    }

    /// Plays a mouse button or a step of the wheel. The app's own controls stay silent, because some of them play samples.
    fn clicked(&mut self, button: u16, down: bool, at: POINT) {
        let window = unsafe { GetAncestor(WindowFromPoint(at), GA_ROOT) };
        if let Some(pointer) = &mut self.pointer {
            pointer.press(button, down, &self.settings.dials);
            let _ = self.frames.send(());
        }
        if window == self.window || self.is_menu(window) {
            return;
        }
        if self.settings.dials.on(Dial::Clicks) {
            self.stroke(strokes::MOUSE + button, down);
        }
        // Both ways of the wheel sound the same.
        let button = button.min(5);
        if self.silent() {
            return;
        }
        let (left, width) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN)) };
        let place = (2.0 * (at.x - left) as f32 / width.max(1) as f32 - 1.0).clamp(-1.0, 1.0);
        if let Some(mouse) = &self.mouse {
            self.strike(mouse, PARTS.get(button as usize).copied(), button, place, down);
        }
    }

    fn sound(&self, pack: &Pack, scan: u16, down: bool) {
        self.strike(pack, keys::name(scan), scan, keys::position(scan), down);
    }

    /// `place` is -1 at the left and 1 at the right.
    fn strike(&self, pack: &Pack, name: Option<&str>, scan: u16, place: f32, down: bool) {
        if !down && !self.settings.get(Flag::Release) {
            return;
        }
        // Steps follow each other quickly, so they never repeat one recording. They are softer than keys and buttons.
        let step = matches!(name, Some("wheel" | "up" | "down"));
        let vary = self.settings.get(Flag::Vary);
        let chance = if vary || step { RandomState::new().hash_one(scan) } else { scan as u64 };
        let key = pack.find(name);
        // Some packs have release sounds for only a part of the keys, or for none.
        let up = || if key.up.is_empty() { &pack.find(None).up } else { &key.up };
        let clips = if down { &key.down } else { up() };
        if clips.is_empty() {
            return;
        }
        // A release follows the loudness of its press, and a step that of its pack's usual sound.
        let model = if step { &pack.find(None).down } else { &key.down };
        let press = &model[chance as usize % model.len()];
        self.player.play(Note {
            clip: clips[chance as usize % clips.len()].clone(),
            gain: if down { 1.0 } else { 0.75 } * if self.settings.get(Flag::Even) { pack.gain(press) } else { 1.0 },
            pan: if self.settings.get(Flag::Follow) && self.settings.get(Flag::Stereo) { place * 0.6 } else { 0.0 },
            pitch: if vary { 0.99 + 0.02 * (chance >> 32) as f32 / u32::MAX as f32 } else { 1.0 },
        });
    }

    /// Moves a key on the drawn keyboard.
    fn show(&mut self, scan: u16, down: bool) {
        let changed = if down { self.pressed.insert(scan) } else { self.pressed.remove(&scan) };
        let board = self.board();
        if let Some(area) = ui::key_area(board, scan).filter(|_| changed && self.view == View::Keys) {
            self.redraw(ui::key_change(board, area));
            self.beating().for_each(|area| self.redraw(area));
        }
    }

    /// None, with a notice, when a sound's file is missing or damaged.
    fn load(&mut self, voice: usize) -> Option<Arc<Pack>> {
        let pack = self.voices[voice].load();
        if pack.is_none() {
            self.notice = Some(format!("The file of {} is missing or damaged.", self.voices[voice].name));
            self.refresh();
        }
        pack.map(Arc::new)
    }

    fn play_steps(&mut self, voice: usize, steps: Vec<(u16, bool, u32)>) {
        self.stop_preview();
        if self.voices[voice].away.is_some() {
            return self.fetch(voice, false);
        }
        let pack = if voice == self.voice { Some(self.pack.clone()) } else { self.load(voice) };
        let Some(pack) = pack else { return };
        self.preview = Some(Preview { voice, pack, steps: steps.into_iter() });
        self.refresh();
        self.next_step();
    }

    fn next_step(&mut self) {
        let next = self.preview.as_mut().and_then(|preview| Some((preview.pack.clone(), preview.steps.next()?)));
        match next {
            Some((pack, (scan, down, wait))) => {
                self.sound(&pack, scan, down);
                self.show(scan, down);
                unsafe { SetTimer(self.window, PREVIEW_TIMER, wait, None) };
            }
            None => self.stop_preview(),
        }
    }

    fn stop_preview(&mut self) {
        if self.preview.take().is_some() {
            let _ = unsafe { KillTimer(self.window, PREVIEW_TIMER) };
            self.pressed.clear();
            self.refresh();
        }
    }

    // New versions

    /// After an update, the window comes back where it was.
    fn show_about(&mut self) {
        self.go(View::Settings);
        self.activate(Id::Tab(ui::ABOUT));
    }

    fn time_updates(&self) {
        unsafe {
            if self.settings.updates {
                SetTimer(self.window, UPDATE_TIMER, update::TICK, None);
            } else {
                let _ = KillTimer(self.window, UPDATE_TIMER);
            }
        }
    }

    /// With automatic updates: looks once a day, and restarts into a new version while nobody notices. True when the app should end for that.
    fn update_tick(&mut self) -> bool {
        if matches!(update::state(), State::Ready(_)) {
            let quietly = self.surface.is_none() && hook::locked() == 0 && update::is_away();
            if quietly {
                update::restart_later(true);
            }
            return quietly;
        }
        if Instant::now() >= self.look_at {
            self.look_at = Instant::now() + Duration::from_secs(24 * 60 * 60);
            update::look(self.window);
        }
        false
    }

    /// Goes on after a step of an update. True when the app should end, so that the new version can start.
    fn update_changed(&mut self) -> bool {
        self.refresh();
        if self.view == View::Settings {
            // For screen readers.
            self.notice = Some(ui::update_text());
        }
        match update::state() {
            State::Found(release) if update::OWN && self.settings.updates && !self.in_front && self.told != release.version => {
                self.tell(&format!("KhotKhot {} is out. Find it under Settings > About.", release.version));
                self.told = release.version;
            }
            State::Found(_) if self.settings.updates => update::install(self.window),
            State::Ready(_) if self.asked => {
                update::restart_later(false);
                return true;
            }
            State::Failed(_) => {
                self.asked = false;
                self.look_at = Instant::now() + Duration::from_secs(60 * 60);
            }
            _ => {}
        }
        false
    }

    /// The button about new versions.
    fn update(&mut self) {
        match update::state() {
            State::Found(_) if update::OWN => shell::open(update::PAGE),
            State::Failed(update::LOCKED) => shell::open(update::PAGE),
            State::Found(_) => {
                self.asked = true;
                update::install(self.window);
            }
            State::Ready(_) => {
                self.asked = true;
                // Posted, because the app cannot end while it is in use.
                let _ = unsafe { PostMessageW(self.window, update::CHANGED, WPARAM(0), LPARAM(0)) };
            }
            State::Looking | State::Bringing(_) => {}
            State::Rest | State::Newest | State::Failed(_) => update::look(self.window),
        }
    }

    // Sounds from outside the app

    /// Brings a sound from the web to play it, and to choose it when `choose` is set.
    fn fetch(&mut self, voice: usize, choose: bool) {
        let before = self.fetching.replace((voice, choose));
        if before.is_none_or(|(other, _)| other != voice) {
            let (id, window) = (self.voices[voice].id.clone(), self.window.0 as usize);
            std::thread::spawn(move || {
                let whole = library::fetch(&id);
                let _ = unsafe { PostMessageW(HWND(window as _), FETCHED, WPARAM(voice), LPARAM(whole as isize)) };
            });
        }
        self.refresh();
    }

    fn fetched(&mut self, voice: usize, whole: bool) {
        if whole {
            self.voices[voice].away = None;
        }
        match self.fetching.take_if(|(wanted, _)| *wanted == voice) {
            Some((_, true)) if whole => self.set_voice(voice),
            Some(_) if whole => self.play_steps(voice, sample()),
            Some(_) => self.notice = Some(format!("{} did not download. Check your connection.", self.voices[voice].name)),
            None => {}
        }
        self.refresh();
    }

    /// Lists the user's sounds again, after `chosen` files were picked and those in `added` could be used.
    fn imported(&mut self, chosen: usize, added: &[PathBuf]) {
        self.list_again();
        self.show_kind(MINE);
        if let Some(voice) = added.last().and_then(|file| self.voices.iter().position(|voice| voice.file() == Some(file))) {
            self.set_voice(voice);
        }
        self.notice = match chosen - added.len() {
            0 => None,
            1 => Some("One file is not a sound that KhotKhot can use.".into()),
            some => Some(format!("{some} files are not sounds that KhotKhot can use.")),
        };
        self.refresh();
    }

    fn forget(&mut self, voice: usize) {
        self.stop_preview();
        if let Some(file) = self.voices[voice].file() {
            library::recycle(file);
        }
        self.list_again();
        self.highlight = self.voice;
        self.set_offset(self.offset);
    }

    /// The user's own sounds are last in the list, so the others keep their places.
    fn list_again(&mut self) {
        self.stop_preview();
        self.voices = pack::voices();
        let find = |id: &str| self.voices.iter().position(|voice| voice.id == id);
        if let Some(voice) = find(&self.settings.voice) {
            self.voice = voice;
        } else if let Some((voice, pack)) = find(FIRST).and_then(|voice| Some((voice, self.voices[voice].load()?))) {
            (self.voice, self.pack) = (voice, Arc::new(pack));
            self.settings.voice = FIRST.into();
            self.settings.save();
        }
    }

    // Choices

    fn set_paused(&mut self, paused: bool) {
        self.settings.paused = paused;
        self.settings.save();
        self.apply(Flag::Ding);
        self.tray(Tray::Changed);
        self.refresh();
    }

    fn set_voice(&mut self, voice: usize) {
        if self.voices[voice].away.is_some() {
            return self.fetch(voice, true);
        }
        let Some(pack) = self.load(voice) else { return };
        self.pack = pack;
        self.turn_to(voice);
        (self.voice, self.highlight) = (voice, voice);
        if self.view == View::Sounds {
            if !self.listed().contains(&voice) {
                self.show_kind(self.voices[voice].kind);
            }
            self.reveal();
        }
        self.settings.voice = self.voices[voice].id.clone();
        self.settings.save();
        self.play_steps(voice, sample());
    }

    /// Goes to the next favorite, or the next sound without favorites, and says its name while the window is away.
    fn switch(&mut self, by: isize) {
        let favorites: Vec<usize> = (0..self.voices.len()).filter(|&i| self.is_favorite(i)).collect();
        let next = next_voice(self.voice, by, &favorites, self.voices.len());
        self.set_voice(next);
        if !self.in_front && self.voice == next {
            self.tell(&self.voices[next].name);
        }
    }

    fn set_volume(&mut self, volume: u32) {
        self.settings.volume = volume;
        self.player.controls.volume.store(volume, Relaxed);
        self.redraw(ui::VOLUME_ZONE);
        if let Some(knob) = self.knob(self.view) {
            self.redraw(knob.inset(-6.0, 0.0, -6.0, -20.0));
        }
        self.announce();
        self.refresh_menu();
    }

    fn set_slider(&mut self, id: Id, value: u32) {
        match id {
            Id::Tint => {
                self.settings.tint = value.clamp(LEAST_TINT, 100);
                self.refresh();
            }
            Id::Dial(dial) => self.set_dial(dial, value),
            Id::Shade(i) => self.set_shade(i, value),
            Id::Corners => {
                self.settings.corners = value.min(corners::LARGEST);
                self.round_corners();
                self.refresh();
            }
            _ => self.set_volume(value.min(200)),
        }
    }

    /// Brings the screen's corners one step closer to the chosen radius. Each frame does this again until they are there.
    fn round_corners(&mut self) {
        let radius = self.corner_radius();
        self.corners.show(radius);
    }

    fn nudge(&mut self, id: Id, by: i32) {
        let mut by = by;
        // These have ranges of many sizes. Home and End go all the way.
        if let (Id::Dial(dial), 1..200) = (id, by.abs()) {
            let (least, most) = dials::range(dial);
            by = by.signum() * ((most - least) / 40).max(1) as i32;
        } else if matches!(id, Id::Dial(_) | Id::Shade(_)) && by.abs() >= 200 {
            by *= 5;
        }
        let value = match id {
            Id::Dial(dial) => self.settings.dials.get(dial),
            Id::Shade(i) => self.shade[i],
            Id::Tint => self.settings.tint,
            Id::Corners => self.settings.corners,
            _ => self.settings.volume,
        };
        self.set_slider(id, value.saturating_add_signed(by));
        self.settings.save();
    }

    fn go(&mut self, view: View) {
        if view != self.view {
            let motion = self.motion.get_mut();
            // Going straight back starts from where the pages are.
            let start = if view == self.from { 1.0 - motion.value(Part::Page, Id::Page.code()) } else { 0.0 };
            motion.reset(Part::Page, Id::Page.code(), start);
            self.from = std::mem::replace(&mut self.view, view);
            self.turn += 1;
            if view == View::Sounds {
                self.show_kind(self.kind);
                self.motion.get_mut().reset(Part::Fresh, Id::Page.code(), 1.0);
            }
        }
    }

    /// Moves through the listed sounds, which are in two columns.
    fn move_highlight(&mut self, by: isize) {
        let rows = self.listed();
        if let Some(last) = rows.len().checked_sub(1) {
            let at = rows.iter().position(|i| *i == self.highlight);
            self.highlight = rows[at.map_or(0, |at| at.saturating_add_signed(by).min(last))];
            // Someone who goes through the samples stays on their buttons.
            let listening = matches!(self.focus, Some(Id::Listen(_)));
            self.focus = Some(if listening { Id::Listen(self.highlight) } else { Id::Row(self.highlight) });
            self.reveal();
        }
        self.refresh();
    }

    fn show_kind(&mut self, kind: usize) {
        self.kind = kind;
        let rows = self.listed();
        self.highlight = *rows.iter().find(|i| **i == self.voice).or(rows.first()).unwrap_or(&self.voice);
        self.offset = 0.0;
        self.reveal();
        let motion = self.motion.get_mut();
        motion.reset(Part::Scroll, Id::Scroll.code(), self.offset);
        motion.reset(Part::Fresh, Id::Page.code(), 0.0);
    }

    fn set_offset(&mut self, offset: f32) {
        self.offset = offset.clamp(0.0, (self.rows_height() - CONTENT.h).max(0.0));
        self.redraw(CONTENT);
    }

    /// Scrolls until the highlighted sound is in view.
    fn reveal(&mut self) {
        if let Some(n) = self.listed().iter().position(|i| *i == self.highlight) {
            let row = self.row_area(n);
            let top = row.y + self.offset - CONTENT.y;
            self.set_offset(self.offset.clamp(top + row.h - CONTENT.h, top));
        }
    }

    /// Moves the scroll bar's thumb to the mouse.
    fn drag_thumb(&mut self, y: f32) {
        self.set_offset((y - self.grip - CONTENT.y) / CONTENT.h * self.rows_height());
        self.motion.get_mut().reset(Part::Scroll, Id::Scroll.code(), self.offset);
    }

    /// Turns the mouse wheel over a slider, the keyboard's name or the sounds.
    fn scroll(&mut self, x: f32, y: f32, delta: i32) {
        let slider = self.slider_near(x, y);
        if self.view == View::Sounds && y < CONTENT.y + CONTENT.h {
            // Two rows for each notch.
            return self.set_offset(self.offset - delta as f32 * 0.8);
        }
        // One notch is 120. Touchpads send less at a time.
        let unit = if slider.is_some() { 24 } else { 120 };
        if self.wheel.signum() != delta.signum() {
            self.wheel = 0;
        }
        self.wheel += delta;
        let steps = self.wheel / unit;
        self.wheel -= steps * unit;
        if steps == 0 {
            return;
        }
        match self.item_at(x, y) {
            _ if slider.is_some() => self.nudge(slider.unwrap(), steps),
            Some(Id::Voice | Id::Star(_)) => {
                self.set_voice((self.voice as i32 - steps).rem_euclid(self.voices.len() as i32) as usize);
            }
            _ => {}
        }
    }

    fn toggle(&mut self, flag: Flag) {
        self.settings.set(flag, !self.settings.get(flag));
        self.apply(flag);
        self.refresh();
    }

    /// Puts a choice into effect. The others are read where they matter.
    fn apply(&mut self, flag: Flag) {
        let on = self.settings.get(flag);
        match flag {
            Flag::Stereo => self.player.controls.stereo.store(on, Relaxed),
            Flag::Room => self.player.controls.room.store(on, Relaxed),
            Flag::Ding => self.mute_ding(on && !self.settings.paused),
            Flag::Passwords => self.restage(),
            Flag::Shortcut => self.shortcut_ready = shell::shortcuts(self.window, on),
            Flag::Mouse => {
                let find = || self.voices.iter().find(|voice| voice.id == MOUSE)?.load();
                self.mouse = on.then(find).flatten().map(Arc::new);
                self.restage();
            }
            Flag::Headphones => watch::want(self.window, watch::SPEAKERS, on),
            Flag::Calls => watch::want(self.window, watch::CALL, on),
            Flag::Music => watch::want(self.window, watch::MUSIC, on),
            _ => {}
        }
    }

    fn lock(&mut self, on: bool) {
        hook::lock(on);
        unsafe {
            if on {
                SetTimer(self.window, LOCK_TIMER, 1000, None);
            } else {
                let _ = KillTimer(self.window, LOCK_TIMER);
            }
        }
        self.refresh();
    }

    fn apply_theme(&mut self) {
        self.theme = self.settings.colors();
        self.transparency = settings::transparency();
        self.motion.get_mut().off = !shell::animations();
        self.glass = self.dress();
        self.refresh();
    }

    fn activate(&mut self, id: Id) {
        self.notice = None;
        match id {
            Id::Power => self.set_paused(!self.settings.paused),
            Id::Logo => {
                self.play_logo(ui::LOGO_AGAIN);
                // "Khot, khot", at the same moments.
                let k = keys::scan("k");
                self.play_steps(self.voice, vec![(k, true, 90), (k, false, 290), (k, true, 90), (k, false, 60)]);
            }
            Id::Page => {
                self.stop_preview();
                self.go(if self.view == View::Settings { View::Keys } else { View::Settings });
            }
            Id::Previous => self.set_voice((self.voice + self.voices.len() - 1) % self.voices.len()),
            Id::Next => self.set_voice((self.voice + 1) % self.voices.len()),
            Id::Voice => {
                self.stop_preview();
                self.go(if self.view == View::Sounds { View::Keys } else { View::Sounds });
            }
            Id::Back => self.go(View::Keys),
            Id::Favorites => {
                self.stop_preview();
                match self.view {
                    View::Sounds => self.show_kind(ui::FAVORITES),
                    _ => self.kind = ui::FAVORITES,
                }
                self.go(View::Sounds);
            }
            Id::Row(i) => self.set_voice(i),
            Id::Kind(kind) if kind != self.kind => self.show_kind(kind),
            Id::Tab(tab) if tab != self.tab => {
                self.tab = tab;
                // Each page has a preview of its own.
                self.demo = None;
                self.part = 0;
                self.take_shade();
                self.motion.get_mut().reset(Part::Fresh, Id::Page.code(), 0.0);
            }
            Id::Kind(_) | Id::Tab(_) => {}
            Id::Part(part) => {
                self.part = part;
                self.take_shade();
                self.show_paint();
            }
            Id::Paint(paint) => {
                self.paint = paint;
                self.take_shade();
                self.show_paint();
                self.flash(paint);
            }
            Id::Turn(dial) => {
                self.set_dial(dial, !self.settings.dials.on(dial) as u32);
                self.settings.save();
                if dial == Dial::Shown {
                    self.tray(Tray::Changed);
                }
                if !matches!(dial, Dial::Shown | Dial::Panel | Dial::Cursor | Dial::Everywhere) {
                    self.replay(dial);
                }
            }
            Id::Choice(dial, value) => {
                self.set_dial(dial, value);
                self.settings.save();
                self.take_shade();
                if matches!(dial, Dial::Motion | Dial::From | Dial::To | Dial::Tap | Dial::Arrange | Dial::Case) {
                    self.replay(dial);
                }
            }
            Id::Replay => self.replay(if self.tab == ui::POINTER { Dial::Pointer } else { Dial::Shown }),
            Id::Screen => {
                self.next_screen();
                self.settings.save();
            }
            Id::Reset => {
                self.settings.dials.reset(self.tab == ui::POINTER);
                self.settings.save();
                self.take_shade();
                self.restage();
            }
            Id::Star(i) => {
                let id = &self.voices[i].id;
                if self.is_favorite(i) {
                    self.settings.favorites.retain(|saved| saved != id);
                } else {
                    self.settings.favorites.push(id.clone());
                }
                self.settings.save();
                self.set_offset(self.offset);
            }
            Id::Play if self.is_heard(self.voice) => self.stop_preview(),
            Id::Play => self.play_steps(self.voice, sample()),
            Id::Listen(i) if self.is_heard(i) => self.stop_preview(),
            Id::Listen(i) => self.play_steps(i, sample()),
            // Posted, because its dialog handles messages while it is open.
            Id::Import => unsafe {
                let _ = PostMessageW(self.window, IMPORT, WPARAM(0), LPARAM(0));
            },
            Id::Forget(i) => self.forget(i),
            Id::Volume | Id::Knob | Id::Tint | Id::Corners | Id::Scroll | Id::Open | Id::Quit => {}
            Id::Dial(_) | Id::Shade(_) | Id::Square | Id::Spot => {}
            Id::Backdrop(backdrop) => {
                self.settings.backdrop = backdrop;
                self.settings.save();
                self.apply_theme();
            }
            Id::Look(look) => {
                self.settings.look = look;
                self.settings.save();
            }
            Id::Keyboard(keyboard) => {
                self.settings.keyboard = keyboard;
                self.settings.save();
            }
            Id::Size(i) => {
                self.settings.size = ui::SIZES[i as usize].1;
                self.settings.save();
                // Posted, because the window answers at once.
                let _ = unsafe { PostMessageW(self.window, RESIZE, WPARAM(0), LPARAM(0)) };
            }
            Id::Transparency => shell::open("ms-settings:personalization-colors"),
            Id::Link(i) => shell::open(ui::LINKS[i].1),
            Id::Update => self.update(),
            Id::Updates(on) => {
                self.settings.updates = on;
                self.settings.save();
                self.look_at = Instant::now();
                self.time_updates();
                if on {
                    self.update_tick();
                }
            }
            // Posted, because these come back to this window.
            Id::Minimize => unsafe {
                let _ = PostMessageW(self.window, WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
            },
            Id::Close => unsafe {
                let _ = PostMessageW(self.window, WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            Id::Flag(flag) => self.toggle(flag),
            Id::Clean => self.lock(hook::locked() == 0),
            Id::Theme(theme) => {
                self.settings.theme = theme;
                self.settings.save();
                self.apply_theme();
            }
            Id::Quiet => {
                let app = self.quiet_candidate().map(str::to_owned);
                self.settings.quiet.extend(app);
                self.settings.save();
            }
            Id::Unquiet(i) => {
                self.settings.quiet.remove(i);
                self.settings.save();
            }
            Id::Key(scan) => self.play_steps(self.voice, vec![(scan, true, 95), (scan, false, 10)]),
        }
        // The focused control may be gone.
        if self.focus.is_some_and(|focus| !self.items().iter().any(|item| item.id == focus)) {
            self.focus = Some(if self.view == View::Settings { Id::Page } else { Id::Voice });
        }
        self.want_demo();
        self.refresh();
    }

    // Input

    fn mouse_down(&mut self, x: f32, y: f32) {
        self.focus = None;
        let target = self.item_at(x, y);
        self.active = target;
        match target {
            Some(id) if id.is_dragged() => return self.drag(id, x, y),
            Some(Id::Scroll) => {
                // A press beside the thumb brings its middle to the mouse.
                let thumb = self.thumb(self.offset).unwrap_or(CONTENT);
                self.grip = if y >= thumb.y && y < thumb.y + thumb.h { y - thumb.y } else { thumb.h / 2.0 };
                self.drag_thumb(y);
            }
            Some(Id::Key(scan)) => {
                self.sound(&self.pack, scan, true);
                self.show(scan, true);
            }
            _ => {}
        }
        self.refresh();
    }

    fn mouse_move(&mut self, x: f32, y: f32) {
        if let Some(id) = self.active.filter(|id| id.is_dragged()) {
            return self.drag(id, x, y);
        }
        if self.active == Some(Id::Scroll) {
            return self.drag_thumb(y);
        }
        self.set_hover(self.item_at(x, y).or_else(|| self.slider_near(x, y)));
    }

    /// Plays the logo in the title once, from the beginning or from its first press.
    fn play_logo(&mut self, from: f32) {
        self.logo_from = from;
        self.motion.get_mut().reset(Part::Logo, Id::Logo.code(), 1.0 - (1.0 - from).powi(3));
        self.refresh();
    }

    fn set_hover(&mut self, hover: Option<Id>) {
        if hover != self.hover {
            if hover == Some(Id::Logo) && self.motion.borrow().value(Part::Logo, Id::Logo.code()) >= 1.0 {
                self.play_logo(ui::LOGO_AGAIN);
            }
            if let Some(Id::Paint(paint)) = hover {
                self.flash(paint);
            }
            let before = std::mem::replace(&mut self.hover, hover);
            for item in self.items().iter().filter(|item| Some(item.id) == before || Some(item.id) == hover) {
                self.redraw(item.area);
            }
        }
    }

    /// `at` is None when the press was interrupted.
    fn mouse_up(&mut self, at: Option<(f32, f32)>) {
        let Some(active) = self.active.take() else { return };
        match active {
            Id::Key(scan) => {
                self.sound(&self.pack, scan, false);
                self.show(scan, false);
            }
            _ if active.is_dragged() => {
                self.settings.save();
                self.restage();
                if let Id::Dial(dial @ (Dial::Speed | Dial::Force | Dial::Keys)) = active {
                    self.replay(if dial == Dial::Keys { Dial::Words } else { dial });
                }
            }
            _ if at.and_then(|(x, y)| self.item_at(x, y)) == Some(active) => self.activate(active),
            _ => self.refresh(),
        }
    }

    fn step_back(&mut self) {
        match self.view {
            View::Keys => {}
            View::Sounds => self.activate(Id::Voice),
            View::Settings => self.activate(Id::Page),
        }
    }

    /// Returns false for keys that Windows should handle.
    fn key_down(&mut self, key: VIRTUAL_KEY, shift: bool, alt: bool) -> bool {
        match key {
            VK_ESCAPE if self.view != View::Keys => self.step_back(),
            VK_LEFT if alt => self.step_back(),
            VK_ESCAPE => self.focus = None,
            VK_TAB if !alt => {
                // One stop for all tabs and one for all sounds. The arrow keys move inside them.
                let stop = |item: &ui::Item| match (item.id, item.kind) {
                    (Id::Key(_) | Id::Minimize | Id::Close | Id::Square | Id::Spot, _) => false,
                    (Id::Row(i) | Id::Listen(i) | Id::Star(i) | Id::Forget(i), _) if self.view == View::Sounds => i == self.highlight,
                    (_, Kind::Tab(chosen)) => chosen,
                    _ => true,
                };
                let stops: Vec<Id> = self.items().iter().filter(|item| stop(item)).map(|item| item.id).collect();
                let at = stops.iter().position(|id| Some(*id) == self.focus);
                let next = match (at, shift) {
                    (Some(at), false) => (at + 1) % stops.len(),
                    (None, false) => 0,
                    (at, true) => (at.unwrap_or(0) + stops.len() - 1) % stops.len(),
                };
                self.focus = Some(stops[next]);
                match self.focus {
                    Some(Id::Import) => self.set_offset(0.0),
                    Some(id) if id.in_row() => self.reveal(),
                    _ => {}
                }
            }
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT if matches!(self.focus, Some(Id::Kind(_) | Id::Tab(_) | Id::Part(_))) => {
                // Parts are beside each other, and the others below each other.
                let parts = matches!(self.focus, Some(Id::Part(_)));
                if parts == matches!(key, VK_UP | VK_DOWN) {
                    return false;
                }
                let fits = |item: &&ui::Item| matches!(item.kind, Kind::Tab(_)) && matches!(item.id, Id::Part(_)) == parts;
                let tabs: Vec<Id> = self.items().iter().filter(fits).map(|item| item.id).collect();
                let at = tabs.iter().position(|id| Some(*id) == self.focus).unwrap_or(0);
                let next = tabs[at.saturating_add_signed(if matches!(key, VK_UP | VK_LEFT) { -1 } else { 1 }).min(tabs.len() - 1)];
                self.focus = Some(next);
                self.activate(next);
            }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END if self.view == View::Sounds && self.focus != Some(Id::Volume) => {
                self.move_highlight(match key {
                    VK_LEFT => -1,
                    VK_RIGHT => 1,
                    VK_UP => -2,
                    VK_DOWN => 2,
                    VK_HOME => isize::MIN,
                    _ => isize::MAX,
                });
            }
            VK_RETURN | VK_SPACE => match self.focus {
                Some(id) => self.activate(id),
                None => return false,
            },
            _ => {
                let Some(id) = self.focus.filter(|id| id.is_slider()) else { return false };
                self.nudge(id, match key {
                    VK_LEFT | VK_DOWN => -5,
                    VK_RIGHT | VK_UP => 5,
                    VK_HOME => -200,
                    VK_END => 200,
                    _ => return false,
                });
            }
        }
        self.refresh();
        true
    }

    /// An action from a screen reader.
    fn assist(&mut self, target: u64, action: isize) {
        let Some(id) = self.items().iter().map(|item| item.id).find(|id| id.code() == target) else { return };
        match action {
            access::PRESS => self.activate(id),
            access::FOCUS => {
                self.focus = Some(id);
                if let Id::Row(i) | Id::Listen(i) = id {
                    self.highlight = i;
                    self.reveal();
                }
                self.refresh();
            }
            access::RAISE => self.nudge(id, 5),
            access::LOWER => self.nudge(id, -5),
            value => {
                self.set_slider(id, value.max(0) as u32);
                self.settings.save();
            }
        }
    }

    /// `app` is the program in front, and `own` is whether that is this one.
    fn app_came_forward(&mut self, app: Option<String>, own: bool) {
        self.corners.raise();
        self.raise_stage();
        let Some(app) = app else { return };
        if !own && !front::is_shell(&app) {
            self.last_app = Some(app.clone());
        }
        self.front = app;
        self.refresh();
    }

    // Window

    fn scale(&self) -> f32 {
        self.dpi / 96.0
    }

    fn redraw(&self, area: Rect) {
        if self.surface.is_some() {
            let area = area.inset(-7.0, ui::TOP - 7.0, -7.0, -7.0 - ui::TOP);
            let pixel = |value: f32| (value * self.scale()) as i32;
            let area = RECT {
                left: pixel(area.x),
                top: pixel(area.y),
                right: pixel(area.x + area.w) + 1,
                bottom: pixel(area.y + area.h) + 1,
            };
            let _ = unsafe { InvalidateRect(self.window, Some(&area), false) };
        }
    }

    /// Redraws everything and tells assistive technology what changed.
    fn refresh(&mut self) {
        self.redraw(draw::rect(0.0, -ui::TOP, ui::WIDTH, ui::HEIGHT + ui::TOP));
        self.announce();
        self.refresh_menu();
    }

    fn announce(&mut self) {
        let tree = access::tree(self, self.scale() as f64);
        self.events.extend(self.adapter.update_if_active(|| tree));
    }

    fn paint(&mut self) {
        let mut paint = PAINTSTRUCT::default();
        let mut parts = shell::changed_parts(self.window);
        unsafe { BeginPaint(self.window, &mut paint) };
        let surface = self.surface.take().or_else(|| {
            // A new surface starts empty.
            parts = vec![RECT { left: 0, top: 0, right: i32::MAX / 2, bottom: i32::MAX / 2 }];
            let tools = Tools::new().ok()?;
            let canvas = Canvas::new(&tools, self.window, self.dpi).ok()?;
            Some((tools, canvas))
        });
        if let Some((tools, canvas)) = surface {
            let kept = parts.iter().all(|part| {
                let [x, y, right, bottom] = [part.left, part.top, part.right, part.bottom].map(|edge| edge as f32 / self.scale());
                let area = draw::rect(x, y - ui::TOP, right - x, bottom - y);
                canvas.paint(&tools, area, ui::TOP, self.glass, |pen| self.draw(pen, area))
            });
            self.surface = kept.then_some((tools, canvas));
            if !kept {
                let _ = unsafe { InvalidateRect(self.window, None, false) };
            }
        }
        let _ = unsafe { EndPaint(self.window, &paint) };
    }

    /// The window's next place on the way to its new size. Everything in it is drawn at each size.
    #[cfg(windows)]
    fn grow(&mut self) -> Option<RECT> {
        let (from, to, since) = self.growing?;
        let left = 1.0 - (since.elapsed().as_secs_f32() / 0.26).min(1.0);
        let left = left * left * left;
        let _ = self.frames.send(());
        let at = |from: i32, to: i32| to + ((from - to) as f32 * left).round() as i32;
        Some(RECT { left: at(from.left, to.left), top: at(from.top, to.top), right: at(from.right, to.right), bottom: at(from.bottom, to.bottom) })
    }

    /// The last step makes everything sharp.
    #[cfg(windows)]
    fn grown(&mut self, area: RECT) {
        if self.growing.is_some_and(|(_, to, _)| to == area) {
            self.growing = None;
            self.surface.iter().for_each(|(_, canvas)| canvas.renew());
            self.refresh();
        }
    }

    /// The window size for the current screen.
    fn size(&mut self) -> (i32, i32) {
        unsafe {
            let dpi = GetDpiForWindow(self.window);
            let work = self.work_area();
            // Shrink to fit a small screen.
            let height = ui::TOP + ui::HEIGHT;
            let fit = ((work.bottom - work.top) as f32 / height).min((work.right - work.left) as f32 / ui::WIDTH);
            let scale = (dpi as f32 / 96.0 * self.settings.size as f32 / 100.0).min(fit);
            self.dpi = scale * 96.0;
            ((ui::WIDTH * scale) as i32, (height * scale) as i32)
        }
    }

    fn work_area(&self) -> RECT {
        let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST), &mut monitor) };
        monitor.rcWork
    }

    fn hidden(&mut self) {
        self.stop_preview();
        // The button that unlocks the keys is gone.
        self.lock(false);
        self.pressed.clear();
        (self.view, self.from) = (View::Keys, View::Keys);
        (self.focus, self.hover, self.active) = (None, None, None);
        self.surface = None;
        self.want_demo();
        // A sound that arrives later stays silent.
        (self.fetching, self.notice) = (None, None);
    }

}

/// The sound that is `by` steps from this one in the list of favorites, or in the whole list when there are none.
fn next_voice(voice: usize, by: isize, favorites: &[usize], count: usize) -> usize {
    if favorites.is_empty() {
        return (voice as isize + by).rem_euclid(count as isize) as usize;
    }
    let at = match favorites.binary_search(&voice) {
        Ok(at) => at as isize + by,
        // From between two favorites, a step back goes to the one before.
        Err(after) => after as isize + by.min(0),
    };
    favorites[at.rem_euclid(favorites.len() as isize) as usize]
}

/// The app's name, with Shift held for the capitals.
fn sample() -> Vec<(u16, bool, u32)> {
    let shift = keys::scan("shiftRight");
    let mut steps = Vec::new();
    for (letter, capital) in [("k", true), ("h", false), ("o", false), ("t", false)].repeat(2) {
        let scan = keys::scan(letter);
        if capital {
            steps.extend([(shift, true, 85), (scan, true, 75), (scan, false, 35), (shift, false, 20)]);
        } else {
            steps.extend([(scan, true, 75), (scan, false, 55)]);
        }
    }
    steps
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Does nothing while the app is already in use, which happens when Windows
/// sends a message in the middle of a call that the app made.
fn with<T>(act: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|cell| {
        let (result, events) = {
            let mut app = cell.try_borrow_mut().ok()?;
            let app = app.as_mut()?;
            (act(app), std::mem::take(&mut app.events))
        };
        events.into_iter().for_each(QueuedEvents::raise);
        Some(result)
    })
}

fn open(window: HWND) {
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            // Center on the screen that the user is looking at.
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let _ = SetWindowPos(window, None, cursor.x, cursor.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            if let Some((work, (width, height))) = with(|app| (app.work_area(), app.size())) {
                let x = work.left + (work.right - work.left - width) / 2;
                let y = work.top + (work.bottom - work.top - height) / 2;
                let _ = SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            with(|app| app.play_logo(0.0));
        }
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mouse = |app: &App| {
        let axis = |shift: i32| (lparam.0 >> shift) as i16 as f32 / app.scale();
        (axis(0), axis(16) - ui::TOP)
    };
    // For messages that give the position on the screen, or none.
    let pointer = |app: &App, mut at: POINT| {
        let _ = unsafe { ScreenToClient(window, &mut at) };
        (at.x as f32 / app.scale(), at.y as f32 / app.scale() - ui::TOP)
    };
    let on_screen = POINT { x: lparam.0 as i16 as i32, y: (lparam.0 >> 16) as i16 as i32 };
    let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0 as i32) } < 0;
    unsafe {
        match message {
            hook::KEY => {
                with(|app| app.typed(wparam.0 as u16, lparam.0 != 0, GetMessageTime() as u32));
            }
            hook::CLICK => {
                let at = POINT { x: lparam.0 as i32, y: (lparam.0 >> 32) as i32 };
                with(|app| app.clicked(wparam.0 as u16 / 2, wparam.0 % 2 == 1, at));
            }
            watch::CHANGED => {
                with(App::refresh);
            }
            WM_HOTKEY => {
                with(|app| match wparam.0 {
                    2 => app.switch(-1),
                    3 => app.switch(1),
                    4 => app.activate(Id::Turn(Dial::Shown)),
                    _ => app.set_paused(!app.settings.paused),
                });
            }
            WM_TIMER if wparam.0 == LOCK_TIMER => {
                with(|app| if hook::locked() > 0 { app.refresh() } else { app.lock(false) });
            }
            WM_TIMER if wparam.0 == UPDATE_TIMER => {
                if with(App::update_tick) == Some(true) {
                    let _ = DestroyWindow(window);
                }
            }
            update::CHANGED => {
                if with(App::update_changed) == Some(true) {
                    let _ = DestroyWindow(window);
                }
            }
            WM_TIMER if wparam.0 == DEMO_TIMER => {
                with(App::play_demo);
            }
            WM_TIMER if wparam.0 == STAGE_TIMER => {
                with(App::stage_frame);
            }
            hook::MOVE => {
                hook::seen_move();
                with(|app| app.pointer.iter().for_each(Pointer::follow));
            }
            WM_TIMER if wparam.0 == PREVIEW_TIMER => {
                with(App::next_step);
            }
            FRAME => {
                with(|app| {
                    let areas = app.motion.get_mut().step(Instant::now());
                    areas.into_iter().for_each(|area| app.redraw(area));
                    app.round_corners();
                    app.stage_frame();
                });
                #[cfg(windows)]
                if let Some(Some(area)) = with(App::grow) {
                    let _ = SetWindowPos(window, None, area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS);
                    with(|app| app.grown(area));
                }
                // Paint now, because input could otherwise hold the frame back.
                let _ = UpdateWindow(window);
                return LRESULT(0);
            }
            // The page covers the whole window and draws its own title bar.
            WM_NCCALCSIZE if wparam.0 != 0 => return LRESULT(0),
            WM_NCHITTEST => {
                #[cfg(windows)]
                if let Some(edge) = shell::edge(window, on_screen) {
                    return LRESULT(edge as isize);
                }
                let grip = with(|app| {
                    let (x, y) = pointer(app, on_screen);
                    app.is_grip(x, y)
                });
                return LRESULT(if grip == Some(true) { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_SETCURSOR if lparam.0 as u16 as u32 == HTCLIENT => {
                let mut at = POINT::default();
                let _ = GetCursorPos(&mut at);
                let shape = with(|app| {
                    let (x, y) = pointer(app, at);
                    match app.item_at(x, y) {
                        _ if app.slider_near(x, y) == Some(Id::Knob) => IDC_HAND,
                        _ if app.slider_near(x, y).is_some() => IDC_SIZEWE,
                        Some(Id::Minimize | Id::Close | Id::Scroll) | None => IDC_ARROW,
                        Some(_) => IDC_HAND,
                    }
                });
                SetCursor(LoadCursorW(None, shape.unwrap_or(IDC_ARROW)).unwrap_or_default());
                return LRESULT(1);
            }
            WM_MOUSEWHEEL => {
                with(|app| {
                    let (x, y) = pointer(app, on_screen);
                    app.scroll(x, y, (wparam.0 >> 16) as i16 as i32);
                });
                return LRESULT(0);
            }
            WM_PAINT => {
                if with(App::paint).is_none() {
                    return DefWindowProcW(window, message, wparam, lparam);
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_LBUTTONDOWN => {
                SetCapture(window);
                with(|app| {
                    let (x, y) = mouse(app);
                    app.mouse_down(x, y);
                });
            }
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                with(|app| {
                    let (x, y) = mouse(app);
                    app.mouse_move(x, y);
                });
            }
            WM_MOUSELEAVE => {
                with(|app| app.set_hover(None));
            }
            WM_LBUTTONUP => {
                with(|app| {
                    let at = mouse(app);
                    app.mouse_up(Some(at));
                });
                let _ = ReleaseCapture();
            }
            // Another window took the mouse in the middle of a press.
            WM_CAPTURECHANGED => {
                with(|app| app.mouse_up(None));
            }
            // The mouse's own button for going back.
            #[cfg(windows)]
            WM_XBUTTONUP if wparam.0 >> 16 & 1 != 0 => {
                with(App::step_back);
                return LRESULT(1);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let alt = message == WM_SYSKEYDOWN;
                if with(|app| app.key_down(VIRTUAL_KEY(wparam.0 as u16), held(VK_SHIFT), alt)) == Some(true) {
                    return LRESULT(0);
                }
            }
            // Windows dings at letters that a window leaves unused. Alt+Space still opens the window menu.
            WM_CHAR => return LRESULT(0),
            WM_SYSCHAR if wparam.0 != 0x20 => return LRESULT(0),
            WM_MENUCHAR => return LRESULT((MNC_CLOSE << 16) as isize),
            WM_ACTIVATE => {
                let active = wparam.0 & 0xffff != 0;
                with(|app| {
                    app.in_front = active;
                    app.pressed.clear();
                    let events = app.adapter.update_window_focus_state(active);
                    app.events.extend(events);
                    app.refresh();
                });
            }
            #[cfg(windows)]
            WM_GETOBJECT => {
                let answer = with(|app| {
                    let mut tree = access::Ready(Some(access::tree(app, app.scale() as f64)));
                    app.adapter.handle_wm_getobject(wparam, lparam, &mut tree)
                });
                if let Some(Some(answer)) = answer {
                    return answer.into();
                }
            }
            access::ACTION => {
                with(|app| app.assist(wparam.0 as u64, lparam.0));
            }
            WM_DISPLAYCHANGE => {
                with(|app| {
                    app.corners.clear();
                    app.round_corners();
                    // Windows loads its own cursors again.
                    app.worn = None;
                    app.wear();
                });
            }
            WM_SETTINGCHANGE => {
                with(|app| {
                    app.apply_theme();
                    if wparam.0 == shell::CURSORS {
                        app.worn = None;
                        app.wear();
                    }
                });
            }
            WM_DPICHANGED => {
                let suggested = *(lparam.0 as *const RECT);
                if let Some((width, height)) = with(|app| {
                    #[cfg(windows)]
                    {
                        app.growing = None;
                    }
                    app.surface = None;
                    app.size()
                }) {
                    let _ = SetWindowPos(window, None, suggested.left, suggested.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
                    let _ = InvalidateRect(window, None, false);
                }
                return LRESULT(0);
            }
            RESIZE => {
                // Around its middle, and not beyond the screen.
                let mut now = RECT::default();
                let _ = GetWindowRect(window, &mut now);
                if let Some((work, (width, height), glides)) = with(|app| {
                    let before = app.dpi;
                    let size = app.size();
                    let glides = cfg!(windows) && app.surface.is_some() && !app.motion.get_mut().off;
                    if glides {
                        app.dpi = before;
                    } else {
                        app.surface = None;
                    }
                    (app.work_area(), size, glides)
                }) {
                    let x = ((now.left + now.right - width) / 2).min(work.right - width).max(work.left);
                    let y = ((now.top + now.bottom - height) / 2).min(work.bottom - height).max(work.top);
                    #[cfg(windows)]
                    if glides {
                        with(|app| {
                            app.growing = Some((now, RECT { left: x, top: y, right: x + width, bottom: y + height }, Instant::now()));
                            let _ = app.frames.send(());
                        });
                        return LRESULT(0);
                    }
                    let _ = glides;
                    let _ = SetWindowPos(window, None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
                    let _ = InvalidateRect(window, None, false);
                }
            }
            #[cfg(windows)]
            WM_SIZING => {
                with(|app| {
                    (app.sizing, app.growing) = (true, None);
                    let least = GetDpiForWindow(window) as f32 / 96.0 * settings::SMALLEST as f32 / 100.0;
                    shell::keep_shape(&mut *(lparam.0 as *mut RECT), wparam.0 as u32, ui::HEIGHT + ui::TOP, ui::WIDTH, least, app.work_area());
                });
                return LRESULT(1);
            }
            #[cfg(windows)]
            WM_SIZE if with(|app| app.sizing || app.growing.is_some()) == Some(true) => {
                with(|app| {
                    let (width, height) = (lparam.0 as u32 & 0xffff, lparam.0 as u32 >> 16);
                    let scale = width as f32 / ui::WIDTH;
                    app.dpi = scale * 96.0;
                    if !app.surface.as_ref().is_some_and(|(_, canvas)| canvas.resize(width, height, app.dpi)) {
                        app.surface = None;
                    }
                    if app.sizing {
                        app.settings.size = (scale * 9600.0 / GetDpiForWindow(window) as f32).round() as u32;
                    }
                });
                let _ = InvalidateRect(window, None, false);
                let _ = UpdateWindow(window);
            }
            #[cfg(windows)]
            WM_EXITSIZEMOVE if with(|app| std::mem::take(&mut app.sizing)) == Some(true) => {
                with(|app| {
                    app.settings.save();
                    app.surface.iter().for_each(|(_, canvas)| canvas.renew());
                    app.refresh();
                });
            }
            // Hiding the window also removes it from the taskbar.
            WM_SIZE if wparam.0 == SIZE_MINIMIZED as usize => {
                if with(|app| app.settings.get(Flag::Minimize)) == Some(true) {
                    let _ = PostMessageW(window, HIDE, WPARAM(0), LPARAM(0));
                }
            }
            WM_CLOSE if with(|app| app.settings.get(Flag::Close)) != Some(false) => {
                let _ = PostMessageW(window, HIDE, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            HIDE => {
                let _ = ShowWindow(window, SW_HIDE);
                with(App::hidden);
            }
            OPEN => open(window),
            FETCHED => {
                with(|app| app.fetched(wparam.0, lparam.0 != 0));
            }
            IMPORT => {
                let files = library::ask(window);
                if !files.is_empty() {
                    let added: Vec<PathBuf> = files.iter().filter_map(|file| library::add(file)).collect();
                    with(|app| app.imported(files.len(), &added));
                }
            }
            #[cfg(unix)]
            TRAY if wparam.0 != 0 => shell::chosen(wparam.0),
            TRAY => match lparam.0 as u32 {
                WM_LBUTTONUP => open(window),
                WM_RBUTTONUP => menu::show(),
                _ => {}
            },
            WM_DESTROY => {
                with(|app| {
                    app.mute_ding(false);
                    app.tray(Tray::Gone);
                    if app.worn.is_some() {
                        cursor::take_off();
                    }
                });
                // Release the drawing surface while its window still exists.
                drop(APP.take());
                PostQuitMessage(0);
            }
            // Explorer restarted and lost its tray icons.
            #[cfg(windows)]
            _ if message == shell::taskbar_created() => {
                with(|app| app.tray(Tray::New));
            }
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

fn main() -> Result<()> {
    // A second start only brings the running copy forward.
    let Some(first) = shell::first()? else { return Ok(()) };
    settings::adopt();
    update::clean();
    let window = shell::create_window()?;
    let app = App::new(window)?;
    app.tray(Tray::New);
    APP.set(Some(app));
    with(App::apply_theme);
    with(App::round_corners);
    hook::start(window);
    shell::watch_front();

    let started = |how: &str| std::env::args().any(|argument| argument == how);
    if !started("--tray") {
        open(window);
    }
    if started("--about") {
        with(App::show_about);
    }
    if started("--updated") {
        with(|app| app.tell(concat!("KhotKhot is now version ", env!("CARGO_PKG_VERSION"), ".")));
    }
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    // The new version would otherwise only bring this one forward.
    drop(first);
    update::restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::FAVORITES;

    /// Without the user's own sounds, which another test adds and removes.
    fn app() -> App {
        let mut app = App::new(shell::create_window().unwrap()).unwrap();
        app.mute_ding(false);
        app.voices.retain(|voice| voice.kind != MINE);
        (app.settings.look, app.settings.keyboard) = (0, 0);
        // Another test may just have saved a sound of its own as the chosen one.
        app.voice = app.voice.min(app.voices.len() - 1);
        app.highlight = app.voice;
        app
    }

    #[test]
    fn the_mouse_has_its_own_sound() {
        let mut app = app();
        app.settings.set(Flag::Mouse, true);
        app.apply(Flag::Mouse);
        let mouse = app.mouse.take().unwrap();
        let first = |part| mouse.find(Some(part)).down[0].samples.clone();
        // Only the left button uses the sound for all other keys.
        assert!(PARTS[1..].iter().all(|part| first(part) != first("left")));
        assert!(PARTS[..5].iter().all(|part| !mouse.find(Some(part)).up.is_empty()));
        app.settings.set(Flag::Mouse, false);
        app.apply(Flag::Mouse);
        assert!(app.mouse.is_none());
    }

    #[test]
    fn the_tray_menu_answers_to_keys_and_the_mouse() {
        let mut app = app();
        app.settings.favorites = vec![app.voices[0].id.clone()];
        app.settings.volume = 50;
        app.open_menu(POINT { x: 300, y: 300 }).unwrap();
        let mut press = |key| app.menu_key(key, false);
        // Past the switch and the volume, to the favorites.
        assert_eq!([VK_DOWN, VK_DOWN, VK_RIGHT, VK_DOWN].map(&mut press), [None; 4]);
        assert_eq!(app.settings.volume, 55);
        assert_eq!(app.menu_state(), (Some(Id::Kind(FAVORITES)), None));
        app.menu_key(VK_RIGHT, false);
        assert_eq!(app.menu_state(), (Some(Id::Row(0)), Some(FAVORITES)));
        // Back, and on to the types, which show their sounds at once.
        let used = app.voices[app.voice].kind;
        app.menu_key(VK_LEFT, false);
        app.menu_key(VK_DOWN, false);
        assert_eq!(app.menu_state(), (Some(Id::Voice), None));
        app.menu_key(VK_RIGHT, false);
        assert_eq!(app.menu_state(), (Some(Id::Kind(used)), Some(used)));
        app.menu_key(VK_HOME, false);
        assert_eq!(app.menu_state(), (Some(Id::Kind(0)), Some(0)));
        app.menu_key(VK_RIGHT, false);
        assert!(matches!(app.menu_state().0, Some(Id::Row(i)) if app.voices[i].kind == 0));
        // One column at a time on the way back.
        app.menu_key(VK_LEFT, false);
        assert_eq!(app.menu_state(), (Some(Id::Kind(0)), Some(0)));
        app.menu_key(VK_ESCAPE, false);
        assert_eq!(app.menu_state(), (Some(Id::Voice), None));
        // Choices that close the menu are handed back.
        app.menu_key(VK_END, false);
        assert_eq!(app.menu_key(VK_RETURN, false), Some(Id::Quit));

        // A type under the mouse opens its sounds after a moment, and the sound that is clicked is used.
        app.menu = None;
        app.open_menu(POINT { x: 300, y: 300 }).unwrap();
        APP.set(Some(app));
        let state = || with(|app| app.menu_state()).unwrap();
        let rest = |id| {
            with(|app| app.menu_mouse(app.menu_place(id))).unwrap();
            assert_eq!(state().0, Some(id));
            let (before, end) = (state().1, Instant::now() + std::time::Duration::from_secs(5));
            let mut message = MSG::default();
            while state().1 == before && Instant::now() < end {
                if unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&message) };
                }
            }
            state().1
        };
        assert_eq!(rest(Id::Voice), Some(used));
        assert_eq!(rest(Id::Kind(2)), Some(2));
        assert_eq!(rest(Id::Kind(FAVORITES)), Some(FAVORITES));
        assert_eq!(rest(Id::Voice), Some(used));
        assert_eq!(rest(Id::Kind(2)), Some(2));
        with(|app| {
            let voice = (0..app.voices.len()).find(|&i| app.voices[i].kind == 2 && i != app.voice).unwrap();
            let at = app.menu_place(Id::Row(voice));
            app.menu_press(at);
            assert_eq!(app.menu_release(at), None);
            assert_eq!(app.voice, voice);
            let at = app.menu_place(Id::Page);
            app.menu_press(at);
            assert_eq!(app.menu_release(at), Some(Id::Page));
        });
        drop(APP.take());
    }

    #[test]
    fn the_volume_knob_has_its_own_steps() {
        let knob = Pack::read("volume-knob", KNOB).unwrap();
        let loud = |part| knob.find(Some(part)).down.iter().map(|clip| clip.samples.iter().map(|x| (*x as f64).powi(2)).sum::<f64>()).sum::<f64>();
        let parts = ["up", "down"].map(|part| (knob.find(Some(part)).down.len(), loud(part) / 6.0 < loud("default")));
        assert_eq!(parts, [(6, true); 2]);
        assert!(keys::name(keys::VOLUME_UP).is_none() && keys::name(keys::VOLUME_DOWN).is_none());
    }

    #[test]
    fn shortcuts_step_through_the_favorites() {
        assert_eq!((next_voice(0, -1, &[], 5), next_voice(4, 1, &[], 5)), (4, 0));
        let step = |voice, by| next_voice(voice, by, &[2, 5, 9], 12);
        assert_eq!((step(5, 1), step(9, 1), step(2, -1)), (9, 2, 9));
        assert_eq!((step(6, 1), step(6, -1), step(11, 1), step(0, -1)), (9, 5, 2, 9));
    }

    #[test]
    fn stars_fill_the_favorites_and_the_wheel_moves_sliders() {
        let mut app = app();
        app.settings.favorites.clear();
        app.activate(Id::Voice);
        app.activate(Id::Kind(ui::FAVORITES));
        // An empty page selects nothing.
        assert!(app.listed().is_empty() && app.rows_height() <= 0.0 && app.thumb(0.0).is_none());
        let voice = app.voice;
        app.key_down(VK_DOWN, false, false);
        app.key_down(VK_RETURN, false, false);
        assert_eq!((app.voice, app.view), (voice, View::Sounds));
        for i in [9, 2] {
            app.activate(Id::Star(i));
        }
        assert_eq!(app.listed(), [2, 9]);
        app.key_down(VK_HOME, false, false);
        app.key_down(VK_RIGHT, false, false);
        app.key_down(VK_RIGHT, false, false);
        assert_eq!((app.highlight, app.focus), (9, Some(Id::Row(9))));
        app.activate(Id::Star(2));
        assert_eq!(app.listed(), [9]);
        app.activate(Id::Star(9));
        assert_eq!(app.focus, Some(Id::Voice));
        app.go(View::Keys);

        app.set_volume(50);
        app.scroll(500.0, 494.0, 120);
        assert_eq!(app.settings.volume, 55);
        // A touchpad sends small movements, which add up.
        (0..5).for_each(|_| app.scroll(474.0, 494.0, -12));
        assert_eq!(app.settings.volume, 53);
        app.scroll(100.0, 200.0, 120);
        assert_eq!(app.settings.volume, 53);
        app.set_volume(55);
        app.settings.save();
    }

    #[test]
    fn sounds_scroll_and_stay_reachable() {
        let mut app = app();
        app.set_voice(0);
        app.kind = ALL;
        app.go(View::Sounds);
        let row = |app: &App, n: usize| app.row_area(n);
        let inside = |area: Rect| area.y >= CONTENT.y && area.y + area.h <= CONTENT.y + CONTENT.h;
        assert!(inside(row(&app, 0)) && !inside(row(&app, app.voices.len() - 1)));
        // Rows that are scrolled away cannot be clicked through the controls below them.
        let below = app.items().iter().find(|item| item.area.y > CONTENT.y + CONTENT.h && matches!(item.id, Id::Row(_))).map(|item| item.area).unwrap();
        assert!(!matches!(app.item_at(below.x + 60.0, 494.0), Some(Id::Row(_))));

        app.scroll(300.0, 200.0, -120);
        assert_eq!(app.offset, 96.0);
        app.scroll(300.0, 200.0, 1200);
        assert_eq!(app.offset, 0.0);
        app.key_down(VK_END, false, false);
        assert!(app.highlight == app.voices.len() - 1 && inside(row(&app, app.highlight)));
        // The play button of a row only plays, also when it is used again. The rest of the row chooses.
        app.key_down(VK_HOME, false, false);
        let (saved, place) = (app.settings.voice.clone(), row(&app, 1));
        for heard in [true, false] {
            app.mouse_down(place.x + 20.0, place.y + 20.0);
            app.mouse_up(Some((place.x + 20.0, place.y + 20.0)));
            assert_eq!((app.voice, app.is_heard(1), app.is_heard(0)), (0, heard, false));
            assert_eq!(app.settings.voice, saved);
        }
        app.mouse_down(place.x + 90.0, place.y + 20.0);
        app.mouse_up(Some((place.x + 90.0, place.y + 20.0)));
        assert_eq!((app.voice, app.is_heard(1)), (1, true));
        // The arrow keys go from one play button to the next.
        app.focus = Some(Id::Listen(1));
        app.key_down(VK_RIGHT, false, false);
        app.key_down(VK_SPACE, false, false);
        assert_eq!((app.voice, app.focus, app.is_heard(2)), (1, Some(Id::Listen(2)), true));
        // Dragging the scroll bar to its end shows the last row.
        app.key_down(VK_HOME, false, false);
        assert_eq!(app.offset, 0.0);
        app.mouse_down(746.0, 90.0);
        app.mouse_move(746.0, 600.0);
        app.mouse_up(Some((746.0, 600.0)));
        assert!(inside(row(&app, app.voices.len() - 1)));
        app.set_voice(0);
        assert!(inside(row(&app, 0)));
        // A sound of another type brings its own type along.
        app.activate(Id::Kind(0));
        app.set_voice(app.voices.len() - 1);
        assert_eq!(app.kind, app.voices[app.voice].kind);
        app.settings.save();
    }

    #[test]
    fn every_page_is_tidy() {
        let mut app = app();
        app.settings.quiet = (0..QUIET_LIMIT).map(|i| format!("app{i}.exe")).collect();
        (app.settings.backdrop, app.glass) = (1, true);
        let pages = (0..=ALL).map(|kind| (View::Sounds, kind)).chain((0..ui::TABS.len()).map(|tab| (View::Settings, tab)));
        // The page about keys on the screen has parts of its own.
        let parts = (1..5).map(|part| (View::Settings, ui::STROKES + part * 100)).chain([(View::Settings, ui::POINTER + 100)]);
        let looks = (0..ui::LOOKS.len() * 4).map(|both| (View::Keys, both / 4 + both % 4 * 100));
        let mut switches = Vec::new();
        for (view, page) in looks.chain(pages).chain(parts) {
            (app.view, app.offset, app.part) = (view, 0.0, page as u32 / 100);
            if view == View::Keys {
                (app.settings.look, app.settings.keyboard) = (page as u32 % 100, page as u32 / 100);
            }
            let page = page % 100;
            if view == View::Sounds { app.kind = page } else { app.tab = page }
            let items = app.items();
            if view == View::Settings {
                switches.extend(items.iter().filter(|item| matches!(item.id, Id::Flag(_))).map(|item| item.id.code()));
            }
            // Everything has its own number for screen readers.
            let codes: HashSet<u64> = items.iter().map(|item| item.id.code()).collect();
            assert_eq!(codes.len(), items.len());
            for (i, item) in items.iter().enumerate() {
                let a = item.area.inset(0.5, 0.5, 0.5, 0.5);
                assert!(a.x > 0.0 && a.x + a.w < ui::WIDTH, "{:?}", item.id);
                let scrolls = item.id.in_row() && view == View::Sounds;
                assert!(scrolls || a.y + a.h < ui::HEIGHT, "{:?}", item.id);
                let over = |other: &&ui::Item| a.touches(&other.area) && !matches!(other.id, Id::Star(_) | Id::Listen(_) | Id::Forget(_));
                let other = items[i + 1..].iter().filter(|other| !scrolls || matches!(other.id, Id::Row(_))).find(over);
                assert!(other.is_none(), "{:?} {:?}", item.id, other.map(|other| other.id));
            }
        }
        // Every switch is on one page only. The one for the error sound is only on Windows.
        let all = CHOICES.len() - cfg!(unix) as usize;
        assert_eq!((switches.len(), switches.iter().collect::<HashSet<_>>().len()), (all, all));
    }

    #[test]
    fn the_knob_turns_and_looks_change() {
        let mut app = app();
        let (look, volume) = (app.settings.look, app.settings.volume);
        app.settings.look = 2;
        let knob = app.items().into_iter().find(|item| item.id == Id::Knob).unwrap().area;
        let (x, y) = (knob.x + knob.w / 2.0, knob.y + knob.h / 2.0);
        app.mouse_down(x, y - 40.0);
        assert_eq!(app.settings.volume, 100);
        app.mouse_move(x + 40.0, y);
        assert_eq!(app.settings.volume, 167);
        // Below the knob it stays at the nearer end.
        app.mouse_move(x - 1.0, y + 40.0);
        assert_eq!(app.settings.volume, 200);
        app.mouse_up(None);
        app.scroll(x, y, -48);
        assert_eq!(app.settings.volume, 198);
        // The pictures beside the chosen sound are the sounds before and after it.
        app.settings.look = 1;
        let voice = app.voice;
        let next = app.items().into_iter().filter(|item| matches!(item.id, Id::Row(_))).max_by(|a, b| a.area.w.total_cmp(&b.area.w).then(a.area.x.total_cmp(&b.area.x))).unwrap();
        let (x, y) = (next.area.x + 30.0, next.area.y + 30.0);
        app.mouse_down(x, y);
        app.mouse_up(Some((x, y)));
        assert_eq!(app.voice, (voice + 1) % app.voices.len());
        app.set_voice(voice);
        app.go(View::Settings);
        app.activate(Id::Tab(ui::LOOK));
        app.activate(Id::Look(2));
        app.activate(Id::Keyboard(3));
        assert_eq!((app.settings.look, app.board()), (2, 7));
        app.settings.look = look;
        app.set_volume(volume);
        app.settings.save();
    }

    #[test]
    fn nothing_moves_once_the_keys_have_left() {
        let mut app = app();
        app.settings.dials.reset(false);
        app.settings.dials.set(Dial::Shown, 1);
        app.settings.dials.set(Dial::Stay, 5);
        app.restage();
        let k = keys::scan("k");
        app.typed(k, true, 0);
        app.typed(k, false, 50);
        APP.set(Some(app));
        let count = |ms| {
            let (mut counted, end) = (Vec::new(), Instant::now() + std::time::Duration::from_millis(ms));
            let mut message = MSG::default();
            while Instant::now() < end {
                if unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    counted.push((message.message, message.wParam.0));
                    unsafe { DispatchMessageW(&message) };
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
            counted
        };
        assert!(count(3000).len() > 5, "the key came and went");
        let rest = count(1000);
        drop(APP.take());
        assert!(rest.len() < 5, "{} messages, first {:x?}", rest.len(), &rest[..5]);
    }

    #[test]
    fn keys_on_the_screen_can_be_changed_and_seen() {
        let mut app = app();
        app.settings.dials.reset(false);
        app.settings.dials.set(Dial::Shown, 0);
        // Long enough for a busy computer.
        app.settings.dials.set(Dial::Stay, 100);
        (app.view, app.tab, app.part) = (View::Settings, ui::STROKES, 2);
        let k = keys::scan("k");
        app.typed(k, true, 0);
        assert!(app.overlay.is_none(), "nothing is shown before it is turned on");
        let middle = |app: &App, id| {
            let area = app.items().iter().find(|item| item.id == id).unwrap().area;
            (area.x + area.w / 2.0, area.y + area.h / 2.0)
        };
        // The marker moves the keys, and shows them there for a moment.
        let (x, y) = middle(&app, Id::Spot);
        app.mouse_down(x, y);
        app.mouse_move(x - 900.0, y + 900.0);
        app.mouse_up(None);
        assert_eq!([Dial::X, Dial::Y].map(|dial| app.settings.dials.get(dial)), [0, 1000]);
        app.motion.get_mut().off = true;
        app.stage_frame();
        assert!(app.overlay.is_some());
        app.settings.dials.set(Dial::Stay, 5);
        std::thread::sleep(std::time::Duration::from_millis(600));
        app.stage_frame();
        app.stage_frame();
        assert!(app.overlay.is_none(), "it leaves again");

        app.activate(Id::Turn(Dial::Shown));
        app.typed(k, true, 5000);
        app.stage_frame();
        assert!(!app.overlay.as_ref().unwrap().strokes.is_empty() && app.passwords.is_some());
        // Where Windows asks for a PIN, nothing is shown, and what came before leaves too.
        app.front = front::SIGN_IN[1].into();
        app.typed(k, false, 5050);
        app.typed(k, true, 5100);
        app.stage_frame();
        app.staged -= std::time::Duration::from_millis(20);
        app.stage_frame();
        assert!(app.overlay.as_ref().unwrap().strokes.is_empty());
        app.front.clear();
        // The first mixed color keeps the rest of the palette.
        app.activate(Id::Part(1));
        app.activate(Id::Choice(Dial::Palette, 10));
        app.activate(Id::Paint(1));
        let shade = app.shade;
        let (x, y) = middle(&app, Id::Shade(0));
        app.mouse_down(x, y);
        app.mouse_up(None);
        assert!(app.shade[0].abs_diff(180) < 3 && app.shade[1..] == shade[1..], "{:?}", app.shade);
        assert_eq!((app.settings.dials.get(Dial::Palette), app.settings.dials.get(Dial::Behind)), (dials::CUSTOM, 0xf7f7f8));
        app.focus = Some(Id::Shade(2));
        app.key_down(VK_HOME, false, false);
        assert_eq!((app.shade[2], app.settings.dials.get(Dial::Modifier)), (0, 0));
        // The color behind the keys turns their panel on.
        app.settings.dials.set(Dial::Panel, 0);
        app.activate(Id::Paint(6));
        app.set_shade(2, 50);
        assert!(app.settings.dials.on(Dial::Panel));
        app.activate(Id::Reset);
        assert_eq!((app.settings.dials.get(Dial::Palette), app.settings.dials.on(Dial::Shown)), (0, true));
        app.activate(Id::Turn(Dial::Shown));
        assert!(app.passwords.is_none());
    }

    #[test]
    fn arrow_keys_change_nothing_until_a_page_or_slider_is_chosen() {
        let mut app = app();
        let before = (app.voice, app.settings.volume);
        let arrows = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END];

        // The mouse leaves no focus behind, and choosing a sound keeps the page open.
        app.mouse_down(200.0, 494.0);
        app.mouse_up(Some((200.0, 494.0)));
        assert_eq!(app.view, View::Sounds);
        app.set_voice(before.0);
        assert_eq!((app.view, app.focus), (View::Sounds, None));
        assert!(!app.key_down(VK_SPACE, false, false));
        app.key_down(VK_ESCAPE, false, false);
        app.focus = None;
        for key in arrows {
            assert!(!app.key_down(key, false, false));
        }
        // Tab to the sounds. Arrows still wait for the page to open.
        while app.focus != Some(Id::Voice) {
            app.key_down(VK_TAB, false, false);
        }
        for key in arrows {
            app.key_down(key, false, false);
        }
        assert_eq!((app.voice, app.settings.volume), before);

        app.key_down(VK_SPACE, false, false);
        app.key_down(VK_HOME, false, false);
        app.key_down(VK_DOWN, false, false);
        app.key_down(VK_RETURN, false, false);
        assert_eq!((app.voice, app.view), (2, View::Sounds));
        // The types are one stop, and the arrows go through all of them.
        while !matches!(app.focus, Some(Id::Kind(_))) {
            app.key_down(VK_TAB, false, false);
        }
        app.key_down(VK_UP, false, false);
        assert_eq!(app.kind, ui::FAVORITES);
        for kind in [ALL].into_iter().chain(0..pack::KINDS.len()) {
            app.key_down(VK_DOWN, false, false);
            assert_eq!((app.kind, app.focus), (kind, Some(Id::Kind(kind))));
        }
        app.key_down(VK_ESCAPE, false, false);
        assert_eq!((app.view, app.focus), (View::Keys, Some(Id::Voice)));
        while app.focus != Some(Id::Volume) {
            app.key_down(VK_TAB, false, false);
        }
        app.key_down(VK_END, false, false);
        app.key_down(VK_LEFT, false, false);
        assert_eq!(app.settings.volume, 195);
        app.set_voice(before.0);
        app.set_volume(before.1);
        app.settings.save();
    }

    #[test]
    fn own_sounds_are_added_and_removed_and_far_ones_arrive() {
        let mut app = app();
        let count = |app: &App| app.voices.iter().filter(|voice| voice.kind == MINE && voice.name.starts_with("My")).count();
        let place = std::env::temp_dir().join(format!("My sound {}.wav", std::process::id()));
        let tone = (0..4000).flat_map(|i| if i / 20 % 2 == 0 { 9000i16 } else { -9000 }.to_le_bytes());
        let head = [b"RIFF".as_slice(), &8036u32.to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0]].concat();
        let head = [&head[..], &16000u32.to_le_bytes(), &32000u32.to_le_bytes(), &[2, 0, 16, 0], b"data", &8000u32.to_le_bytes()].concat();
        std::fs::write(&place, head.into_iter().chain(tone).collect::<Vec<u8>>()).unwrap();

        app.activate(Id::Voice);
        let file = library::add(&place).unwrap();
        app.imported(3, &[file.clone()]);
        assert_eq!((app.kind, count(&app), app.voices[app.voice].file()), (MINE, 1, Some(file.as_path())));
        assert!(app.is_heard(app.voice) && app.notice.as_ref().is_some_and(|notice| notice.starts_with("2 files")));
        assert_eq!(app.settings.voice, app.voices[app.voice].id);
        // Its row is after the button that adds more.
        assert!(app.row_area(0).x > CONTENT.x && app.rows_height() > 0.0);
        app.activate(Id::Forget(app.voice));
        assert_eq!((count(&app), app.voices[app.voice].id.as_str(), file.exists()), (0, FIRST, false));
        std::fs::remove_file(place).unwrap();

        // A sound that is still on the web changes nothing until it is here.
        let (before, far) = (app.voice, if app.voice == 5 { 6 } else { 5 });
        app.voices[far].away = Some(1);
        app.fetching = Some((far, true));
        app.fetched(far, false);
        assert!(app.voice == before && app.notice.take().is_some() && app.fetching.is_none());
        app.fetching = Some((far, false));
        app.fetched(far, true);
        assert!(app.voice == before && app.is_heard(far) && app.voices[far].away.is_none());
        app.voices[far].away = Some(1);
        app.fetching = Some((far, true));
        app.fetched(far, true);
        assert!(app.voice == far && app.notice.is_none());
        // One that nobody waits for any more only becomes available.
        app.fetched(before, true);
        assert_eq!(app.voice, far);
    }
}
