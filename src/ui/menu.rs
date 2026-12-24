//! The menu of the tray icon: a small one with the switch and the volume, and beside it a panel with the favorites, or
//! with the types of sound and the sounds of one type.

use super::*;
use crate::access::{self, Handler, Ready};
use crate::draw::{Canvas, Tools};
use crate::motion::{self, Motion};
use crate::{HIDE_MENU, open, with};
use accesskit::{NodeId, Role, Tree, TreeUpdate};
use accesskit_windows::Adapter;
use std::cell::RefCell;
use std::mem::size_of;
use std::sync::mpsc::Sender;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const FRAME: u32 = WM_APP;
const LIST_TIMER: usize = 1;
/// How long the mouse rests on an item before its sounds open. It is longer while others are open, because the way to
/// them can cross another item.
const REST_MS: [u32; 2] = [60, 220];
const TYPE_REST_MS: u32 = 110;
const WIDTH: f32 = 268.0;
/// The columns of the panel.
const TYPES: f32 = 134.0;
const SOUNDS: f32 = 232.0;
const ROW: f32 = 33.0;
/// Between the edge of a window and its rows.
const PAD: f32 = 6.0;
/// The most rows that the panel shows at once.
const LONGEST: usize = 11;
const HEADER: f32 = 54.0;
const SLIDER: Rect = rect(44.0, 68.0, WIDTH - 104.0, 24.0);
/// How far the windows slide while they appear.
const SLIDE: f32 = 12.0;
const WAVES: &str = "M3,8 V12 M6.5,5 V15 M10,2.5 V17.5 M13.5,6 V14 M17,8.5 V11.5";
const LEAVE: &str = "M10,2.5 V9.5 M6,5 Q3,7.2 3,10.8 Q3,17 10,17 Q17,17 17,10.8 Q17,7.2 14,5";

pub struct Menu {
    /// The menu, and the panel beside it.
    windows: [HWND; 2],
    adapter: Adapter,
    surfaces: [Option<(Tools, Canvas)>; 2],
    motion: RefCell<Motion>,
    frames: Sender<()>,
    scale: f32,
    glass: bool,
    work: RECT,
    /// Where the windows are on the screen.
    places: [RECT; 2],
    /// The type whose sounds are shown, or `FAVORITES`, which has the panel for itself.
    kind: Option<usize>,
    offset: f32,
    /// The item under the mouse, or the one that the arrow keys have reached.
    hot: Option<Id>,
    /// Held by the mouse.
    held: Option<Id>,
    /// Windows also reports a mouse that did not move.
    mouse: POINT,
    /// Where each window comes from while it appears, in pixels, and how much of it was shown last.
    from: [(f32, f32); 2],
    shown: [f32; 2],
    /// Whether the newest type is below the one before, 1, or above it, -1.
    turn: f32,
    born: Instant,
}

impl Drop for Menu {
    fn drop(&mut self) {
        // The surfaces go before their windows.
        self.surfaces = [None, None];
        for window in self.windows {
            let _ = unsafe { DestroyWindow(window) };
        }
    }
}

impl Menu {
    fn new(at: POINT, height: f32, dark: bool, transparency: bool, still: bool) -> Result<Menu> {
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dpi, mut same) = (96, 96);
        unsafe {
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(monitor, &mut screen);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        }
        let work = screen.rcWork;
        // Shrink to fit a small screen.
        let scale = (dpi as f32 / 96.0).min((work.bottom - work.top) as f32 / (height + 16.0));
        let root = create(None)?;
        let windows = [root, create(Some(root))?];
        let glass = windows.map(|window| dress(window, dark)) == [true; 2] && transparency;
        let mut motion = Motion::new();
        motion.off = still;
        let mut menu = Menu {
            windows,
            adapter: Adapter::new(root, false, Handler::new(root)),
            surfaces: [None, None],
            motion: RefCell::new(motion),
            frames: motion::clock(root, FRAME),
            scale,
            glass,
            work,
            places: [RECT::default(); 2],
            kind: None,
            offset: 0.0,
            hot: None,
            held: None,
            mouse: at,
            from: [(0.0, 0.0); 2],
            shown: [-1.0; 2],
            turn: 1.0,
            born: Instant::now(),
        };
        let (width, tall) = ((WIDTH * scale) as i32, (height * scale) as i32);
        // Right and down from the mouse, or the other way where there is no room. The nearest item could be Quit, so it
        // is not under the mouse at once.
        let gap = (8.0 * scale) as i32;
        let x = if at.x + width > work.right { at.x - width } else { at.x };
        let y = if at.y + gap + tall > work.bottom { at.y - tall - gap } else { at.y + gap };
        menu.put(0, x, y, width, tall, (0.0, if y < at.y { SLIDE } else { -SLIDE }));
        Ok(menu)
    }

    /// Shows one of the windows, but not off the screen. It slides in by `from`.
    fn put(&mut self, pane: usize, x: i32, y: i32, width: i32, height: i32, from: (f32, f32)) {
        let gap = (6.0 * self.scale) as i32;
        let x = x.min(self.work.right - gap - width).max(self.work.left + gap);
        let y = y.min(self.work.bottom - gap - height).max(self.work.top + gap);
        self.places[pane] = RECT { left: x, top: y, right: x + width, bottom: y + height };
        self.surfaces[pane] = None;
        self.from[pane] = (from.0 * self.scale, from.1 * self.scale);
        let motion = self.motion.get_mut();
        let start = if motion.off { 1.0 } else { 0.0 };
        motion.reset(Part::Page, pane as u64, start);
        unsafe {
            let show = if IsWindowVisible(self.windows[0]).as_bool() { SWP_SHOWWINDOW } else { SWP_NOACTIVATE };
            let _ = SetWindowPos(self.windows[pane], HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE | show);
        }
        self.shown[pane] = -1.0;
        self.slide(pane);
        self.redraw(pane);
    }

    /// Moves a window to where it is on its way, as strong as it is by now.
    fn slide(&mut self, pane: usize) {
        let shown = self.motion.borrow().value(Part::Page, pane as u64);
        if std::mem::replace(&mut self.shown[pane], shown) == shown {
            return;
        }
        let (place, from) = (&self.places[pane], self.from[pane]);
        let along = |end: i32, from: f32| end + (from * (1.0 - shown)).round() as i32;
        unsafe {
            // Before the move, so that the first place is not seen.
            let _ = SetLayeredWindowAttributes(self.windows[pane], COLORREF(0), (shown.min(1.0) * 255.0) as u8, LWA_ALPHA);
            let keep = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(self.windows[pane], None, along(place.left, from.0), along(place.top, from.1), 0, 0, keep);
        }
    }

    fn redraw(&self, pane: usize) {
        let _ = unsafe { InvalidateRect(self.windows[pane], None, false) };
    }

    /// The window at a place on the screen, and the place in it.
    fn locate(&self, at: POINT) -> Option<(usize, f32, f32)> {
        let inside = |place: &RECT| unsafe { PtInRect(place, at) }.as_bool();
        let pane = if self.kind.is_some() && inside(&self.places[1]) { 1 } else { inside(&self.places[0]).then_some(0)? };
        let place = &self.places[pane];
        Some((pane, (at.x - place.left) as f32 / self.scale, (at.y - place.top) as f32 / self.scale))
    }

    fn glide(&self, pane: usize, part: Part, id: u64, to: f32, ms: u64) -> f32 {
        // Each window is drawn whole, so the area only names it.
        let (value, moving) = self.motion.borrow_mut().ease(part, id, to, ms, rect(pane as f32, 0.0, 0.0, 0.0), Instant::now());
        if moving {
            let _ = self.frames.send(());
        }
        value
    }

    /// How wide the column of types is, when it is there.
    fn types(&self) -> f32 {
        if self.kind == Some(FAVORITES) { 0.0 } else { TYPES }
    }

    fn list_height(&self) -> f32 {
        (self.places[1].bottom - self.places[1].top) as f32 / self.scale
    }

    fn close_list(&mut self) {
        if self.kind.take().is_some() {
            let _ = unsafe { ShowWindow(self.windows[1], SW_HIDE) };
            self.redraw(0);
        }
    }

    /// Opens or closes the list for the item under the mouse, after a moment. The arrow keys only close it.
    fn follow(&mut self, by_mouse: bool) {
        if !by_mouse {
            if self.hot.is_some_and(|hot| pane_of(hot) == 0) && self.hot != self.kind.map(opener) {
                self.close_list();
            }
            return;
        }
        let window = self.windows[0];
        unsafe {
            // Sounds are chosen by a click only.
            match self.hot {
                None | Some(Id::Row(_) | Id::Listen(_)) => {
                    let _ = KillTimer(window, LIST_TIMER);
                }
                Some(hot) => {
                    let rest = if pane_of(hot) == 1 { TYPE_REST_MS } else { REST_MS[self.kind.is_some() as usize] };
                    SetTimer(window, LIST_TIMER, rest, None);
                }
            }
        }
    }
}

/// The window that has an item.
fn pane_of(id: Id) -> usize {
    matches!(id, Id::Row(_) | Id::Listen(_) | Id::Kind(0..FAVORITES)) as usize
}

/// The item of the menu that opens the panel for a type.
fn opener(kind: usize) -> Id {
    if kind == FAVORITES { Id::Kind(FAVORITES) } else { Id::Voice }
}

fn create(owner: Option<HWND>) -> Result<HWND> {
    const CLASS: PCWSTR = w!("KhotKhot.Menu");
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(on_message),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        // Fails after the first time, when the class is already there.
        RegisterClassExW(&class);
        // The arrow keys stay with the menu while the list is open.
        let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | if owner.is_some() { WS_EX_NOACTIVATE } else { WINDOW_EX_STYLE(0) };
        CreateWindowExW(style, CLASS, w!("KhotKhot menu"), WS_POPUP, 0, 0, 0, 0, owner.unwrap_or_default(), None, module, None)
    }
}

/// Round corners, a shadow and acrylic. Returns whether this Windows has acrylic.
fn dress(window: HWND, dark: bool) -> bool {
    let set = |attribute, value: u32| unsafe { DwmSetWindowAttribute(window, attribute, &value as *const u32 as _, 4) }.is_ok();
    set(DWMWA_NCRENDERING_POLICY, DWMNCRP_ENABLED.0 as u32);
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    let glass = set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW.0 as u32);
    let all = if glass { -1 } else { 1 };
    let margins = MARGINS { cxLeftWidth: all, cxRightWidth: all, cyTopHeight: all, cyBottomHeight: all };
    let _ = unsafe { DwmExtendFrameIntoClientArea(window, &margins) };
    glass
}

impl App {
    /// The items of the menu while the sounds of `open` are shown, the lines between their groups, and its height.
    fn menu_items(&self, open: Option<usize>) -> (Vec<Item>, Vec<f32>, f32) {
        let row = |id, y: f32, height, kind, label: &str| Item { id, area: rect(PAD, y, WIDTH - PAD * 2.0, height), kind, label: label.into() };
        let mut items = vec![
            row(Id::Power, PAD, HEADER, Kind::Switch(!self.settings.paused), "Typing sounds"),
            row(Id::Volume, PAD + HEADER, 40.0, Kind::Slider(self.settings.volume, 0, 200), "Volume"),
        ];
        let favorites = (0..self.voices.len()).any(|i| self.is_favorite(i));
        let favorites = favorites.then_some((Id::Kind(FAVORITES), Kind::Tab(open == Some(FAVORITES)), "Favorites"));
        let sounds = (Id::Voice, Kind::Tab(open.is_some_and(|kind| kind != FAVORITES)), "Sounds");
        let strokes = (Id::Turn(Dial::Shown), Kind::Switch(self.settings.dials.on(Dial::Shown)), "Show keystrokes");
        let groups = [
            favorites.into_iter().chain([sounds, strokes]).collect::<Vec<_>>(),
            vec![(Id::Open, Kind::Button, "Open KhotKhot"), (Id::Page, Kind::Button, "Settings")],
            vec![(Id::Quit, Kind::Button, "Quit")],
        ];
        let (mut lines, mut y) = (Vec::new(), PAD + HEADER + 42.0);
        for group in groups {
            lines.push(y + 5.0);
            y += 11.0;
            for (id, kind, label) in group {
                items.push(row(id, y, ROW, kind, label));
                y += ROW;
            }
        }
        (items, lines, y + PAD)
    }

    /// The types that have sounds.
    fn type_items(&self, menu: &Menu) -> Vec<Item> {
        if menu.kind.is_none_or(|kind| kind == FAVORITES) {
            return Vec::new();
        }
        let kinds = (0..KINDS.len()).filter(|&kind| self.voices.iter().any(|voice| voice.kind == kind));
        let row = |(n, kind): (usize, usize)| Item {
            id: Id::Kind(kind),
            area: rect(PAD, PAD + ROW * n as f32, TYPES - PAD * 2.0, ROW),
            kind: Kind::Tab(menu.kind == Some(kind)),
            label: KINDS[kind].into(),
        };
        kinds.enumerate().map(row).collect()
    }

    /// The sounds of the open type, where they are once scrolling has settled.
    fn list_items(&self, menu: &Menu) -> Vec<Item> {
        let Some(kind) = menu.kind else { return Vec::new() };
        let voices = (0..self.voices.len()).filter(|&i| self.is_in(i, kind));
        let row = |(n, i): (usize, usize)| Item {
            id: Id::Row(i),
            area: rect(menu.types() + PAD, PAD + ROW * n as f32 - menu.offset, SOUNDS - PAD * 2.0, ROW),
            kind: Kind::Row(i == self.voice),
            label: self.voices[i].name.clone(),
        };
        voices.enumerate().map(row).collect()
    }

    /// Later items are on top.
    fn panel_items(&self, menu: &Menu) -> Vec<Item> {
        let mut items = self.type_items(menu);
        for item in self.list_items(menu) {
            let Id::Row(voice) = item.id else { continue };
            let label = format!("{} {}", if self.is_heard(voice) { "Stop" } else { "Listen to" }, item.label);
            let listen = Item { id: Id::Listen(voice), area: item.area.inset(item.area.w - ROW, 0.0, 0.0, 0.0), kind: Kind::Button, label };
            items.extend([item, listen]);
        }
        items
    }

    fn menu_item_at(&self, menu: &Menu, at: POINT) -> Option<Id> {
        let (pane, x, y) = menu.locate(at)?;
        let items = if pane == 0 { self.menu_items(menu.kind).0 } else { self.panel_items(menu) };
        items.iter().rfind(|item| item.area.contains(x, y)).map(|item| item.id)
    }

    /// Lends the menu out, because its methods need the rest of the app too.
    fn lend<T>(&mut self, act: impl FnOnce(&mut App, &mut Menu) -> T) -> Option<T> {
        let mut menu = self.menu.take()?;
        let result = act(self, &mut menu);
        self.menu = Some(menu);
        Some(result)
    }

    pub fn open_menu(&mut self, at: POINT) -> Option<HWND> {
        let height = self.menu_items(None).2;
        let menu = Menu::new(at, height, self.theme.dark, self.transparency, self.motion.get_mut().off).ok()?;
        self.menu.insert(menu).windows[0].into()
    }

    /// Whether a window is the menu or its list.
    pub fn is_menu(&self, window: HWND) -> bool {
        self.menu.as_ref().is_some_and(|menu| menu.windows.contains(&window))
    }

    /// Shows a change that came from the menu or from elsewhere.
    pub fn refresh_menu(&mut self) {
        let Some(menu) = &self.menu else { return };
        [0, 1].into_iter().for_each(|pane| menu.redraw(pane));
        let tree = self.menu_tree(menu);
        let events = self.menu.as_mut().and_then(|menu| menu.adapter.update_if_active(|| tree));
        self.events.extend(events);
    }

    /// The menu for screen readers. The list is a part of it, beside its own window.
    fn menu_tree(&self, menu: &Menu) -> TreeUpdate {
        let beside = |edge: fn(&RECT) -> i32| (edge(&menu.places[1]) - edge(&menu.places[0])) as f32 / menu.scale;
        let (x, y) = (beside(|place| place.left), beside(|place| place.top));
        let list = self.panel_items(menu).into_iter().map(|item| Item { area: item.area.inset(x, y, -x, -y), ..item });
        let items: Vec<Item> = self.menu_items(menu.kind).0.into_iter().chain(list).collect();
        let mut root = accesskit::Node::new(Role::Menu);
        root.set_label("KhotKhot");
        root.set_children(items.iter().map(|item| NodeId(item.id.code())).collect::<Vec<_>>());
        let mut nodes = vec![(NodeId(0), root)];
        nodes.extend(items.iter().map(|item| {
            let mut node = access::node(self, item, 0.0, menu.scale as f64);
            match item.kind {
                Kind::Row(_) => node.set_role(Role::MenuItemRadio),
                Kind::Tab(open) => {
                    node.set_role(Role::MenuItem);
                    node.set_expanded(open);
                    if item.id == Id::Voice {
                        node.set_value(self.voices[self.voice].name.as_str());
                    }
                }
                Kind::Button => node.set_role(Role::MenuItem),
                _ => {}
            }
            (NodeId(item.id.code()), node)
        }));
        let focus = menu.hot.filter(|hot| items.iter().any(|item| item.id == *hot)).map_or(0, Id::code);
        TreeUpdate { nodes, tree: Some(Tree::new(NodeId(0))), focus: NodeId(focus) }
    }

    fn open_list(&mut self, kind: usize) {
        self.lend(|app, menu| {
            if menu.kind == Some(kind) {
                return;
            }
            let Some(row) = app.menu_items(None).0.into_iter().find(|item| item.id == opener(kind)) else { return };
            let before = menu.kind.replace(kind);
            menu.offset = 0.0;
            menu.turn = if before.is_some_and(|before| before > kind) { -1.0 } else { 1.0 };
            // Another type changes only the sounds.
            if before.is_none_or(|before| opener(before) != opener(kind)) {
                let count = if kind == FAVORITES { app.list_items(menu).len().min(LONGEST) } else { app.type_items(menu).len() };
                let size = |value: f32| (value * menu.scale) as i32;
                let (width, height, gap) = (size(menu.types() + SOUNDS), size(ROW * count as f32 + PAD * 2.0), size(4.0));
                let beside = menu.places[0];
                let left = beside.right + gap + width > menu.work.right;
                let right = beside.right + gap;
                let x = if left { beside.left - gap - width } else { right };
                let y = beside.top + size(row.area.y - PAD);
                menu.put(1, x, y, width, height, (if left { SLIDE } else { -SLIDE }, 0.0));
            }
            app.reveal_in_list(menu, app.voice);
            let motion = menu.motion.get_mut();
            motion.reset(Part::Scroll, 0, menu.offset);
            motion.reset(Part::Fresh, 0, 0.0);
        });
        self.refresh_menu();
    }

    /// Scrolls until a sound is in view.
    fn reveal_in_list(&self, menu: &mut Menu, voice: usize) {
        let Some(row) = self.list_items(menu).into_iter().find(|item| item.id == Id::Row(voice)) else { return };
        let top = row.area.y + menu.offset - PAD;
        let offset = menu.offset.clamp(top + ROW + PAD * 2.0 - menu.list_height(), top);
        self.scroll_list(menu, offset);
    }

    fn scroll_list(&self, menu: &mut Menu, offset: f32) {
        let whole = self.list_items(menu).len() as f32 * ROW + PAD * 2.0;
        menu.offset = offset.clamp(0.0, (whole - menu.list_height()).max(0.0));
        menu.redraw(1);
    }

    fn point_at(&mut self, hot: Option<Id>, by_mouse: bool) {
        if let Some(menu) = self.menu.as_mut().filter(|menu| menu.hot != hot) {
            menu.hot = hot;
            menu.follow(by_mouse);
            self.refresh_menu();
        }
    }

    pub fn menu_mouse(&mut self, at: POINT) {
        let Some(menu) = self.menu.as_mut().filter(|menu| menu.mouse != at) else { return };
        menu.mouse = at;
        if menu.held == Some(Id::Volume) {
            let x = (at.x - menu.places[0].left) as f32 / menu.scale;
            return self.set_volume(value_at(SLIDER, 0.0, 200.0, x));
        }
        let hot = self.lend(|app, menu| app.menu_item_at(menu, at)).flatten();
        self.point_at(hot, true);
    }

    pub fn menu_press(&mut self, at: POINT) {
        let held = self.lend(|app, menu| {
            menu.held = app.menu_item_at(menu, at);
            menu.mouse = POINT { x: i32::MIN, y: 0 };
            menu.held
        });
        if held == Some(Some(Id::Volume)) {
            self.menu_mouse(at);
        }
        self.refresh_menu();
    }

    /// Returns a choice that also closes the menu.
    pub fn menu_release(&mut self, at: POINT) -> Option<Id> {
        let held = self.menu.as_mut()?.held.take()?;
        if held == Id::Volume {
            self.settings.save();
        } else if self.lend(|app, menu| app.menu_item_at(menu, at)).flatten() == Some(held) {
            return self.choose(held);
        }
        self.refresh_menu();
        None
    }

    /// Opens the type of the sound in use, unless another one is open.
    fn open_sounds(&mut self) {
        if self.menu.as_ref().is_some_and(|menu| menu.kind.is_none_or(|kind| kind == FAVORITES)) {
            self.open_list(self.voices[self.voice].kind);
        }
    }

    fn choose(&mut self, id: Id) -> Option<Id> {
        match id {
            Id::Power => self.set_paused(!self.settings.paused),
            // The menu stays open, so that several sounds can be tried.
            Id::Row(voice) => self.set_voice(voice),
            Id::Listen(_) | Id::Turn(_) => self.activate(id),
            Id::Voice => self.open_sounds(),
            Id::Kind(kind) => self.open_list(kind),
            Id::Open | Id::Page | Id::Quit => return Some(id),
            _ => {}
        }
        self.refresh_menu();
        None
    }

    fn menu_wheel(&mut self, at: POINT, delta: i32) {
        let steps = delta as f32 / 120.0;
        match self.menu.as_ref().and_then(|menu| menu.locate(at)) {
            Some((1, ..)) => {
                self.lend(|app, menu| app.scroll_list(menu, menu.offset - steps * ROW * 3.0));
                // Another sound is under the mouse now.
                let hot = self.lend(|app, menu| app.menu_item_at(menu, at)).flatten();
                self.point_at(hot, true);
            }
            Some((0, _, y)) if y < PAD + HEADER + 40.0 => self.nudge(Id::Volume, (steps * 5.0) as i32),
            _ => {}
        }
    }

    /// Returns a choice that also closes the menu.
    pub fn menu_key(&mut self, key: VIRTUAL_KEY, shift: bool) -> Option<Id> {
        let menu = self.menu.as_ref()?;
        let (hot, kind) = (menu.hot, menu.kind);
        let in_list = matches!(hot, Some(Id::Row(_) | Id::Listen(_)));
        let in_types = !in_list && hot.is_some_and(|hot| pane_of(hot) == 1);
        let items = match (in_list, in_types) {
            (true, _) => self.list_items(menu),
            (_, true) => self.type_items(menu),
            _ => self.menu_items(kind).0,
        };
        let last = items.len() - 1;
        let hot = hot.map(|hot| if let Id::Listen(voice) = hot { Id::Row(voice) } else { hot });
        let at = items.iter().position(|item| Some(item.id) == hot);
        let next = match key {
            VK_DOWN | VK_TAB if key == VK_DOWN || !shift => at.map_or(0, |at| if at == last { 0 } else { at + 1 }),
            VK_UP | VK_TAB => at.map_or(last, |at| if at == 0 { last } else { at - 1 }),
            VK_HOME => 0,
            VK_END => last,
            // One column back.
            VK_ESCAPE | VK_LEFT if in_list && kind != Some(FAVORITES) => {
                self.point_at(kind.map(Id::Kind), false);
                return None;
            }
            VK_ESCAPE | VK_LEFT if in_list || in_types => {
                self.menu.as_mut()?.close_list();
                self.point_at(kind.map(opener), false);
                return None;
            }
            VK_ESCAPE => {
                let _ = unsafe { PostMessageW(menu.windows[0], HIDE_MENU, WPARAM(0), LPARAM(0)) };
                return None;
            }
            VK_LEFT | VK_RIGHT if hot == Some(Id::Volume) => {
                self.nudge(Id::Volume, if key == VK_LEFT { -5 } else { 5 });
                return None;
            }
            VK_RIGHT | VK_RETURN | VK_SPACE => {
                // Space only plays a sound, as its button does.
                if let (VK_SPACE, Some(Id::Row(voice))) = (key, hot) {
                    return self.choose(Id::Listen(voice));
                }
                if !matches!(hot, Some(Id::Kind(_) | Id::Voice)) {
                    return hot.filter(|_| key != VK_RIGHT).and_then(|id| self.choose(id));
                }
                self.choose(hot?);
                let menu = self.menu.as_ref()?;
                let into = if hot == Some(Id::Voice) {
                    menu.kind.map(Id::Kind)
                } else {
                    let rows = self.list_items(menu);
                    rows.iter().find(|item| item.id == Id::Row(self.voice)).or(rows.first()).map(|item| item.id)
                };
                self.point_at(into, false);
                return None;
            }
            _ => return None,
        };
        let next = items[next].id;
        match next {
            Id::Row(voice) => {
                self.lend(|app, menu| app.reveal_in_list(menu, voice));
            }
            Id::Kind(kind) if in_types => self.open_list(kind),
            _ => {}
        }
        self.point_at(Some(next), false);
        None
    }

    /// An action from a screen reader.
    fn menu_assist(&mut self, target: u64, action: isize) -> Option<Id> {
        let menu = self.menu.as_ref()?;
        let id = self.menu_items(menu.kind).0.iter().chain(&self.panel_items(menu)).map(|item| item.id).find(|id| id.code() == target)?;
        match action {
            access::PRESS => return self.choose(id),
            access::FOCUS => self.point_at(Some(id), false),
            access::RAISE => self.nudge(id, 5),
            access::LOWER => self.nudge(id, -5),
            value if id == Id::Volume => {
                self.set_volume(value.clamp(0, 200) as u32);
                self.settings.save();
            }
            _ => {}
        }
        None
    }

    /// The item that the keys have reached, and the open type.
    #[cfg(test)]
    pub fn menu_state(&self) -> (Option<Id>, Option<usize>) {
        self.menu.as_ref().map(|menu| (menu.hot, menu.kind)).unwrap()
    }

    /// The middle of an item on the screen.
    #[cfg(test)]
    pub fn menu_place(&self, id: Id) -> POINT {
        let menu = self.menu.as_ref().unwrap();
        let place = &menu.places[pane_of(id)];
        let items = self.menu_items(menu.kind).0.into_iter().chain(self.panel_items(menu));
        let area = items.into_iter().find(|item| item.id == id).unwrap().area;
        let pixel = |value: f32| (value * menu.scale) as i32;
        POINT { x: place.left + pixel(area.x + area.w / 2.0), y: place.top + pixel(area.y + area.h / 2.0) }
    }

    fn paint_menu(&mut self, window: HWND) {
        self.lend(|app, menu| {
            let pane = (window == menu.windows[1]) as usize;
            let mut paint = PAINTSTRUCT::default();
            unsafe { BeginPaint(window, &mut paint) };
            let surface = menu.surfaces[pane].take().or_else(|| {
                let tools = Tools::new().ok()?;
                let canvas = Canvas::new(&tools, window, menu.scale * 96.0).ok()?;
                Some((tools, canvas))
            });
            if let Some((tools, canvas)) = surface {
                let whole = rect(0.0, 0.0, 4000.0, 4000.0);
                let kept = canvas.paint(&tools, whole, 0.0, menu.glass, |pen| {
                    let place = &menu.places[pane];
                    let size = |length: i32| length as f32 / menu.scale;
                    let area = rect(0.0, 0.0, size(place.right - place.left), size(place.bottom - place.top));
                    let theme = app.theme;
                    pen.fill(area, 0.0, Fill::Color(theme.panel & 0xffffff00 | if menu.glass { GLASS } else { 0xff }));
                    // The window itself moves, in `slide`.
                    menu.glide(pane, Part::Page, pane as u64, 1.0, if pane == 0 { 210 } else { 190 });
                    if pane == 0 {
                        app.draw_menu(pen, theme, menu);
                    } else {
                        app.draw_panel(pen, theme, menu, area);
                    }
                    pen.outline(area, 8.0, theme.line, 1.0);
                });
                menu.surfaces[pane] = kept.then_some((tools, canvas));
                if !kept {
                    menu.redraw(pane);
                }
            }
            let _ = unsafe { EndPaint(window, &paint) };
        });
    }

    /// One light for a column of items, which glides from item to item. `scrolled` is how far the column has moved up.
    fn light(&self, pen: &Pen, theme: &Theme, menu: &Menu, column: (usize, u64), items: &[Item], scrolled: (f32, f32)) {
        let (pane, id) = column;
        let on = |item: &&Item| match menu.hot {
            Some(Id::Listen(voice)) => item.id == Id::Row(voice),
            hot => Some(item.id) == hot && item.id != Id::Volume,
        };
        let target = items.iter().find(on).map(|item| item.area.inset(0.0, scrolled.0 + 1.0, 0.0, 1.0 - scrolled.0));
        let lit = menu.glide(pane, Part::Hover, LIGHT + id, target.is_some() as u32 as f32, 150);
        let Some(shape) = target.or(items.last().map(|item| item.area)) else { return };
        if target.is_some() && lit < 0.02 {
            // It appears in place, and moves only from there.
            let mut motion = menu.motion.borrow_mut();
            motion.reset(Part::Slide, LIGHT + id, shape.y);
            motion.reset(Part::Slide, HEIGHT + id, shape.h);
        }
        let (y, h) = if target.is_some() {
            (menu.glide(pane, Part::Slide, LIGHT + id, shape.y, 190), menu.glide(pane, Part::Slide, HEIGHT + id, shape.h, 190))
        } else {
            let motion = menu.motion.borrow();
            (motion.value(Part::Slide, LIGHT + id), motion.value(Part::Slide, HEIGHT + id))
        };
        let held = menu.held.is_some() && menu.held == menu.hot;
        let press = menu.glide(pane, Part::Travel, LIGHT + id, held as u32 as f32, 90);
        let area = rect(shape.x, y - scrolled.1, shape.w, h).inset(press * 2.0, press, press * 2.0, press);
        pen.fill(area, 7.0, Fill::Color(strength(theme.line, lit * 0.8)));
        pen.outline(area, 7.0, strength(theme.hover_edge, lit * 0.28), 1.0);
    }

    /// How much an item is lit, for the words and icons in it.
    fn warmth(&self, menu: &Menu, item: &Item, open: bool) -> f32 {
        menu.glide(pane_of(item.id), Part::Hover, item.id.code(), (menu.hot == Some(item.id) || open) as u32 as f32, 150)
    }

    fn draw_menu(&self, pen: &Pen, theme: &Theme, menu: &Menu) {
        let (items, lines, _) = self.menu_items(menu.kind);
        for y in lines {
            pen.fill(rect(16.0, y, WIDTH - 32.0, 1.0), 0.0, Fill::Color(theme.line));
        }
        for item in items.iter().filter(|item| matches!(item.kind, Kind::Tab(_))) {
            // The item whose panel is open stays lit.
            let open = menu.glide(0, Part::Lamp, item.id.code(), (item.kind == Kind::Tab(true)) as u32 as f32, 160);
            pen.fill(item.area.inset(0.0, 1.0, 0.0, 1.0), 7.0, Fill::Color(strength(theme.line, open * 0.55)));
        }
        self.light(pen, theme, menu, (0, 0), &items, (0.0, 0.0));
        for item in &items {
            let area = item.area;
            match (item.id, item.kind) {
                (Id::Power, Kind::Switch(on)) => {
                    let voice = &self.voices[self.voice];
                    let state = match on {
                        false => "Off",
                        true if self.silent() => "Quiet for now",
                        true => KINDS[voice.kind],
                    };
                    let words = rect(area.x + 54.0, area.y, area.w - 116.0, 18.0);
                    draw_logo(pen, (area.x + 9.0, area.y + 10.0), 34.0);
                    pen.text(&voice.name, words.inset(0.0, 9.0, 0.0, -9.0), 13.5, 600, Align::Left, theme.ink);
                    pen.text(state, words.inset(0.0, 27.0, 0.0, -27.0), 12.0, 400, Align::Left, theme.secondary);
                    let travel = menu.glide(0, Part::Travel, item.id.code(), on as u32 as f32, 200);
                    draw_switch(pen, theme, rect(area.x + area.w - 54.0, area.y + 15.0, 44.0, 24.0), travel, false);
                }
                (Id::Volume, _) => {
                    let held = menu.held == Some(item.id);
                    let hover = self.warmth(menu, item, held);
                    let ink = mix(theme.secondary, theme.ink, (hover * 256.0) as u32);
                    pen.line(TABS[0].1, (area.x + 11.0, area.y + 11.0), 0.9, ink, 1.4);
                    pen.text(&format!("{}%", self.settings.volume), area.inset(0.0, 0.0, 12.0, 0.0), 12.0, 400, Align::Right, ink);
                    draw_slider(pen, theme, SLIDER, self.settings.volume as f32 / 200.0, hover);
                }
                (id, kind) => {
                    let lit = self.warmth(menu, item, kind == Kind::Tab(true));
                    let ink = mix(theme.secondary, theme.ink, (lit * 256.0) as u32);
                    let icon = match id {
                        Id::Kind(_) => STAR,
                        Id::Voice => WAVES,
                        Id::Turn(_) => TABS[STROKES].1,
                        Id::Open => TABS[4].1,
                        Id::Page => "M2,6H9M15,6H18M12,3V9M2,14H5M11,14H18M8,11V17",
                        _ => LEAVE,
                    };
                    // The star is on a grid of 16, and the others of 20.
                    let (nudge, scale) = if id == Id::Kind(FAVORITES) { (12.0, 1.0) } else { (11.0, 0.9) };
                    pen.line(icon, (area.x + nudge, area.y + nudge - 3.5), scale, ink, 1.4);
                    pen.text(&item.label, area.inset(42.0, 0.0, 30.0, 1.0), 13.5, 400, Align::Left, theme.ink);
                    if let Kind::Switch(on) = kind {
                        let travel = menu.glide(0, Part::Travel, id.code(), on as u32 as f32, 200);
                        draw_switch(pen, theme, rect(area.x + area.w - 48.0, area.y + 5.5, 38.0, 22.0), travel, false);
                    } else if matches!(kind, Kind::Tab(_)) {
                        pen.line("M0,0 L4,4 0,8", (area.x + area.w - 19.0 + lit * 3.0, area.y + 12.5), 1.0, ink, 1.5);
                    } else if id == Id::Quit {
                        let version = concat!("Version ", env!("CARGO_PKG_VERSION"));
                        pen.text(version, area.inset(80.0, 0.0, 12.0, 1.0), 12.0, 400, Align::Right, theme.secondary);
                    }
                }
            }
        }
    }

    fn draw_panel(&self, pen: &Pen, theme: &Theme, menu: &Menu, area: Rect) {
        let used = self.voices[self.voice].kind;
        let types = self.type_items(menu);
        if !types.is_empty() {
            pen.fill(rect(0.0, 0.0, TYPES, area.h), 0.0, Fill::Color(strength(theme.paper, 0.75)));
            pen.fill(rect(TYPES, 0.0, 1.0, area.h), 0.0, Fill::Color(strength(theme.line, 0.8)));
        }
        for item in &types {
            let open = menu.glide(1, Part::Lamp, item.id.code(), (item.kind == Kind::Tab(true)) as u32 as f32, 160);
            pen.fill(item.area.inset(0.0, 1.0, 0.0, 1.0), 7.0, Fill::Color(strength(theme.line, open * 0.75)));
        }
        self.light(pen, theme, menu, (1, 1), &types, (0.0, 0.0));
        for item in &types {
            let (Id::Kind(kind), chosen) = (item.id, item.kind == Kind::Tab(true)) else { continue };
            let lit = self.warmth(menu, item, chosen);
            let ink = mix(theme.secondary, theme.ink, (lit * 256.0) as u32);
            mark(pen, item.area, menu.glide(1, Part::Travel, item.id.code(), (kind == used) as u32 as f32, 220));
            let count = self.voices.iter().filter(|voice| voice.kind == kind).count().to_string();
            pen.text(&item.label, item.area.inset(13.0, 0.0, 34.0, 1.0), 13.0, if chosen { 600 } else { 400 }, Align::Left, ink);
            pen.text(&count, item.area.inset(60.0, 0.0, 11.0, 1.0), 11.5, 400, Align::Right, theme.secondary);
        }

        let current = menu.glide(1, Part::Scroll, 0, menu.offset, 200);
        let late = menu.offset - current;
        let view = area.inset(menu.types(), PAD, 0.0, PAD);
        let shown = menu.glide(1, Part::Fresh, 0, 1.0, 320);
        let items = self.list_items(menu);
        pen.clip(view, || {
            self.light(pen, theme, menu, (1, 2), &items, (menu.offset, current));
            let first = (menu.offset / ROW).floor();
            for (n, item) in items.iter().enumerate() {
                let Id::Row(voice) = item.id else { continue };
                // Each sound arrives a little after the one before it.
                let turn = (n as f32 - first).clamp(0.0, LONGEST as f32) / LONGEST as f32;
                let turn = if menu.turn < 0.0 { 1.0 - turn } else { turn };
                let here = (shown * 1.5 - turn * 0.5).clamp(0.0, 1.0);
                let place = rect(item.area.x, item.area.y + late + 18.0 * menu.turn * (1.0 - here), item.area.w, ROW);
                if !place.touches(&view) {
                    continue;
                }
                let chosen = item.kind == Kind::Row(true);
                let hot = matches!(menu.hot, Some(Id::Row(i) | Id::Listen(i)) if i == voice);
                let lit = menu.glide(1, Part::Hover, item.id.code(), hot as u32 as f32, 150);
                let heard = self.is_heard(voice);
                mark(pen, place, here * menu.glide(1, Part::Travel, item.id.code(), chosen as u32 as f32, 220));
                let words = place.inset(13.0 + lit * 2.0, 0.0, ROW + 2.0, 1.0);
                pen.text(&item.label, words, 13.0, if chosen { 600 } else { 400 }, Align::Left, strength(theme.ink, here));
                let button = (place.x + place.w - ROW / 2.0, place.y + ROW / 2.0);
                if heard {
                    self.draw_bars(pen, menu, button, here);
                } else if lit > 0.0 {
                    let near = menu.glide(1, Part::Hover, Id::Listen(voice).code(), (menu.hot == Some(Id::Listen(voice))) as u32 as f32, 130);
                    pen.dot(button, 9.0 + near * 2.0, strength(mix(theme.hover_edge, BRIGHT, (near * 256.0) as u32), lit * (0.35 + near * 0.65)));
                    let ink = strength(mix(theme.ink, ON_ORANGE, (near * 256.0) as u32), lit);
                    pen.path("M0,0 L7,4 0,8 Z", (button.0 - 2.3, button.1 - 4.0), (7.0, 8.0), Fill::Color(ink));
                }
            }
        });
        let share = view.h / (items.len() as f32 * ROW);
        if share < 0.999 {
            let over = menu.hot.is_some_and(|hot| matches!(hot, Id::Row(_) | Id::Listen(_))) as u32 as f32;
            let lit = menu.glide(1, Part::Hover, HEIGHT, over, 200);
            let thumb = rect(area.w - 4.5, view.y + current * share, 2.5, view.h * share);
            pen.fill(thumb, 1.2, Fill::Color(strength(theme.hover_edge, 0.45 + lit * 0.55)));
        }
    }

    /// Bars that dance while a sound plays.
    fn draw_bars(&self, pen: &Pen, menu: &Menu, (x, y): (f32, f32), here: f32) {
        let still = menu.motion.borrow().off;
        let time = if still { 0.4 } else { menu.born.elapsed().as_secs_f32() };
        for (n, speed) in [(0, 9.0), (1, 12.5), (2, 7.5)] {
            let height = 5.0 + 6.0 * (time * speed + n as f32 * 1.7).sin().abs();
            pen.fill(rect(x - 6.0 + n as f32 * 4.5, y - height / 2.0, 3.0, height), 1.5, Fill::Color(strength(BRIGHT, here)));
        }
        if !still {
            let _ = menu.frames.send(());
        }
    }
}

/// The numbers of the lights, away from those of items.
const LIGHT: u64 = u64::MAX - 16;
const HEIGHT: u64 = u64::MAX - 32;

/// A color at a share of its own strength.
fn strength(color: u32, share: f32) -> u32 {
    color & 0xffffff00 | ((color & 0xff) as f32 * share.clamp(0.0, 1.0)) as u32
}

/// How much of the theme's color covers the acrylic.
const GLASS: u32 = 0xd8;

/// The orange mark of what is in use, as in the app's own lists.
fn mark(pen: &Pen, area: Rect, lit: f32) {
    pen.fill(rect(area.x, area.y + area.h / 2.0 - 8.0 * lit, 3.0, 16.0 * lit), 1.5, Fill::Color(BRIGHT));
}

/// Opens the menu at the mouse.
pub fn show() {
    close();
    let mut at = POINT::default();
    let _ = unsafe { GetCursorPos(&mut at) };
    if let Some(Some(window)) = with(|app| app.open_menu(at)) {
        unsafe {
            let _ = ShowWindow(window, SW_SHOWNORMAL);
            // It closes when it stops being in front.
            let _ = SetForegroundWindow(window);
        }
    }
}

fn close() {
    // Its windows send messages while they go, so the app must not be in use then.
    drop(with(|app| app.menu.take()));
}

/// The app's window comes first, because only the program in front may bring a window forward.
fn finish(choice: Id) {
    let Some(window) = with(|app| app.window) else { return };
    match choice {
        Id::Quit => {
            close();
            let _ = unsafe { DestroyWindow(window) };
            return;
        }
        Id::Page => {
            with(|app| app.go(View::Settings));
            open(window);
            with(App::refresh);
        }
        _ => open(window),
    }
    close();
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let on_screen = POINT { x: lparam.0 as i16 as i32, y: (lparam.0 >> 16) as i16 as i32 };
    let mouse = || {
        let mut at = on_screen;
        let _ = unsafe { ClientToScreen(window, &mut at) };
        at
    };
    unsafe {
        match message {
            WM_PAINT if with(|app| app.is_menu(window)) == Some(true) => {
                with(|app| app.paint_menu(window));
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            FRAME => {
                let windows = with(|app| {
                    let menu = app.menu.as_mut()?;
                    let areas = menu.motion.get_mut().step(Instant::now());
                    areas.iter().for_each(|area| menu.redraw(area.x as usize));
                    [0, 1].into_iter().for_each(|pane| menu.slide(pane));
                    if app.preview.is_some() {
                        // The bars of the sound that plays.
                        menu.redraw(1);
                    }
                    Some(menu.windows)
                });
                // Paint now, because input could otherwise hold the frame back.
                for window in windows.flatten().into_iter().flatten() {
                    let _ = UpdateWindow(window);
                }
                return LRESULT(0);
            }
            WM_TIMER if wparam.0 == LIST_TIMER => {
                let _ = KillTimer(window, LIST_TIMER);
                with(|app| match app.menu.as_mut().map(|menu| (menu.hot, menu)) {
                    Some((Some(Id::Kind(kind)), _)) => app.open_list(kind),
                    Some((Some(Id::Voice), _)) => app.open_sounds(),
                    Some((Some(hot), menu)) if pane_of(hot) == 0 => menu.close_list(),
                    _ => {}
                });
            }
            WM_MOUSEMOVE => {
                let mut track =
                    TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut track);
                with(|app| app.menu_mouse(mouse()));
            }
            WM_MOUSELEAVE => {
                with(|app| {
                    let left = app.menu.as_ref().is_some_and(|menu| {
                        // The mouse may already be in the other window.
                        menu.held.is_none() && menu.hot.is_some_and(|hot| pane_of(hot) == (window == menu.windows[1]) as usize)
                    });
                    if left {
                        app.point_at(None, true);
                    }
                });
            }
            // Menus answer to both buttons.
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(window);
                with(|app| app.menu_press(mouse()));
                return LRESULT(0);
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let choice = with(|app| app.menu_release(mouse())).flatten();
                let _ = ReleaseCapture();
                choice.into_iter().for_each(finish);
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => {
                with(|app| {
                    if app.menu.as_mut().is_some_and(|menu| menu.held.take().is_some()) {
                        app.settings.save();
                        app.refresh_menu();
                    }
                });
            }
            WM_MOUSEWHEEL => {
                with(|app| app.menu_wheel(on_screen, (wparam.0 >> 16) as i16 as i32));
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                with(|app| app.menu_key(VIRTUAL_KEY(wparam.0 as u16), shift)).flatten().into_iter().for_each(finish);
                return LRESULT(0);
            }
            // Windows dings at letters that a window leaves unused.
            WM_CHAR => return LRESULT(0),
            WM_MOUSEACTIVATE if with(|app| app.menu.as_ref().is_some_and(|menu| menu.windows[1] == window)) == Some(true) => {
                return LRESULT(MA_NOACTIVATE as isize);
            }
            // The list is never active, but its acrylic should look the same as the menu's.
            WM_NCACTIVATE => return DefWindowProcW(window, message, WPARAM(1), LPARAM(-1)),
            WM_ACTIVATE => {
                let active = wparam.0 & 0xffff != 0;
                with(|app| {
                    let events = app.menu.as_mut().and_then(|menu| menu.adapter.update_window_focus_state(active));
                    app.events.extend(events);
                });
                if !active {
                    let _ = PostMessageW(window, HIDE_MENU, WPARAM(0), LPARAM(0));
                }
            }
            HIDE_MENU | WM_CLOSE => {
                close();
                return LRESULT(0);
            }
            WM_GETOBJECT => {
                let answer = with(|app| {
                    app.lend(|app, menu| {
                        let mut tree = Ready(Some(app.menu_tree(menu)));
                        menu.adapter.handle_wm_getobject(wparam, lparam, &mut tree)
                    })
                });
                if let Some(Some(Some(answer))) = answer.filter(|_| with(|app| app.menu.as_ref().is_some_and(|menu| menu.windows[0] == window)) == Some(true)) {
                    return answer.into();
                }
            }
            access::ACTION => {
                with(|app| app.menu_assist(wparam.0 as u64, lparam.0)).flatten().into_iter().for_each(finish);
            }
            // The menu has its size from the screen it opened on.
            WM_DPICHANGED => return LRESULT(0),
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_follows_the_mouse() {
        assert_eq!([0.0, SLIDER.x + SLIDER.w / 2.0, WIDTH].map(|x| value_at(SLIDER, 0.0, 200.0, x)), [0, 100, 200]);
    }
}
