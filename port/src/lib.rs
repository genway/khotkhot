//! The part of the Windows window interface that KhotKhot uses, for Linux and the Mac. The app's own window code stays
//! the same everywhere this way: it answers the same messages. Names and numbers are those of Windows.
//!
//! Windows belong to the thread that runs `GetMessageW`. `PostMessageW` works from every thread.

#![cfg(unix)]
#![allow(non_snake_case, non_camel_case_types, clippy::missing_safety_doc, clippy::upper_case_acronyms)]

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
pub mod os;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
pub mod os;

pub mod core {
    pub use crate::w;
    pub type Result<T> = std::result::Result<T, Error>;

    #[derive(Debug, Clone)]
    pub struct Error(pub String);

    impl std::fmt::Display for Error {
        fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
            to.write_str(&self.0)
        }
    }

    impl std::error::Error for Error {}

    impl From<std::io::Error> for Error {
        fn from(error: std::io::Error) -> Error {
            Error(error.to_string())
        }
    }

    /// Text that is known when the app is built.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct PCWSTR(pub &'static str);
}

#[macro_export]
macro_rules! w {
    ($text:expr) => {
        $crate::core::PCWSTR($text)
    };
}

pub mod Win32 {
    pub mod Foundation {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(transparent)]
        pub struct HWND(pub *mut ::core::ffi::c_void);
        impl Default for HWND {
            fn default() -> HWND {
                HWND(std::ptr::null_mut())
            }
        }
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(transparent)]
        pub struct WPARAM(pub usize);
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(transparent)]
        pub struct LPARAM(pub isize);
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(transparent)]
        pub struct LRESULT(pub isize);
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct COLORREF(pub u32);
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct POINT {
            pub x: i32,
            pub y: i32,
        }
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct RECT {
            pub left: i32,
            pub top: i32,
            pub right: i32,
            pub bottom: i32,
        }
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct BOOL(pub i32);
        impl BOOL {
            pub fn as_bool(self) -> bool {
                self.0 != 0
            }
        }
        impl From<bool> for BOOL {
            fn from(on: bool) -> BOOL {
                BOOL(on as i32)
            }
        }
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct HMODULE(pub usize);
    }

    pub mod System {
        pub mod LibraryLoader {
            use crate::Win32::Foundation::HMODULE;
            use crate::core::{PCWSTR, Result};
            pub unsafe fn GetModuleHandleW(_: Option<PCWSTR>) -> Result<HMODULE> {
                Ok(HMODULE(0))
            }
        }
    }

    pub mod Graphics {
        pub mod Dwm {
            /// Waits for about as long as a screen shows one picture.
            pub unsafe fn DwmFlush() -> crate::core::Result<()> {
                std::thread::sleep(std::time::Duration::from_millis(16));
                Ok(())
            }
        }

        pub mod Gdi {
            use crate::Win32::Foundation::*;
            use crate::os;

            #[derive(Clone, Copy, Debug, Default)]
            pub struct PAINTSTRUCT;
            /// A screen, counted from 0.
            #[derive(Clone, Copy, Debug, Default)]
            pub struct HMONITOR(pub usize);
            #[derive(Clone, Copy, Debug, Default)]
            pub struct MONITORINFO {
                pub cbSize: u32,
                pub rcMonitor: RECT,
                pub rcWork: RECT,
                pub dwFlags: u32,
            }
            pub const MONITOR_DEFAULTTONEAREST: u32 = 2;

            pub unsafe fn BeginPaint(window: HWND, _: *mut PAINTSTRUCT) {
                crate::change(window, |window| window.dirty.clear());
            }
            pub unsafe fn EndPaint(_: HWND, _: *const PAINTSTRUCT) -> BOOL {
                true.into()
            }
            pub unsafe fn InvalidateRect(window: HWND, area: Option<*const RECT>, _: bool) -> BOOL {
                let area = area.map(|area| unsafe { *area });
                crate::change(window, |window| match area {
                    Some(area) if window.dirty.len() < 40 => {
                        let last = window.dirty.last_mut().filter(|last| crate::meet(last, &area));
                        match last {
                            Some(last) => *last = crate::join(last, &area),
                            None => window.dirty.push(area),
                        }
                    }
                    _ => window.dirty = vec![window.whole()],
                });
                true.into()
            }
            pub unsafe fn UpdateWindow(window: HWND) -> BOOL {
                if crate::change(window, |window| window.shown && !window.dirty.is_empty()) == Some(true) {
                    crate::send(window, super::super::UI::WindowsAndMessaging::WM_PAINT, WPARAM(0), LPARAM(0));
                }
                true.into()
            }
            pub unsafe fn ScreenToClient(window: HWND, at: *mut POINT) -> BOOL {
                crate::change(window, |window| unsafe {
                    (*at).x -= window.area.left;
                    (*at).y -= window.area.top;
                });
                true.into()
            }
            pub unsafe fn ClientToScreen(window: HWND, at: *mut POINT) -> BOOL {
                crate::change(window, |window| unsafe {
                    (*at).x += window.area.left;
                    (*at).y += window.area.top;
                });
                true.into()
            }
            pub unsafe fn PtInRect(area: *const RECT, at: POINT) -> BOOL {
                crate::holds(unsafe { &*area }, at).into()
            }
            pub unsafe fn MonitorFromPoint(at: POINT, _: u32) -> HMONITOR {
                // How far the point is outside of each screen.
                let away = |area: &RECT| {
                    let gap = |at: i32, least: i32, most: i32| (least - at).max(at - most + 1).max(0) as i64;
                    gap(at.x, area.left, area.right).pow(2) + gap(at.y, area.top, area.bottom).pow(2)
                };
                let near = os::screens().iter().enumerate().min_by_key(|(_, screen)| away(&screen.area)).map(|(i, _)| i);
                HMONITOR(near.unwrap_or(0))
            }
            pub unsafe fn MonitorFromWindow(window: HWND, how: u32) -> HMONITOR {
                let area = crate::change(window, |window| window.area).unwrap_or_default();
                unsafe { MonitorFromPoint(POINT { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 }, how) }
            }
            pub unsafe fn GetMonitorInfoW(monitor: HMONITOR, info: *mut MONITORINFO) -> BOOL {
                let screens = os::screens();
                if let Some(screen) = screens.get(monitor.0) {
                    unsafe { ((*info).rcMonitor, (*info).rcWork) = (screen.area, screen.work) };
                }
                (monitor.0 < screens.len()).into()
            }
        }
    }

    pub mod UI {
        pub mod Controls {
            pub const WM_MOUSELEAVE: u32 = 0x2A3;
        }

        pub mod HiDpi {
            use crate::Win32::Foundation::HWND;
            use crate::Win32::Graphics::Gdi::*;
            #[derive(Clone, Copy)]
            pub struct MONITOR_DPI_TYPE;
            pub const MDT_EFFECTIVE_DPI: MONITOR_DPI_TYPE = MONITOR_DPI_TYPE;
            pub unsafe fn GetDpiForMonitor(monitor: HMONITOR, _: MONITOR_DPI_TYPE, x: *mut u32, y: *mut u32) -> crate::core::Result<()> {
                let dpi = crate::os::screens().get(monitor.0).map_or(96, |screen| (screen.scale * 96.0).round() as u32);
                unsafe { (*x, *y) = (dpi, dpi) };
                Ok(())
            }
            pub unsafe fn GetDpiForWindow(window: HWND) -> u32 {
                let (mut dpi, mut same) = (96, 96);
                let _ = unsafe { GetDpiForMonitor(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut dpi, &mut same) };
                dpi
            }
        }

        pub mod Input {
            pub mod KeyboardAndMouse {
                use crate::Win32::Foundation::HWND;
                use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

                #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
                pub struct VIRTUAL_KEY(pub u16);
                pub const VK_TAB: VIRTUAL_KEY = VIRTUAL_KEY(0x09);
                pub const VK_RETURN: VIRTUAL_KEY = VIRTUAL_KEY(0x0D);
                pub const VK_SHIFT: VIRTUAL_KEY = VIRTUAL_KEY(0x10);
                pub const VK_CAPITAL: VIRTUAL_KEY = VIRTUAL_KEY(0x14);
                pub const VK_ESCAPE: VIRTUAL_KEY = VIRTUAL_KEY(0x1B);
                pub const VK_SPACE: VIRTUAL_KEY = VIRTUAL_KEY(0x20);
                pub const VK_PRIOR: VIRTUAL_KEY = VIRTUAL_KEY(0x21);
                pub const VK_NEXT: VIRTUAL_KEY = VIRTUAL_KEY(0x22);
                pub const VK_END: VIRTUAL_KEY = VIRTUAL_KEY(0x23);
                pub const VK_HOME: VIRTUAL_KEY = VIRTUAL_KEY(0x24);
                pub const VK_LEFT: VIRTUAL_KEY = VIRTUAL_KEY(0x25);
                pub const VK_UP: VIRTUAL_KEY = VIRTUAL_KEY(0x26);
                pub const VK_RIGHT: VIRTUAL_KEY = VIRTUAL_KEY(0x27);
                pub const VK_DOWN: VIRTUAL_KEY = VIRTUAL_KEY(0x28);

                pub(crate) static SHIFT: AtomicBool = AtomicBool::new(false);

                /// Knows only about Shift.
                pub unsafe fn GetKeyState(key: i32) -> i16 {
                    if key == VK_SHIFT.0 as i32 && SHIFT.load(Relaxed) { i16::MIN } else { 0 }
                }

                #[derive(Clone, Copy, Debug, Default)]
                pub struct TRACKMOUSEEVENT {
                    pub cbSize: u32,
                    pub dwFlags: u32,
                    pub hwndTrack: HWND,
                    pub dwHoverTime: u32,
                }
                pub const TME_LEAVE: u32 = 2;
                /// Every window is told when the mouse leaves it.
                pub unsafe fn TrackMouseEvent(_: *mut TRACKMOUSEEVENT) -> crate::core::Result<()> {
                    Ok(())
                }
                /// The systems keep sending the mouse to the window where a button went down.
                pub unsafe fn SetCapture(window: HWND) -> HWND {
                    crate::CAPTURE.set(Some(window));
                    window
                }
                pub unsafe fn ReleaseCapture() -> crate::core::Result<()> {
                    crate::CAPTURE.set(None);
                    Ok(())
                }
            }
        }

        pub mod WindowsAndMessaging {
            use super::Input::KeyboardAndMouse::VIRTUAL_KEY;
            use crate::Win32::Foundation::*;
            use crate::core::{PCWSTR, Result};
            use crate::{CLASSES, Timer, Window, change, os, send};
            use std::time::{Duration, Instant};

            macro_rules! numbers {
                ($kind:ident: $($name:ident = $value:expr),* $(,)?) => { $(pub const $name: $kind = $value;)* };
            }
            macro_rules! flags {
                ($kind:ident: $($name:ident = $value:expr),* $(,)?) => {
                    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
                    pub struct $kind(pub u32);
                    impl std::ops::BitOr for $kind {
                        type Output = $kind;
                        fn bitor(self, other: $kind) -> $kind {
                            $kind(self.0 | other.0)
                        }
                    }
                    impl $kind {
                        pub fn contains(self, other: $kind) -> bool {
                            self.0 & other.0 == other.0
                        }
                    }
                    $(pub const $name: $kind = $kind($value);)*
                };
            }

            numbers!(u32: WM_DESTROY = 0x02, WM_SIZE = 0x05, WM_ACTIVATE = 0x06, WM_PAINT = 0x0F, WM_CLOSE = 0x10, WM_QUIT = 0x12,
                WM_ERASEBKGND = 0x14, WM_SETTINGCHANGE = 0x1A, WM_SETCURSOR = 0x20, WM_MOUSEACTIVATE = 0x21, WM_GETOBJECT = 0x3D,
                WM_DISPLAYCHANGE = 0x7E, WM_NCCALCSIZE = 0x83, WM_NCHITTEST = 0x84, WM_NCACTIVATE = 0x86, WM_KEYDOWN = 0x100,
                WM_CHAR = 0x102, WM_SYSKEYDOWN = 0x104, WM_SYSCHAR = 0x106, WM_SYSCOMMAND = 0x112, WM_TIMER = 0x113, WM_MENUCHAR = 0x120,
                WM_MOUSEMOVE = 0x200, WM_LBUTTONDOWN = 0x201, WM_LBUTTONUP = 0x202, WM_LBUTTONDBLCLK = 0x203, WM_RBUTTONDOWN = 0x204,
                WM_RBUTTONUP = 0x205, WM_MOUSEWHEEL = 0x20A, WM_CAPTURECHANGED = 0x215, WM_DPICHANGED = 0x2E0, WM_HOTKEY = 0x312,
                WM_APP = 0x8000,
                HTCLIENT = 1, HTCAPTION = 2, SC_MINIMIZE = 0xF020, SIZE_MINIMIZED = 1, MNC_CLOSE = 1, MA_NOACTIVATE = 3);
            flags!(WINDOW_EX_STYLE: WS_EX_TOPMOST = 0x8, WS_EX_TRANSPARENT = 0x20, WS_EX_TOOLWINDOW = 0x80, WS_EX_LAYERED = 0x8_0000,
                WS_EX_NOACTIVATE = 0x800_0000);
            flags!(WINDOW_STYLE: WS_POPUP = 0x8000_0000, WS_VISIBLE = 0x1000_0000, WS_CAPTION = 0xC0_0000, WS_SYSMENU = 0x8_0000,
                WS_MINIMIZEBOX = 0x2_0000);
            flags!(SET_WINDOW_POS_FLAGS: SWP_NOSIZE = 1, SWP_NOMOVE = 2, SWP_NOZORDER = 4, SWP_NOACTIVATE = 0x10, SWP_SHOWWINDOW = 0x40);
            flags!(LAYERED_WINDOW_ATTRIBUTES_FLAGS: LWA_ALPHA = 2);

            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub struct SHOW_WINDOW_CMD(pub i32);
            pub const SW_HIDE: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(0);
            pub const SW_SHOWNORMAL: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(1);
            pub const SW_SHOWNOACTIVATE: SHOW_WINDOW_CMD = SHOW_WINDOW_CMD(4);
            pub const HWND_TOPMOST: HWND = HWND(-1isize as _);

            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
            pub struct HCURSOR(pub usize);
            /// 0 is the arrow, 1 the hand and 2 left and right.
            pub const IDC_ARROW: HCURSOR = HCURSOR(0);
            pub const IDC_HAND: HCURSOR = HCURSOR(1);
            pub const IDC_SIZEWE: HCURSOR = HCURSOR(2);
            pub unsafe fn LoadCursorW(_: Option<HMODULE>, cursor: HCURSOR) -> Result<HCURSOR> {
                Ok(cursor)
            }
            pub unsafe fn SetCursor(cursor: HCURSOR) {
                os::cursor(cursor.0);
            }

            pub type WNDPROC = Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>;
            #[derive(Clone, Copy, Default)]
            pub struct WNDCLASSEXW {
                pub cbSize: u32,
                pub lpfnWndProc: WNDPROC,
                pub hInstance: HMODULE,
                pub hCursor: HCURSOR,
                pub lpszClassName: PCWSTR,
            }
            pub unsafe fn RegisterClassExW(class: *const WNDCLASSEXW) -> u16 {
                let class = unsafe { *class };
                CLASSES.with_borrow_mut(|classes| {
                    classes.retain(|(name, _)| *name != class.lpszClassName.0);
                    classes.push((class.lpszClassName.0, class.lpfnWndProc));
                });
                1
            }
            #[allow(clippy::too_many_arguments)]
            pub unsafe fn CreateWindowExW(
                more: WINDOW_EX_STYLE, class: PCWSTR, title: PCWSTR, style: WINDOW_STYLE, x: i32, y: i32, width: i32, height: i32,
                _: impl Into<Option<HWND>>, _: Option<()>, _: HMODULE, _: Option<()>,
            ) -> Result<HWND> {
                let answer = CLASSES.with_borrow(|classes| classes.iter().find(|(name, _)| *name == class.0).and_then(|(_, answer)| *answer));
                let area = RECT { left: x, top: y, right: x + width, bottom: y + height };
                let window = os::create(more, title.0, &area)?;
                let shown = style.contains(WS_VISIBLE);
                if crate::MAIN.get() == HWND::default() {
                    crate::MAIN.set(window);
                }
                crate::WINDOWS.with_borrow_mut(|windows| windows.insert(window.0 as usize, Window { answer, area, shown, dirty: vec![area] }));
                if shown {
                    os::show(window, false);
                }
                Ok(window)
            }
            pub unsafe fn DestroyWindow(window: HWND) -> Result<()> {
                send(window, WM_DESTROY, WPARAM(0), LPARAM(0));
                os::destroy(window);
                crate::WINDOWS.with_borrow_mut(|windows| windows.remove(&(window.0 as usize)));
                crate::TIMERS.with_borrow_mut(|timers| timers.retain(|timer| timer.window != window));
                crate::queue().retain(|message| message.hwnd != window);
                Ok(())
            }
            pub unsafe fn IsWindow(window: HWND) -> BOOL {
                change(window, |_| ()).is_some().into()
            }
            pub unsafe fn IsWindowVisible(window: HWND) -> BOOL {
                change(window, |window| window.shown).unwrap_or(false).into()
            }
            pub unsafe fn GetWindowRect(window: HWND, area: *mut RECT) -> Result<()> {
                unsafe { *area = change(window, |window| window.area).unwrap_or_default() };
                Ok(())
            }
            pub unsafe fn GetClientRect(window: HWND, area: *mut RECT) -> Result<()> {
                unsafe { *area = change(window, |window| window.whole()).unwrap_or_default() };
                Ok(())
            }
            pub unsafe fn SetWindowPos(
                window: HWND, order: impl Into<Option<HWND>>, x: i32, y: i32, width: i32, height: i32, flags: SET_WINDOW_POS_FLAGS,
            ) -> Result<()> {
                let before = change(window, |window| window.area).unwrap_or_default();
                let mut area = before;
                if !flags.contains(SWP_NOMOVE) {
                    area = RECT { left: x, top: y, right: x + area.right - area.left, bottom: y + area.bottom - area.top };
                }
                if !flags.contains(SWP_NOSIZE) {
                    (area.right, area.bottom) = (area.left + width, area.top + height);
                }
                let shown = change(window, |window| {
                    let resized = window.whole();
                    window.area = area;
                    if window.whole() != resized {
                        window.dirty = vec![window.whole()];
                    }
                    window.shown
                });
                if area != before {
                    os::place(window, &area);
                }
                if flags.contains(SWP_SHOWWINDOW) && shown == Some(false) {
                    unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
                } else if order.into() == Some(HWND_TOPMOST) && shown == Some(true) {
                    os::raise(window);
                }
                Ok(())
            }
            pub unsafe fn ShowWindow(window: HWND, how: SHOW_WINDOW_CMD) -> BOOL {
                let show = how != SW_HIDE;
                let before = change(window, |window| {
                    if show && !window.shown {
                        window.dirty = vec![window.whole()];
                    }
                    std::mem::replace(&mut window.shown, show)
                });
                if show {
                    os::show(window, how == SW_SHOWNORMAL);
                } else if before == Some(true) {
                    os::hide(window);
                }
                before.unwrap_or(false).into()
            }
            pub unsafe fn SetForegroundWindow(window: HWND) -> BOOL {
                os::focus(window);
                true.into()
            }
            pub unsafe fn SetLayeredWindowAttributes(window: HWND, _: COLORREF, strength: u8, _: LAYERED_WINDOW_ATTRIBUTES_FLAGS) -> Result<()> {
                os::strength(window, strength as f32 / 255.0);
                Ok(())
            }
            /// One of the app's own windows, or none for the windows of others.
            pub unsafe fn WindowFromPoint(_: POINT) -> HWND {
                os::under_mouse().unwrap_or_default()
            }
            pub const GA_ROOT: u32 = 2;
            pub unsafe fn GetAncestor(window: HWND, _: u32) -> HWND {
                window
            }
            pub unsafe fn GetCursorPos(at: *mut POINT) -> Result<()> {
                unsafe { *at = os::mouse() };
                Ok(())
            }
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub struct SYSTEM_METRICS_INDEX(pub i32);
            pub const SM_XVIRTUALSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(76);
            pub const SM_CXVIRTUALSCREEN: SYSTEM_METRICS_INDEX = SYSTEM_METRICS_INDEX(78);
            pub unsafe fn GetSystemMetrics(what: SYSTEM_METRICS_INDEX) -> i32 {
                let screens = os::screens();
                let left = screens.iter().map(|screen| screen.area.left).min().unwrap_or(0);
                let right = screens.iter().map(|screen| screen.area.right).max().unwrap_or(0);
                if what == SM_XVIRTUALSCREEN { left } else { right - left }
            }

            pub unsafe fn SetTimer(window: HWND, id: usize, ms: u32, _: Option<()>) -> usize {
                let time = Duration::from_millis(ms.max(10) as u64);
                let timer = Timer { window, id, time, due: Instant::now() + time };
                crate::TIMERS.with_borrow_mut(|timers| {
                    timers.retain(|timer| (timer.window, timer.id) != (window, id));
                    timers.push(timer);
                });
                id
            }
            pub unsafe fn KillTimer(window: HWND, id: usize) -> Result<()> {
                crate::TIMERS.with_borrow_mut(|timers| timers.retain(|timer| (timer.window, timer.id) != (window, id)));
                Ok(())
            }

            #[derive(Clone, Copy, Debug, Default)]
            pub struct MSG {
                pub hwnd: HWND,
                pub message: u32,
                pub wParam: WPARAM,
                pub lParam: LPARAM,
                pub time: u32,
            }
            // Handles are only numbers here.
            unsafe impl Send for MSG {}

            pub unsafe fn PostMessageW(window: impl Into<Option<HWND>>, message: u32, wParam: WPARAM, lParam: LPARAM) -> Result<()> {
                let hwnd = window.into().unwrap_or_default();
                crate::queue().push_back(MSG { hwnd, message, wParam, lParam, time: crate::now() });
                os::wake();
                Ok(())
            }
            pub unsafe fn PostQuitMessage(_: i32) {
                let _ = unsafe { PostMessageW(None, WM_QUIT, WPARAM(0), LPARAM(0)) };
            }
            pub unsafe fn GetMessageTime() -> i32 {
                crate::TIME.get() as i32
            }
            /// Paint comes after everything that was sent, and timers come last, as in Windows.
            pub unsafe fn GetMessageW(to: *mut MSG, _: Option<HWND>, _: u32, _: u32) -> BOOL {
                loop {
                    os::pump(Some(Duration::ZERO));
                    let next = crate::queue().pop_front().or_else(crate::unpainted).or_else(crate::due);
                    if let Some(message) = next {
                        crate::TIME.set(message.time);
                        unsafe { *to = message };
                        return (message.message != WM_QUIT).into();
                    }
                    let wait = crate::TIMERS.with_borrow(|timers| timers.iter().map(|timer| timer.due).min());
                    os::pump(wait.map(|due| due.saturating_duration_since(Instant::now())));
                }
            }
            #[derive(Clone, Copy)]
            pub struct PEEK_MESSAGE_REMOVE_TYPE;
            pub const PM_REMOVE: PEEK_MESSAGE_REMOVE_TYPE = PEEK_MESSAGE_REMOVE_TYPE;
            /// Like `GetMessageW`, but does not wait.
            pub unsafe fn PeekMessageW(to: *mut MSG, _: Option<HWND>, _: u32, _: u32, _: PEEK_MESSAGE_REMOVE_TYPE) -> BOOL {
                os::pump(Some(Duration::ZERO));
                let next = crate::queue().pop_front().or_else(crate::unpainted).or_else(crate::due);
                next.inspect(|message| unsafe { *to = *message }).is_some().into()
            }
            pub unsafe fn TranslateMessage(_: *const MSG) -> BOOL {
                true.into()
            }
            pub unsafe fn DispatchMessageW(message: *const MSG) -> LRESULT {
                let message = unsafe { *message };
                send(message.hwnd, message.message, message.wParam, message.lParam)
            }
            pub unsafe fn DefWindowProcW(window: HWND, message: u32, wparam: WPARAM, _: LPARAM) -> LRESULT {
                match message {
                    WM_CLOSE => _ = unsafe { DestroyWindow(window) },
                    WM_SYSCOMMAND if wparam.0 == SC_MINIMIZE as usize => {
                        os::minimize(window);
                        send(window, WM_SIZE, WPARAM(SIZE_MINIMIZED as usize), LPARAM(0));
                    }
                    WM_PAINT => _ = change(window, |window| window.dirty.clear()),
                    WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
                    _ => {}
                }
                LRESULT(0)
            }
            /// A key for a window that has the keyboard.
            pub(crate) fn key_down(window: HWND, key: VIRTUAL_KEY, alt: bool) {
                let _ = unsafe { PostMessageW(window, if alt { WM_SYSKEYDOWN } else { WM_KEYDOWN }, WPARAM(key.0 as usize), LPARAM(0)) };
            }
        }
    }
}

use Win32::Foundation::*;
use Win32::UI::WindowsAndMessaging::*;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// A screen: its place, the part that panels leave free, and how much larger than usual everything is.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub area: RECT,
    pub work: RECT,
    pub scale: f32,
}

/// What the keyboard and the mouse did, in any program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    /// A scan code, and whether the key went down. Held keys go down again and again.
    Key(u16, bool),
    /// Left, right, middle, back and forward, counted from 0.
    Button(u16, bool),
    /// A step of the wheel, away from the hand or toward it.
    Wheel(bool),
    Moved,
}

/// What was chosen in the menu of the tray's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Power = 1,
    Strokes,
    Next,
    Previous,
    Open,
    Settings,
    Quit,
}

/// The shortcuts that are in use: a number for each, and its key.
static SHORTCUTS: Mutex<Vec<(usize, u16)>> = Mutex::new(Vec::new());

fn shortcut(id: usize, scan: u16, on: bool) {
    let mut list = SHORTCUTS.lock().unwrap_or_else(|broken| broken.into_inner());
    list.retain(|(other, _)| *other != id);
    list.extend(on.then_some((id, scan)));
}

/// The number of the shortcut that a key is a part of.
pub fn shortcut_of(scan: u16) -> Option<usize> {
    let list = SHORTCUTS.lock().unwrap_or_else(|broken| broken.into_inner());
    list.iter().find(|(_, key)| *key == scan).map(|(id, _)| *id)
}

/// Handles messages until an answer from another thread is here. None when that thread has ended without one.
pub fn wait_for<T: Send + 'static>(ask: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(ask());
        os::wake();
    });
    loop {
        match answer.try_recv() {
            Ok(answer) => return Some(answer),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
            Err(_) => {}
        }
        let next = queue().pop_front().or_else(unpainted).or_else(due);
        match next {
            Some(message) if message.message == WM_QUIT => {
                queue().push_back(message);
                return None;
            }
            Some(message) => _ = unsafe { DispatchMessageW(&message) },
            None => os::pump(Some(Duration::from_millis(50))),
        }
    }
}

struct Window {
    answer: WNDPROC,
    area: RECT,
    shown: bool,
    dirty: Vec<RECT>,
}

impl Window {
    fn whole(&self) -> RECT {
        RECT { left: 0, top: 0, right: self.area.right - self.area.left, bottom: self.area.bottom - self.area.top }
    }
}

struct Timer {
    window: HWND,
    id: usize,
    time: Duration,
    due: Instant,
}

thread_local! {
    static CLASSES: RefCell<Vec<(&'static str, WNDPROC)>> = const { RefCell::new(Vec::new()) };
    static WINDOWS: RefCell<HashMap<usize, Window>> = RefCell::default();
    static TIMERS: RefCell<Vec<Timer>> = const { RefCell::new(Vec::new()) };
    static TIME: Cell<u32> = const { Cell::new(0) };
    static CAPTURE: Cell<Option<HWND>> = const { Cell::new(None) };
    /// The window that hears about shortcuts and screens: the first one.
    static MAIN: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

static QUEUE: Mutex<VecDeque<MSG>> = Mutex::new(VecDeque::new());

fn queue() -> MutexGuard<'static, VecDeque<MSG>> {
    QUEUE.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Milliseconds since the app started.
pub fn now() -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

fn change<T>(window: HWND, act: impl FnOnce(&mut Window) -> T) -> Option<T> {
    WINDOWS.with_borrow_mut(|windows| windows.get_mut(&(window.0 as usize)).map(act))
}

/// Calls the window's own code at once.
fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match change(window, |window| window.answer).flatten() {
        Some(answer) => unsafe { answer(window, message, wparam, lparam) },
        // Those that only show a picture. Without this, they would ask for paint forever.
        None => unsafe { Win32::UI::WindowsAndMessaging::DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// The parts of a window that need paint.
pub fn dirty(window: HWND) -> Vec<RECT> {
    change(window, |window| window.dirty.clone()).unwrap_or_default()
}

fn unpainted() -> Option<MSG> {
    let window = WINDOWS.with_borrow(|windows| windows.iter().find(|(_, window)| window.shown && !window.dirty.is_empty()).map(|(id, _)| *id))?;
    Some(MSG { hwnd: HWND(window as _), message: WM_PAINT, time: now(), ..Default::default() })
}

fn due() -> Option<MSG> {
    let now = Instant::now();
    TIMERS.with_borrow_mut(|timers| {
        let timer = timers.iter_mut().filter(|timer| timer.due <= now).min_by_key(|timer| timer.due)?;
        timer.due = now + timer.time;
        Some(MSG { hwnd: timer.window, message: WM_TIMER, wParam: WPARAM(timer.id), time: self::now(), ..Default::default() })
    })
}

fn holds(area: &RECT, at: POINT) -> bool {
    at.x >= area.left && at.x < area.right && at.y >= area.top && at.y < area.bottom
}

fn meet(a: &RECT, b: &RECT) -> bool {
    a.left <= b.right && b.left <= a.right && a.top <= b.bottom && b.top <= a.bottom
}

fn join(a: &RECT, b: &RECT) -> RECT {
    RECT { left: a.left.min(b.left), top: a.top.min(b.top), right: a.right.max(b.right), bottom: a.bottom.max(b.bottom) }
}

fn pack(x: i32, y: i32) -> LPARAM {
    LPARAM((x as i16 as u16 as isize) | (y as i16 as isize) << 16)
}

/// What the mouse does over a window, at a place in it. Both systems report it in the same way.
fn moved(window: HWND, at: POINT) {
    send(window, WM_SETCURSOR, WPARAM(window.0 as usize), LPARAM(HTCLIENT as isize));
    let _ = unsafe { PostMessageW(window, WM_MOUSEMOVE, WPARAM(0), pack(at.x, at.y)) };
}

/// Returns true when the window wants to be moved by this press.
fn pressed(window: HWND, at: POINT, right: bool) -> bool {
    let place = change(window, |window| window.area).unwrap_or_default();
    if !right && send(window, WM_NCHITTEST, WPARAM(0), pack(at.x + place.left, at.y + place.top)).0 == HTCAPTION as isize {
        return true;
    }
    let _ = unsafe { PostMessageW(window, if right { WM_RBUTTONDOWN } else { WM_LBUTTONDOWN }, WPARAM(0), pack(at.x, at.y)) };
    false
}

fn released(window: HWND, at: POINT, right: bool) {
    let _ = unsafe { PostMessageW(window, if right { WM_RBUTTONUP } else { WM_LBUTTONUP }, WPARAM(0), pack(at.x, at.y)) };
}

fn wheeled(window: HWND, at: POINT, delta: i32) {
    let place = change(window, |window| window.area).unwrap_or_default();
    let wparam = WPARAM(((delta as i16 as u16 as u32) << 16) as usize);
    let _ = unsafe { PostMessageW(window, WM_MOUSEWHEEL, wparam, pack(at.x + place.left, at.y + place.top)) };
}

fn activated(window: HWND, active: bool) {
    if !active && CAPTURE.take() == Some(window) {
        let _ = unsafe { PostMessageW(window, WM_CAPTURECHANGED, WPARAM(0), LPARAM(0)) };
    }
    let _ = unsafe { PostMessageW(window, WM_ACTIVATE, WPARAM(active as usize), LPARAM(0)) };
}
