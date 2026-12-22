//! Plays mechanical keyboard sounds for every key typed in Windows.

#![windows_subsystem = "windows"]

mod access;
mod corners;
mod draw;
mod front;
mod hook;
mod keys;
mod library;
mod mechvibes;
mod motion;
mod pack;
mod settings;
mod sound;
mod ui;
mod watch;

use accesskit_windows::{Adapter, QueuedEvents};
use corners::Corners;
use draw::{Canvas, Rect, Tools};
use front::PasswordWatch;
use keys::Typist;
use motion::{Motion, Part};
use pack::{FIRST, MINE, Pack, Voice};
use settings::{CHOICES, Flag, LEAST_TINT, Settings};
use sound::{Note, Player};
use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::Sender;
use std::time::Instant;
use ui::{ALL, CONTENT, Id, Kind, QUIET_LIMIT, View};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCSTR, PCWSTR, Result, w};

const TRAY: u32 = WM_APP + 2;
const OPEN: u32 = WM_APP + 3;
const HIDE: u32 = WM_APP + 4;
const FRAME: u32 = WM_APP + 5;
/// A sound has arrived from the web, or has failed to.
const FETCHED: u32 = WM_APP + 6;
const IMPORT: u32 = WM_APP + 7;
const PREVIEW_TIMER: usize = 1;
const LOCK_TIMER: usize = 2;
/// The sound of the mouse buttons.
const MOUSE: &str = "button-mx-master-3";
const CLASS: PCWSTR = w!("KhotKhot.Window");
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
const ON: usize = 1;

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

    settings: Settings,
    player: Player,
    typist: Typist,
    pack: Arc<Pack>,
    mouse: Option<Arc<Pack>>,
    voices: Vec<Voice>,
    voice: usize,
    passwords: Option<PasswordWatch>,
    /// The program in front, and the last one that the user can silence.
    front: String,
    last_app: Option<String>,

    theme: &'static ui::Theme,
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
            player: Player::start()?,
            typist: Typist::default(),
            pack: Arc::new(pack),
            mouse: None,
            voices,
            voice,
            passwords: None,
            front: String::new(),
            last_app: None,
            theme: settings.look(),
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
        let silent = self.silent() || front::in_password();
        if let Some(pack) = self.typist.key(scan, down, time, (!silent).then_some(&self.pack)) {
            self.sound(&pack, scan, down);
        }
        // Typing in other apps is never shown.
        if self.in_front || !down {
            self.show(scan, down);
        }
    }

    /// Plays a mouse button. This window's own controls stay silent, because some of them play samples.
    fn clicked(&mut self, button: u16, down: bool, at: POINT) {
        let own = unsafe { GetAncestor(WindowFromPoint(at), GA_ROOT) } == self.window;
        if self.silent() || own {
            return;
        }
        let (left, width) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN)) };
        let place = (2.0 * (at.x - left) as f32 / width.max(1) as f32 - 1.0).clamp(-1.0, 1.0);
        self.strike(self.mouse.as_ref().unwrap_or(&self.pack), None, button, place, down);
    }

    fn sound(&self, pack: &Pack, scan: u16, down: bool) {
        self.strike(pack, keys::name(scan), scan, keys::position(scan), down);
    }

    /// `place` is -1 at the left and 1 at the right.
    fn strike(&self, pack: &Pack, name: Option<&str>, scan: u16, place: f32, down: bool) {
        if !down && !self.settings.get(Flag::Release) {
            return;
        }
        let vary = self.settings.get(Flag::Vary);
        let chance = if vary { RandomState::new().hash_one(scan) } else { scan as u64 };
        let key = pack.find(name);
        // Some packs have release sounds for only a part of the keys, or for none.
        let up = || if key.up.is_empty() { &pack.find(None).up } else { &key.up };
        let clips = if down { &key.down } else { up() };
        if clips.is_empty() {
            return;
        }
        // A release follows the loudness of its press.
        let press = &key.down[chance as usize % key.down.len()];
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
        if let Some(area) = ui::key_area(scan).filter(|_| changed && self.view == View::Keys) {
            self.redraw(ui::key_change(area));
            self.redraw(ui::LAMP);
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
        self.tray(NIM_MODIFY);
        self.refresh();
    }

    fn set_voice(&mut self, voice: usize) {
        if self.voices[voice].away.is_some() {
            return self.fetch(voice, true);
        }
        let Some(pack) = self.load(voice) else { return };
        self.pack = pack;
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
        self.announce();
    }

    fn set_slider(&mut self, id: Id, value: u32) {
        match id {
            Id::Tint => {
                self.settings.tint = value.clamp(LEAST_TINT, 100);
                self.refresh();
            }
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
        let value = match id {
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
            Flag::Passwords => self.passwords = on.then(PasswordWatch::start),
            Flag::Shortcut => unsafe {
                for id in 1..=3 {
                    let _ = UnregisterHotKey(self.window, id);
                }
                // Another app may own the shortcut already.
                let keys = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
                self.shortcut_ready = on && RegisterHotKey(self.window, 1, keys, 'K' as u32).is_ok();
                if on {
                    let _ = RegisterHotKey(self.window, 2, keys, VK_PRIOR.0 as u32);
                    let _ = RegisterHotKey(self.window, 3, keys, VK_NEXT.0 as u32);
                }
            },
            Flag::Mouse => {
                let find = || self.voices.iter().find(|voice| voice.id == MOUSE)?.load();
                self.mouse = on.then(find).flatten().map(Arc::new);
                hook::hear_mouse(on);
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

    /// Apps ding when a key has nowhere to go, which spoils the typing sounds. Windows
    /// forgets this change at sign-out, so a crash cannot silence it for good.
    fn mute_ding(&mut self, mute: bool) {
        if mute != self.ding_muted {
            // Leave the sound alone when the user has already turned it off in Windows.
            let mut on = BOOL(0);
            let _ = unsafe { SystemParametersInfoW(SPI_GETBEEP, 0, Some(&mut on as *mut _ as _), Default::default()) };
            if on.as_bool() || !mute {
                let _ = unsafe { SystemParametersInfoW(SPI_SETBEEP, !mute as u32, None, Default::default()) };
                self.ding_muted = mute;
            }
        }
    }

    fn apply_theme(&mut self) {
        self.theme = self.settings.look();
        self.transparency = settings::transparency();
        let mut moving = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut moving as *mut _ as _), Default::default()) };
        self.motion.get_mut().off = !moving.as_bool();
        // Older Windows versions refuse some of these.
        let set = |attribute, value: u32| unsafe { DwmSetWindowAttribute(self.window, attribute, &value as *const u32 as _, 4) }.is_ok();
        let backdrop = [DWMSBT_NONE, DWMSBT_MAINWINDOW, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW][self.settings.backdrop as usize];
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, self.theme.dark as u32);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
        // The page draws its own edge.
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
        let ready = set(DWMWA_SYSTEMBACKDROP_TYPE, backdrop.0 as u32);
        self.glass = ready && self.transparency && self.settings.backdrop > 0;
        // Glass needs the frame behind the whole page. One line of it keeps the window's shadow.
        let all = if self.glass { -1 } else { 0 };
        let margins = MARGINS { cxLeftWidth: all, cxRightWidth: all, cyTopHeight: all, cyBottomHeight: if self.glass { -1 } else { 1 } };
        let _ = unsafe { DwmExtendFrameIntoClientArea(self.window, &margins) };
        // Windows would show its own buttons through the glass.
        let style = if self.glass { STYLE & !WS_SYSMENU } else { STYLE };
        unsafe {
            let shown = WINDOW_STYLE(GetWindowLongW(self.window, GWL_STYLE) as u32) & (WS_VISIBLE | WS_MINIMIZE);
            SetWindowLongW(self.window, GWL_STYLE, (style | shown).0 as i32);
            let frame = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(self.window, None, 0, 0, 0, 0, frame);
        }
        self.refresh();
    }

    fn activate(&mut self, id: Id) {
        self.notice = None;
        match id {
            Id::Power => self.set_paused(!self.settings.paused),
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
            Id::Row(i) => self.set_voice(i),
            Id::Kind(kind) if kind != self.kind => self.show_kind(kind),
            Id::Tab(tab) if tab != self.tab => {
                self.tab = tab;
                self.motion.get_mut().reset(Part::Fresh, Id::Page.code(), 0.0);
            }
            Id::Kind(_) | Id::Tab(_) => {}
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
            Id::Volume | Id::Tint | Id::Corners | Id::Scroll => {}
            Id::Backdrop(backdrop) => {
                self.settings.backdrop = backdrop;
                self.settings.save();
                self.apply_theme();
            }
            Id::Transparency => unsafe {
                ShellExecuteW(None, None, w!("ms-settings:personalization-colors"), None, None, SW_SHOWNORMAL);
            },
            Id::Link(i) => unsafe {
                ShellExecuteW(None, None, &HSTRING::from(ui::LINKS[i].1), None, None, SW_SHOWNORMAL);
            },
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
        self.refresh();
    }

    // Input

    fn mouse_down(&mut self, x: f32, y: f32) {
        self.focus = None;
        let target = self.item_at(x, y);
        self.active = target;
        match target {
            Some(id @ (Id::Volume | Id::Tint | Id::Corners)) => return self.set_slider(id, ui::slider_at(id, x)),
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
        if let Some(id @ (Id::Volume | Id::Tint | Id::Corners)) = self.active {
            return self.set_slider(id, ui::slider_at(id, x));
        }
        if self.active == Some(Id::Scroll) {
            return self.drag_thumb(y);
        }
        self.set_hover(self.item_at(x, y).or_else(|| self.slider_near(x, y)));
    }

    fn set_hover(&mut self, hover: Option<Id>) {
        if hover != self.hover {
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
            Id::Volume | Id::Tint | Id::Corners => self.settings.save(),
            _ if at.and_then(|(x, y)| self.item_at(x, y)) == Some(active) => self.activate(active),
            _ => self.refresh(),
        }
    }

    /// Returns false for keys that Windows should handle.
    fn key_down(&mut self, key: VIRTUAL_KEY, shift: bool, alt: bool) -> bool {
        match key {
            VK_ESCAPE if self.view != View::Keys => self.activate(if self.view == View::Sounds { Id::Voice } else { Id::Page }),
            VK_ESCAPE => self.focus = None,
            VK_TAB if !alt => {
                // One stop for all tabs and one for all sounds. The arrow keys move inside them.
                let stop = |item: &ui::Item| match (item.id, item.kind) {
                    (Id::Key(_) | Id::Minimize | Id::Close, _) => false,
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
            VK_UP | VK_DOWN if matches!(self.focus, Some(Id::Kind(_) | Id::Tab(_))) => {
                let tabs: Vec<Id> = self.items().iter().filter(|item| matches!(item.kind, Kind::Tab(_))).map(|item| item.id).collect();
                let at = tabs.iter().position(|id| Some(*id) == self.focus).unwrap_or(0);
                let next = tabs[at.saturating_add_signed(if key == VK_UP { -1 } else { 1 }).min(tabs.len() - 1)];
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
                let Some(id @ (Id::Volume | Id::Tint | Id::Corners)) = self.focus else { return false };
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
                self.set_slider(id, value.clamp(0, 200) as u32);
                self.settings.save();
            }
        }
    }

    fn app_came_forward(&mut self, window: HWND) {
        self.corners.raise();
        let Some(app) = front::app_of(window) else { return };
        let own = app == front::app_of(self.window).unwrap_or_default();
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
    }

    fn announce(&mut self) {
        let tree = access::tree(self, self.scale() as f64);
        self.events.extend(self.adapter.update_if_active(|| tree));
    }

    fn paint(&mut self) {
        let mut paint = PAINTSTRUCT::default();
        let mut parts = unsafe { changed_parts(self.window) };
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

    /// The window size for the current screen.
    fn size(&mut self) -> (i32, i32) {
        unsafe {
            let dpi = GetDpiForWindow(self.window);
            let work = self.work_area();
            // Shrink to fit a small screen.
            let height = ui::TOP + ui::HEIGHT;
            let fit = (work.bottom - work.top) as f32 / height;
            let scale = (dpi as f32 / 96.0).min(fit);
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
        // A sound that arrives later stays silent.
        (self.fetching, self.notice) = (None, None);
    }

    fn tray(&self, change: NOTIFY_ICON_MESSAGE) {
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: load_icon(if self.settings.paused { 2 } else { 1 }, SM_CXSMICON),
            ..Default::default()
        };
        let text = if self.settings.paused { "KhotKhot · Paused" } else { "KhotKhot · On" };
        for (to, from) in icon.szTip.iter_mut().zip(text.encode_utf16()) {
            *to = from;
        }
        let _ = unsafe { Shell_NotifyIconW(change, &icon) };
    }

    /// Shows a short message beside the tray, without a sound.
    fn tell(&self, text: &str) {
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME,
            ..Default::default()
        };
        // The last unit stays 0.
        for (to, from) in icon.szInfo[..255].iter_mut().zip(text.encode_utf16()) {
            *to = from;
        }
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon) };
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

/// The rectangles that need paint. A key and the lamp below it are drawn without the keys between them.
unsafe fn changed_parts(window: HWND) -> Vec<RECT> {
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        GetUpdateRgn(window, region, false);
        // A header and then the rectangles, all made of 32-bit numbers.
        let size = GetRegionData(region, 0, None);
        let mut data = vec![0i32; size.div_ceil(4) as usize];
        GetRegionData(region, size, Some(data.as_mut_ptr() as _));
        let _ = DeleteObject(region);
        let numbers = data.get(size_of::<RGNDATAHEADER>() / 4..).unwrap_or_default();
        numbers.chunks_exact(4).map(|part| RECT { left: part[0], top: part[1], right: part[2], bottom: part[3] }).collect()
    }
}

/// Shared icons are loaded once and never freed.
fn load_icon(id: usize, metric: SYSTEM_METRICS_INDEX) -> HICON {
    unsafe {
        let size = GetSystemMetricsForDpi(metric, GetDpiForSystem());
        let module = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadImageW(module, PCWSTR(id as _), IMAGE_ICON, size, size, LR_SHARED);
        HICON(icon.unwrap_or_default().0)
    }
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
        }
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
    }
}

fn menu(window: HWND) {
    let Some((on, dark, shortcut)) = with(|app| (!app.settings.paused, app.theme.dark, app.shortcut_ready)) else { return };
    unsafe {
        color_menus(dark);
        let Ok(menu) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(menu, MF_STRING, 1, w!("Open KhotKhot"));
        let _ = AppendMenuW(menu, MF_STRING, 2, w!("Settings"));
        let sounds = if shortcut { w!("Typing sounds\tAlt+Shift+K") } else { w!("Typing sounds") };
        let _ = AppendMenuW(menu, if on { MF_CHECKED } else { MF_STRING }, 3, sounds);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, 4, w!("Quit"));
        let _ = SetMenuDefaultItem(menu, 1, 0);
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        // Without this, the menu stays open after a click elsewhere.
        let _ = SetForegroundWindow(window);
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, cursor.x, cursor.y, 0, window, None);
        let _ = DestroyMenu(menu);
        match choice.0 {
            1 => open(window),
            2 => {
                with(|app| app.go(View::Settings));
                open(window);
                with(App::refresh);
            }
            3 => {
                with(|app| app.set_paused(!app.settings.paused));
            }
            4 => {
                let _ = DestroyWindow(window);
            }
            _ => {}
        }
    }
}

/// Windows has no documented way to darken a menu. These two functions have been stable since 2019.
fn color_menus(dark: bool) {
    unsafe {
        let Ok(library) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        if let Some(set) = GetProcAddress(library, PCSTR(135 as _)) {
            const FORCE_DARK: i32 = 2;
            const FORCE_LIGHT: i32 = 3;
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            set(if dark { FORCE_DARK } else { FORCE_LIGHT });
        }
        if let Some(flush) = GetProcAddress(library, PCSTR(136 as _)) {
            flush();
        }
    }
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, window: HWND, _: i32, _: i32, _: u32, _: u32) {
    with(|app| app.app_came_forward(window));
    hook::renew();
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
                    _ => app.set_paused(!app.settings.paused),
                });
            }
            WM_TIMER if wparam.0 == LOCK_TIMER => {
                with(|app| if hook::locked() > 0 { app.refresh() } else { app.lock(false) });
            }
            WM_TIMER if wparam.0 == PREVIEW_TIMER => {
                with(App::next_step);
            }
            FRAME => {
                with(|app| {
                    let areas = app.motion.get_mut().step(Instant::now());
                    areas.into_iter().for_each(|area| app.redraw(area));
                    app.round_corners();
                });
                // Paint now, because input could otherwise hold the frame back.
                let _ = UpdateWindow(window);
                return LRESULT(0);
            }
            // The page covers the whole window and draws its own title bar.
            WM_NCCALCSIZE if wparam.0 != 0 => return LRESULT(0),
            WM_NCHITTEST => {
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
                });
            }
            WM_SETTINGCHANGE => {
                with(|app| app.apply_theme());
            }
            WM_DPICHANGED => {
                let suggested = *(lparam.0 as *const RECT);
                if let Some((width, height)) = with(|app| {
                    app.surface = None;
                    app.size()
                }) {
                    let _ = SetWindowPos(window, None, suggested.left, suggested.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
                    let _ = InvalidateRect(window, None, false);
                }
                return LRESULT(0);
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
            TRAY => match lparam.0 as u32 {
                WM_LBUTTONUP => open(window),
                WM_RBUTTONUP => menu(window),
                _ => {}
            },
            WM_DESTROY => {
                with(|app| {
                    app.mute_ding(false);
                    app.tray(NIM_DELETE);
                });
                // Release the drawing surface while its window still exists.
                drop(APP.take());
                PostQuitMessage(0);
            }
            // Explorer restarted and lost its tray icons.
            _ if message == RegisterWindowMessageW(w!("TaskbarCreated")) => {
                with(|app| app.tray(NIM_ADD));
            }
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

fn create_window() -> Result<HWND> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(on_message),
            hInstance: module.into(),
            hIcon: load_icon(ON, SM_CXICON),
            hIconSm: load_icon(ON, SM_CXSMICON),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&class);
        CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, w!("KhotKhot"), STYLE, 0, 0, 100, 100, None, None, module, None)
    }
}

fn main() -> Result<()> {
    unsafe {
        let _first = CreateMutexW(None, false, w!("KhotKhot.Running"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Bring the running copy forward instead.
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            return PostMessageW(FindWindowW(CLASS, None)?, OPEN, WPARAM(0), LPARAM(0));
        }
        settings::adopt();
        let window = create_window()?;
        let app = App::new(window)?;
        app.tray(NIM_ADD);
        APP.set(Some(app));
        with(App::apply_theme);
        with(App::round_corners);

        hook::start(window);
        let event = EVENT_SYSTEM_FOREGROUND;
        SetWinEventHook(event, event, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        with(|app| app.app_came_forward(GetForegroundWindow()));

        if !std::env::args().any(|argument| argument == "--tray") {
            open(window);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without the user's own sounds, which another test adds and removes.
    fn app() -> App {
        let mut app = App::new(create_window().unwrap()).unwrap();
        app.mute_ding(false);
        app.voices.retain(|voice| voice.kind != MINE);
        app
    }

    #[test]
    fn the_mouse_has_its_own_sound() {
        let mut app = app();
        app.settings.set(Flag::Mouse, true);
        app.apply(Flag::Mouse);
        let mouse = app.mouse.take().unwrap();
        assert!(!mouse.find(None).down.is_empty() && !mouse.find(None).up.is_empty());
        app.settings.set(Flag::Mouse, false);
        app.apply(Flag::Mouse);
        assert!(app.mouse.is_none());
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
        app.scroll(500.0, 470.0, 120);
        assert_eq!(app.settings.volume, 55);
        // A touchpad sends small movements, which add up.
        (0..5).for_each(|_| app.scroll(440.0, 470.0, -12));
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
        let below = app.items().iter().find(|item| item.area.y > 470.0 && matches!(item.id, Id::Row(_))).map(|item| item.area).unwrap();
        assert!(!matches!(app.item_at(below.x + 60.0, 480.0), Some(Id::Row(_))));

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
        for (view, page) in [(View::Keys, 0)].into_iter().chain(pages) {
            (app.view, app.offset) = (view, 0.0);
            if view == View::Sounds { app.kind = page } else { app.tab = page }
            let items = app.items();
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
    }

    #[test]
    fn arrow_keys_change_nothing_until_a_page_or_slider_is_chosen() {
        let mut app = app();
        let before = (app.voice, app.settings.volume);
        let arrows = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END];

        // The mouse leaves no focus behind, and choosing a sound keeps the page open.
        app.mouse_down(200.0, 470.0);
        app.mouse_up(Some((200.0, 470.0)));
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
        for kind in [ui::FAVORITES].into_iter().chain(0..pack::KINDS.len()) {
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
