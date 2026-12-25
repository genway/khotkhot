//! Windows, the mouse and screens on Linux, over X11. Wayland desktops run this through XWayland, because Wayland itself
//! lets no program put its windows somewhere, or on top of others.

#[path = "linux/desk.rs"]
mod desk;
#[path = "linux/hear.rs"]
mod hear;
#[path = "linux/sound.rs"]
mod sound;

pub use desk::*;
pub use hear::{follow_mouse, hear, trouble};
pub use sound::{FRAMES, RATE, Speaker};

use crate::Win32::Foundation::*;
use crate::Win32::Graphics::Gdi::InvalidateRect;
use crate::Win32::UI::Controls::WM_MOUSELEAVE;
use crate::Win32::UI::Input::KeyboardAndMouse::*;
use crate::Win32::UI::WindowsAndMessaging::*;
use crate::core::{Error, Result};
use crate::{Screen, change};
use std::cell::{Cell, OnceCell, RefCell};
use std::os::fd::{AsRawFd, RawFd};
use std::sync::OnceLock;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::shape::SK;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, *};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        UTF8_STRING, WM_PROTOCOLS, WM_DELETE_WINDOW, WM_CHANGE_STATE, _NET_WM_PING, _NET_WM_NAME, _NET_WM_PID, _NET_WM_STATE,
        _NET_WM_STATE_ABOVE, _NET_WM_STATE_SKIP_TASKBAR, _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_NORMAL,
        _NET_WM_WINDOW_TYPE_NOTIFICATION, _NET_WM_WINDOW_TYPE_POPUP_MENU, _NET_WM_WINDOW_OPACITY, _NET_WM_MOVERESIZE,
        _NET_ACTIVE_WINDOW, _NET_WORKAREA, _NET_WM_CM_S0, _MOTIF_WM_HINTS,
    }
}

struct Server {
    link: RustConnection,
    root: Window,
    atoms: Atoms,
    /// The pictures of windows have transparency.
    depth: u8,
    visual: Visualid,
    colors: Colormap,
    pen: Gcontext,
    cursors: [Cursor; 3],
    scale: f32,
}

thread_local! {
    static SERVER: OnceCell<Option<Server>> = const { OnceCell::new() };
    static SCREENS: RefCell<Vec<Screen>> = const { RefCell::new(Vec::new()) };
    /// Our window under the mouse, and the shape that its cursor has.
    static UNDER: Cell<Option<Window>> = const { Cell::new(None) };
    static SHAPE: Cell<usize> = const { Cell::new(0) };
    static FRONT: Cell<Option<fn()>> = const { Cell::new(None) };
}

impl From<x11rb::errors::ConnectionError> for Error {
    fn from(error: x11rb::errors::ConnectionError) -> Error {
        Error(error.to_string())
    }
}

impl From<x11rb::errors::ReplyError> for Error {
    fn from(error: x11rb::errors::ReplyError) -> Error {
        Error(error.to_string())
    }
}

impl From<x11rb::errors::ReplyOrIdError> for Error {
    fn from(error: x11rb::errors::ReplyOrIdError) -> Error {
        Error(error.to_string())
    }
}

fn connect() -> Result<Server> {
    let (link, number) = x11rb::connect(None).map_err(|error| Error(format!("KhotKhot needs an X11 screen, or XWayland: {error}")))?;
    let screen = link.setup().roots[number].clone();
    let root = screen.root;
    let atoms = Atoms::new(&link)?.reply()?;
    let clear = screen.allowed_depths.iter().filter(|depth| depth.depth == 32).flat_map(|depth| &depth.visuals);
    let visual = clear.filter(|visual| visual.class == VisualClass::TRUE_COLOR && visual.red_mask == 0xff0000).map(|visual| visual.visual_id).next();
    let (depth, visual) = visual.map_or((screen.root_depth, screen.root_visual), |visual| (32, visual));
    let colors = link.generate_id()?;
    link.create_colormap(ColormapAlloc::NONE, colors, root, visual)?;
    // A pen belongs to one depth, so it is made for a picture of that depth.
    let (sample, pen) = (link.generate_id()?, link.generate_id()?);
    link.create_pixmap(depth, sample, root, 1, 1)?;
    link.create_gc(pen, sample, &CreateGCAux::new().graphics_exposures(0))?;
    link.free_pixmap(sample)?;
    link.xfixes_query_version(5, 0)?.reply()?;
    link.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE))?;
    if link.extension_information(randr::X11_EXTENSION_NAME)?.is_some() {
        link.randr_select_input(root, randr::NotifyMask::SCREEN_CHANGE)?;
    }
    let database = x11rb::resource_manager::new_from_default(&link)?;
    let dpi = database.get_value::<f32>("Xft.dpi", "").ok().flatten().unwrap_or(96.0);
    let theme = x11rb::cursor::Handle::new(&link, number, &database)?.reply()?;
    let cursors = ["default", "pointer", "ew-resize"].map(|name| theme.load_cursor(&link, name).unwrap_or(NONE));
    link.flush()?;
    Ok(Server { link, root, atoms, depth, visual, colors, pen, cursors, scale: (dpi / 96.0).clamp(1.0, 4.0) })
}

/// Does nothing, and returns None, without a screen.
fn with<T>(act: impl FnOnce(&Server) -> Result<T>) -> Option<T> {
    SERVER.with(|server| {
        let server = server.get_or_init(|| connect().inspect_err(|error| eprintln!("{error}")).ok()).as_ref()?;
        let result = act(server).ok();
        let _ = server.link.flush();
        result
    })
}

fn id(window: HWND) -> Window {
    window.0 as usize as Window
}

fn handle(window: Window) -> HWND {
    HWND(window as usize as _)
}

fn is_ours(window: Window) -> bool {
    change(handle(window), |_| ()).is_some()
}

impl Server {
    fn tell(&self, window: Window, kind: Atom, data: [u32; 5]) -> Result<()> {
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.link.send_event(false, self.root, mask, ClientMessageEvent::new(32, window, kind, data))?;
        Ok(())
    }

    fn hint(&self, window: Window, area: &RECT) -> Result<()> {
        let size = ((area.right - area.left).max(1), (area.bottom - area.top).max(1));
        let hints = x11rb::properties::WmSizeHints {
            position: Some((x11rb::properties::WmSizeHintsSpecification::UserSpecified, area.left, area.top)),
            min_size: Some(size),
            max_size: Some(size),
            ..Default::default()
        };
        hints.set_normal_hints(&self.link, window)?;
        Ok(())
    }

    fn numbers(&self, window: Window, name: Atom) -> Option<Vec<u32>> {
        let reply = self.link.get_property(false, window, name, AtomEnum::ANY, 0, 1024).ok()?.reply().ok()?;
        Some(reply.value32()?.collect())
    }
}

pub fn create(more: WINDOW_EX_STYLE, title: &str, area: &RECT) -> Result<HWND> {
    let make = |server: &Server| {
        let (link, atoms) = (&server.link, &server.atoms);
        let window = link.generate_id()?;
        let layer = more.contains(WS_EX_TRANSPARENT);
        let menu = more.contains(WS_EX_TOOLWINDOW) && !layer;
        let events = EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION | EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW | EventMask::KEY_PRESS | EventMask::KEY_RELEASE | EventMask::FOCUS_CHANGE | EventMask::STRUCTURE_NOTIFY;
        let look = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(server.colors)
            .override_redirect((layer || menu) as u32)
            .event_mask(if layer { EventMask::NO_EVENT } else { events });
        let (width, height) = ((area.right - area.left).max(1) as u16, (area.bottom - area.top).max(1) as u16);
        let class = WindowClass::INPUT_OUTPUT;
        link.create_window(server.depth, window, server.root, area.left as i16, area.top as i16, width, height, 0, class, server.visual, &look)?;
        let set = |name, kind: Atom, values: &[u32]| link.change_property32(PropMode::REPLACE, window, name, kind, values);
        let text = |name: Atom, kind: Atom, value: &[u8]| link.change_property8(PropMode::REPLACE, window, name, kind, value);
        text(atoms._NET_WM_NAME, atoms.UTF8_STRING, title.as_bytes())?;
        text(AtomEnum::WM_NAME.into(), AtomEnum::STRING.into(), title.as_bytes())?;
        text(AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into(), b"khotkhot\0KhotKhot\0")?;
        set(atoms._NET_WM_PID, AtomEnum::CARDINAL.into(), &[std::process::id()])?;
        let kind = if layer {
            atoms._NET_WM_WINDOW_TYPE_NOTIFICATION
        } else if menu {
            atoms._NET_WM_WINDOW_TYPE_POPUP_MENU
        } else {
            atoms._NET_WM_WINDOW_TYPE_NORMAL
        };
        set(atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM.into(), &[kind])?;
        // The page draws its own title bar.
        set(atoms._MOTIF_WM_HINTS, atoms._MOTIF_WM_HINTS, &[2, 0, 0, 0, 0])?;
        set(atoms.WM_PROTOCOLS, AtomEnum::ATOM.into(), &[atoms.WM_DELETE_WINDOW, atoms._NET_WM_PING])?;
        if layer {
            set(atoms._NET_WM_STATE, AtomEnum::ATOM.into(), &[atoms._NET_WM_STATE_ABOVE, atoms._NET_WM_STATE_SKIP_TASKBAR])?;
            // The mouse goes through.
            let nothing = link.generate_id()?;
            link.xfixes_create_region(nothing, &[])?;
            link.xfixes_set_window_shape_region(window, SK::INPUT, 0, 0, nothing)?;
            link.xfixes_destroy_region(nothing)?;
        }
        Ok(handle(window))
    };
    with(make).ok_or_else(|| Error("no window".into()))
}

pub fn destroy(window: HWND) {
    if UNDER.get() == Some(id(window)) {
        UNDER.set(None);
    }
    with(|server| {
        server.link.destroy_window(id(window))?;
        Ok(())
    });
}

pub fn place(window: HWND, area: &RECT) {
    with(|server| {
        server.hint(id(window), area)?;
        let size = ((area.right - area.left).max(1) as u32, (area.bottom - area.top).max(1) as u32);
        let place = ConfigureWindowAux::new().x(area.left).y(area.top).width(size.0).height(size.1);
        server.link.configure_window(id(window), &place)?;
        Ok(())
    });
}

pub fn show(window: HWND, active: bool) {
    with(|server| {
        server.link.map_window(id(window))?;
        Ok(())
    });
    raise(window);
    if active {
        focus(window);
    }
}

pub fn hide(window: HWND) {
    if UNDER.get() == Some(id(window)) {
        UNDER.set(None);
    }
    with(|server| {
        // Window managers want to hear about it as well.
        let gone = UnmapNotifyEvent { response_type: UNMAP_NOTIFY_EVENT, sequence: 0, event: server.root, window: id(window), from_configure: false };
        server.link.unmap_window(id(window))?;
        server.link.send_event(false, server.root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, gone)?;
        Ok(())
    });
}

pub fn raise(window: HWND) {
    with(|server| {
        server.link.configure_window(id(window), &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
        Ok(())
    });
}

pub fn focus(window: HWND) {
    with(|server| {
        let window = id(window);
        // Menus are not known to the window manager.
        if server.link.get_window_attributes(window)?.reply()?.override_redirect {
            server.link.set_input_focus(InputFocus::POINTER_ROOT, window, CURRENT_TIME)?;
        } else {
            server.tell(window, server.atoms._NET_ACTIVE_WINDOW, [2, CURRENT_TIME, 0, 0, 0])?;
        }
        Ok(())
    });
}

pub fn minimize(window: HWND) {
    with(|server| server.tell(id(window), server.atoms.WM_CHANGE_STATE, [3, 0, 0, 0, 0]));
}

pub fn strength(window: HWND, share: f32) {
    let value = (share.clamp(0.0, 1.0) as f64 * u32::MAX as f64) as u32;
    let name = |server: &Server| server.atoms._NET_WM_WINDOW_OPACITY;
    with(|server| {
        server.link.change_property32(PropMode::REPLACE, id(window), name(server), AtomEnum::CARDINAL, &[value])?;
        Ok(())
    });
}

pub fn cursor(shape: usize) {
    if SHAPE.replace(shape) != shape {
        with(|server| {
            let look = ChangeWindowAttributesAux::new().cursor(server.cursors[shape.min(2)]);
            UNDER.get().map(|window| server.link.change_window_attributes(window, &look)).transpose()?;
            Ok(())
        });
    }
}

pub fn under_mouse() -> Option<HWND> {
    UNDER.get().map(handle)
}

/// With Wayland, this stands still while the mouse is over the windows of programs that use Wayland.
pub fn mouse() -> POINT {
    with(|server| {
        let at = server.link.query_pointer(server.root)?.reply()?;
        Ok(POINT { x: at.root_x as i32, y: at.root_y as i32 })
    })
    .unwrap_or_default()
}

pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Whether the system itself notices shortcuts from `grab`.
pub fn grabs() -> bool {
    !is_wayland()
}

/// Whether windows can be see-through and have round corners.
pub fn is_composited() -> bool {
    with(|server| Ok(server.depth == 32 && server.link.get_selection_owner(server.atoms._NET_WM_CM_S0)?.reply()?.owner != NONE)).unwrap_or(false)
}

/// Pixels of a picture for each unit of a window. Windows are measured in pixels here.
pub fn density() -> f32 {
    1.0
}

pub fn screens() -> Vec<Screen> {
    if SCREENS.with_borrow(Vec::is_empty) {
        let list = with(|server| {
            let whole = server.link.get_geometry(server.root)?.reply()?;
            let whole = RECT { left: 0, top: 0, right: whole.width as i32, bottom: whole.height as i32 };
            let monitors = server.link.randr_get_monitors(server.root, true).ok().and_then(|monitors| monitors.reply().ok());
            let area = |at: &randr::MonitorInfo| {
                let (left, top) = (at.x as i32, at.y as i32);
                RECT { left, top, right: left + at.width as i32, bottom: top + at.height as i32 }
            };
            let mut areas: Vec<RECT> = monitors.iter().flat_map(|monitors| monitors.monitors.iter().map(area)).collect();
            if areas.is_empty() {
                areas.push(whole);
            }
            // One rectangle for all screens together, so it says nothing about panels between two of them.
            let free = server.numbers(server.root, server.atoms._NET_WORKAREA).filter(|free| free.len() >= 4);
            let free = free.map_or(whole, |free| {
                let [x, y, w, h] = [free[0], free[1], free[2], free[3]].map(|value| value as i32);
                RECT { left: x, top: y, right: x + w, bottom: y + h }
            });
            let work = |area: RECT| {
                let work = RECT {
                    left: area.left.max(free.left),
                    top: area.top.max(free.top),
                    right: area.right.min(free.right),
                    bottom: area.bottom.min(free.bottom),
                };
                if work.right > work.left && work.bottom > work.top { work } else { area }
            };
            Ok(areas.into_iter().map(|area| Screen { area, work: work(area), scale: server.scale }).collect())
        });
        SCREENS.set(list.unwrap_or_else(|| {
            let area = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
            vec![Screen { area, work: area, scale: 1.0 }]
        }));
    }
    SCREENS.with_borrow(Clone::clone)
}

/// Shows a part of a picture in a window. The picture has red, green, blue and transparency for each pixel, already
/// weakened by its transparency. `round` is the radius of the corners.
pub fn put(window: HWND, picture: &[u8], width: usize, area: RECT, round: f32) {
    let height = picture.len() / 4 / width.max(1);
    let (left, right) = (area.left.clamp(0, width as i32) as usize, area.right.clamp(0, width as i32) as usize);
    let (top, bottom) = (area.top.clamp(0, height as i32) as usize, area.bottom.clamp(0, height as i32) as usize);
    if left >= right || top >= bottom {
        return;
    }
    let round = if round > 0.0 && is_composited() { round } else { 0.0 };
    let edge = |at: usize, length: usize| (round - at.min(length - 1 - at) as f32 - 0.5).max(0.0);
    with(|server| {
        // One request must not be too long.
        let rows = ((server.link.maximum_request_bytes() - 64) / ((right - left) * 4)).max(1);
        for start in (top..bottom).step_by(rows) {
            let end = (start + rows).min(bottom);
            let mut data = Vec::with_capacity((right - left) * (end - start) * 4);
            for y in start..end {
                let row = &picture[(y * width + left) * 4..(y * width + right) * 4];
                let down = edge(y, height);
                for (x, pixel) in row.chunks_exact(4).enumerate() {
                    let across = if down > 0.0 { edge(x + left, width) } else { 0.0 };
                    if across > 0.0 {
                        let keep = 1.0 - (across.hypot(down) - round + 0.5).clamp(0.0, 1.0);
                        data.extend([2, 1, 0, 3].map(|part| (pixel[part] as f32 * keep) as u8));
                    } else {
                        data.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
                    }
                }
            }
            let (w, h) = ((right - left) as u16, (end - start) as u16);
            server.link.put_image(ImageFormat::Z_PIXMAP, id(window), server.pen, w, h, left as i16, start as i16, 0, server.depth, &data)?;
        }
        Ok(())
    });
}

/// Calls `act` whenever another window comes to the front.
pub fn watch_front(act: fn()) {
    FRONT.set(Some(act));
}

/// The kind of the program in front, in lowercase, and whether it is this one. Programs that use Wayland are not known.
pub fn front() -> Option<(String, bool)> {
    with(|server| {
        let window = server.numbers(server.root, server.atoms._NET_ACTIVE_WINDOW).and_then(|list| list.first().copied()).unwrap_or(NONE);
        let class = server.link.get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?.reply()?;
        // Two names, each with a zero after it. The second one is the kind.
        let name = class.value.split(|byte| *byte == 0).nth(1).map(|name| String::from_utf8_lossy(name).to_lowercase());
        Ok(name.filter(|name| !name.is_empty()).map(|name| (name, is_ours(window))))
    })
    .flatten()
}

/// Asks for a key together with Alt and Shift, or gives it back. Returns whether it was free. With Wayland, `hear` has
/// to notice it instead.
pub fn grab(id: usize, scan: u16, on: bool) -> bool {
    crate::shortcut(id, scan, on);
    let Some(code) = hear::code(scan).filter(|_| !is_wayland()) else { return on };
    with(|server| {
        let mut free = true;
        // Caps Lock and Num Lock must not matter.
        for lock in [ModMask::default(), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2] {
            let (keys, code) = (ModMask::M1 | ModMask::SHIFT | lock, code as u8 + 8);
            if on {
                let asked = server.link.grab_key(false, server.root, keys, code, GrabMode::ASYNC, GrabMode::ASYNC)?;
                free &= asked.check().is_ok();
            } else {
                server.link.ungrab_key(code, server.root, keys)?;
            }
        }
        Ok(free)
    })
    .unwrap_or(false)
}

/// Keeps every key away from other programs, or lets them through again.
pub fn hold_keys(on: bool) {
    if is_wayland() {
        return hear::hold_devices(on);
    }
    with(|server| {
        if on {
            server.link.grab_keyboard(false, server.root, CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)?.reply()?;
        } else {
            server.link.ungrab_keyboard(CURRENT_TIME)?;
        }
        Ok(())
    });
}

/// What the keyboard and the mouse hold down, as X11 knows it.
fn mask() -> u16 {
    with(|server| Ok(server.link.query_pointer(server.root)?.reply()?.mask.into())).unwrap_or(0)
}

/// Which of Ctrl, Shift, Alt and the Super key are down. None where nobody can tell.
pub fn modifiers() -> Option<[bool; 4]> {
    let mask = (!is_wayland()).then(mask)?;
    Some([KeyButMask::CONTROL, KeyButMask::SHIFT, KeyButMask::MOD1, KeyButMask::MOD4].map(|one| mask & u16::from(one) != 0))
}

/// What a key writes in the layout that is in use.
pub fn typed(scan: u16, shift: bool) -> Option<String> {
    let key = u8::try_from(hear::code(scan)?).ok().filter(|key| *key <= 247)?;
    let mask = mask();
    // Two bits hold the number of the layout. X11 tells about two of them in this way.
    let second = mask >> 13 & 3 == 1;
    let signs = with(|server| Ok(server.link.get_keyboard_mapping(key + 8, 1)?.reply()?.keysyms))?;
    let sign = |at: usize| signs.get(at).copied().filter(|sign| *sign != 0);
    let start = if second && sign(2).is_some() { 2 } else { 0 };
    let plain = xkeysym::Keysym::new(sign(start)?).key_char()?;
    let letter = plain.is_alphabetic();
    let caps = letter && mask & u16::from(KeyButMask::LOCK) != 0;
    let above = sign(start + 1).and_then(|sign| xkeysym::Keysym::new(sign).key_char());
    let sign = if shift != caps { above.unwrap_or(plain) } else { plain };
    (!sign.is_control() && !sign.is_whitespace()).then(|| sign.to_string())
}

/// Folders of the user: for data, for settings, and for things that last until the computer is turned off.
fn folder(name: &str, usual: &str) -> std::path::PathBuf {
    let home = || std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(usual);
    std::env::var_os(name).filter(|value| !value.is_empty()).map_or_else(home, Into::into)
}

pub fn data() -> std::path::PathBuf {
    folder("XDG_DATA_HOME", ".local/share")
}

pub fn settings() -> std::path::PathBuf {
    folder("XDG_CONFIG_HOME", ".config")
}

pub fn runtime() -> std::path::PathBuf {
    let place = folder("XDG_RUNTIME_DIR", ".cache");
    // The sandbox shares only this one between two copies.
    std::env::var_os("FLATPAK_ID").map_or(place.clone(), |id| place.join("app").join(id))
}

pub fn animations() -> bool {
    true
}

fn bell() -> &'static [RawFd; 2] {
    static BELL: OnceLock<[RawFd; 2]> = OnceLock::new();
    BELL.get_or_init(|| {
        let mut ends = [-1; 2];
        unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) };
        ends
    })
}

/// Ends the wait of the thread that handles messages.
pub fn wake() {
    // When the pipe is full, the thread wakes anyway.
    unsafe { libc::write(bell()[1], [0u8].as_ptr().cast(), 1) };
}

/// Brings in what happened, and waits for something when there is nothing. None waits for as long as it takes.
pub fn pump(wait: Option<Duration>) {
    let mut any = false;
    // Only the last of many movements counts.
    let mut last: Option<MotionNotifyEvent> = None;
    while let Some(event) = with(|server| Ok(server.link.poll_for_event()?)).flatten() {
        any = true;
        if let Event::MotionNotify(event) = event {
            last = Some(event);
            continue;
        }
        last.take().iter().for_each(motion);
        answer(event);
    }
    last.iter().for_each(motion);
    if any || wait == Some(Duration::ZERO) {
        return;
    }
    let screen = SERVER.with(|server| server.get().and_then(Option::as_ref).map_or(-1, |server| server.link.stream().as_raw_fd()));
    let mut list = [screen, bell()[0]].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    let ms = wait.map_or(-1, |wait| wait.as_millis().min(60_000) as i32 + 1);
    unsafe {
        libc::poll(list.as_mut_ptr(), 2, ms);
        if list[0].revents & (libc::POLLHUP | libc::POLLERR) != 0 {
            // The session has ended.
            std::process::exit(0);
        }
        let mut rest = [0u8; 256];
        while libc::read(bell()[0], rest.as_mut_ptr().cast(), rest.len()) > 0 {}
    }
}

fn motion(event: &MotionNotifyEvent) {
    SHIFT.store(event.state.contains(KeyButMask::SHIFT), Relaxed);
    crate::moved(handle(event.event), POINT { x: event.event_x as i32, y: event.event_y as i32 });
}

fn answer(event: Event) {
    match event {
        Event::Expose(event) => {
            let (left, top) = (event.x as i32, event.y as i32);
            let area = RECT { left, top, right: left + event.width as i32, bottom: top + event.height as i32 };
            unsafe { InvalidateRect(handle(event.window), Some(&area), false) };
        }
        Event::ButtonPress(event) => {
            let (window, at) = (handle(event.event), POINT { x: event.event_x as i32, y: event.event_y as i32 });
            match event.detail {
                1 | 3 => {
                    if crate::pressed(window, at, event.detail == 3) {
                        with(|server| {
                            // The window manager moves the window from here on.
                            server.link.ungrab_pointer(CURRENT_TIME)?;
                            let (x, y) = (event.root_x as i32 as u32, event.root_y as i32 as u32);
                            server.tell(event.event, server.atoms._NET_WM_MOVERESIZE, [x, y, 8, 1, 1])
                        });
                    }
                }
                4 => crate::wheeled(window, at, 120),
                5 => crate::wheeled(window, at, -120),
                _ => {}
            }
        }
        Event::ButtonRelease(event) if matches!(event.detail, 1 | 3) => {
            crate::released(handle(event.event), POINT { x: event.event_x as i32, y: event.event_y as i32 }, event.detail == 3);
        }
        Event::EnterNotify(event) => {
            UNDER.set(Some(event.event));
            SHAPE.set(usize::MAX);
        }
        Event::LeaveNotify(event) => {
            if UNDER.get() == Some(event.event) {
                UNDER.set(None);
            }
            let _ = unsafe { PostMessageW(handle(event.event), WM_MOUSELEAVE, WPARAM(0), LPARAM(0)) };
        }
        Event::KeyPress(event) if is_ours(event.event) => {
            SHIFT.store(event.state.contains(KeyButMask::SHIFT), Relaxed);
            let key = match event.detail.wrapping_sub(8) {
                1 => VK_ESCAPE,
                15 => VK_TAB,
                28 | 96 => VK_RETURN,
                57 => VK_SPACE,
                102 => VK_HOME,
                103 => VK_UP,
                105 => VK_LEFT,
                106 => VK_RIGHT,
                107 => VK_END,
                108 => VK_DOWN,
                _ => return,
            };
            key_down(handle(event.event), key, event.state.contains(KeyButMask::MOD1));
        }
        // A shortcut from `grab`, with its scan code.
        Event::KeyPress(event) => {
            if let Some(id) = crate::shortcut_of(hear::scan(event.detail as u16 - 8)) {
                let _ = unsafe { PostMessageW(crate::MAIN.get(), WM_HOTKEY, WPARAM(id), LPARAM(0)) };
            }
        }
        Event::FocusIn(event) | Event::FocusOut(event) => {
            // Shortcuts of other programs take the keyboard for a moment.
            let passing = matches!(event.mode, NotifyMode::GRAB | NotifyMode::UNGRAB) || event.detail == NotifyDetail::POINTER;
            if !passing && is_ours(event.event) {
                crate::activated(handle(event.event), event.response_type & 0x7f == FOCUS_IN_EVENT);
            }
        }
        Event::ConfigureNotify(event) => {
            let place = with(|server| {
                let at = server.link.translate_coordinates(event.window, server.root, 0, 0)?.reply()?;
                Ok((at.dst_x as i32, at.dst_y as i32))
            });
            let Some((x, y)) = place else { return };
            change(handle(event.window), |window| {
                let size = window.whole();
                window.area = RECT { left: x, top: y, right: x + size.right, bottom: y + size.bottom };
            });
        }
        Event::ClientMessage(event) => {
            let wanted = event.data.as_data32();
            with(|server| {
                if wanted[0] == server.atoms.WM_DELETE_WINDOW {
                    let _ = unsafe { PostMessageW(handle(event.window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                } else if wanted[0] == server.atoms._NET_WM_PING {
                    let reply = ClientMessageEvent { window: server.root, ..event };
                    server.link.send_event(false, server.root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, reply)?;
                }
                Ok(())
            });
        }
        Event::PropertyNotify(event) => {
            let front = with(|server| {
                if event.atom == server.atoms._NET_WORKAREA {
                    SCREENS.set(Vec::new());
                }
                Ok(event.window == server.root && event.atom == server.atoms._NET_ACTIVE_WINDOW)
            });
            if let (Some(true), Some(act)) = (front, FRONT.get()) {
                act();
            }
        }
        Event::RandrScreenChangeNotify(_) => {
            SCREENS.set(Vec::new());
            let _ = unsafe { PostMessageW(crate::MAIN.get(), WM_DISPLAYCHANGE, WPARAM(0), LPARAM(0)) };
        }
        _ => {}
    }
}
