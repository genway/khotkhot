//! What the app asks of Windows itself: its window's looks, the tray, shortcuts and settings.

use crate::{App, CLASS, OPEN, TRAY, front, hook, on_message, with};
use std::mem::size_of;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
const ON: usize = 1;
/// The user has changed the cursors of Windows.
pub const CURSORS: usize = SPI_SETCURSORS.0 as usize;

/// What happens to the icon in the tray.
#[derive(Clone, Copy)]
pub enum Tray {
    New,
    Changed,
    Gone,
}

impl App {
    /// Apps ding when a key has nowhere to go, which spoils the typing sounds. Windows
    /// forgets this change at sign-out, so a crash cannot silence it for good.
    pub fn mute_ding(&mut self, mute: bool) {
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

    /// Gives the window its colors, corners and backdrop. Returns whether it is see-through.
    pub fn dress(&self) -> bool {
        // Older Windows versions refuse some of these.
        let set = |attribute, value: u32| unsafe { DwmSetWindowAttribute(self.window, attribute, &value as *const u32 as _, 4) }.is_ok();
        let backdrop = [DWMSBT_NONE, DWMSBT_MAINWINDOW, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW][self.settings.backdrop as usize];
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, self.theme.dark as u32);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
        // The page draws its own edge.
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
        let ready = set(DWMWA_SYSTEMBACKDROP_TYPE, backdrop.0 as u32);
        let glass = ready && self.transparency && self.settings.backdrop > 0;
        // Glass needs the frame behind the whole page. One line of it keeps the window's shadow.
        let all = if glass { -1 } else { 0 };
        let margins = MARGINS { cxLeftWidth: all, cxRightWidth: all, cyTopHeight: all, cyBottomHeight: if glass { -1 } else { 1 } };
        let _ = unsafe { DwmExtendFrameIntoClientArea(self.window, &margins) };
        // Windows would show its own buttons through the glass.
        let style = if glass { STYLE & !WS_SYSMENU } else { STYLE };
        unsafe {
            let shown = WINDOW_STYLE(GetWindowLongW(self.window, GWL_STYLE) as u32) & (WS_VISIBLE | WS_MINIMIZE);
            SetWindowLongW(self.window, GWL_STYLE, (style | shown).0 as i32);
            let frame = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(self.window, None, 0, 0, 0, 0, frame);
        }
        glass
    }

    pub fn tray(&self, change: Tray) {
        let change = [NIM_ADD, NIM_MODIFY, NIM_DELETE][change as usize];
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
    pub fn tell(&self, text: &str) {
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

/// Round corners, a shadow and acrylic. Returns whether this Windows has acrylic.
pub fn dress_menu(window: HWND, dark: bool) -> bool {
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

/// Opens a page of the web or of the settings of Windows.
pub fn open(address: &str) {
    unsafe { ShellExecuteW(None, None, &HSTRING::from(address), None, None, SW_SHOWNORMAL) };
}

/// Windows has an option to turn animations off.
pub fn animations() -> bool {
    let mut moving = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut moving as *mut _ as _), Default::default()) };
    moving.as_bool()
}

/// Asks for the shortcuts, or gives them back. Returns whether the first one, which turns sounds on and off, was free.
pub fn shortcuts(window: HWND, on: bool) -> bool {
    unsafe {
        for id in 1..=4 {
            let _ = UnregisterHotKey(window, id);
        }
        // Another app may own a shortcut already.
        let keys = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        let ready = on && RegisterHotKey(window, 1, keys, 'K' as u32).is_ok();
        if on {
            let _ = RegisterHotKey(window, 2, keys, VK_PRIOR.0 as u32);
            let _ = RegisterHotKey(window, 3, keys, VK_NEXT.0 as u32);
            let _ = RegisterHotKey(window, 4, keys, 'V' as u32);
        }
        ready
    }
}

pub fn taskbar_created() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}

/// Tells the app whenever another program comes to the front.
pub fn watch_front() {
    let event = EVENT_SYSTEM_FOREGROUND;
    unsafe {
        SetWinEventHook(event, event, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        came_forward(GetForegroundWindow());
    }
}

fn came_forward(window: HWND) {
    with(|app| {
        let name = front::app_of(window);
        let own = name == front::app_of(app.window);
        app.app_came_forward(name, own);
    });
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, window: HWND, _: i32, _: i32, _: u32, _: u32) {
    came_forward(window);
    hook::renew();
}

/// The first copy of the app that runs, until this is dropped.
pub struct First(HANDLE);

impl Drop for First {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// None when another copy runs already, which then comes forward.
pub fn first() -> Result<Option<First>> {
    unsafe {
        let first = First(CreateMutexW(None, false, w!("KhotKhot.Running"))?);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            PostMessageW(FindWindowW(CLASS, None)?, OPEN, WPARAM(0), LPARAM(0))?;
            return Ok(None);
        }
        Ok(Some(first))
    }
}

/// The rectangles that need paint. A key and the lamp below it are drawn without the keys between them.
pub fn changed_parts(window: HWND) -> Vec<RECT> {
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

/// The edge of the window under the mouse, for dragging it larger or smaller.
pub fn edge(window: HWND, at: POINT) -> Option<u32> {
    let mut area = RECT::default();
    unsafe { GetWindowRect(window, &mut area) }.ok()?;
    let reach = unsafe { GetDpiForWindow(window) } as i32 * 6 / 96;
    // Corners are easier to hit than their two edges.
    let near = |from: i32, wide: i32| from < wide;
    let (left, right) = (at.x - area.left, area.right - 1 - at.x);
    let (top, bottom) = (at.y - area.top, area.bottom - 1 - at.y);
    if ![left, right, top, bottom].iter().any(|from| near(*from, reach)) {
        return None;
    }
    let corner = reach * 3;
    Some(match (near(left, corner), near(right, corner), near(top, corner), near(bottom, corner)) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, ..) => HTLEFT,
        (_, true, ..) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        _ => HTBOTTOM,
    })
}

/// Keeps the window's shape while an edge is dragged, and its size between `least` and the screen's.
pub fn keep_shape(area: &mut RECT, side: u32, height: f32, width: f32, least: f32, work: RECT) {
    let most = ((work.bottom - work.top) as f32 / height).min((work.right - work.left) as f32 / width);
    let (wide, tall) = ((area.right - area.left) as f32 / width, (area.bottom - area.top) as f32 / height);
    let scale = match side {
        WMSZ_TOP | WMSZ_BOTTOM => tall,
        WMSZ_LEFT | WMSZ_RIGHT => wide,
        _ => wide.max(tall),
    };
    let scale = scale.clamp(least.min(most), most);
    let (w, h) = ((width * scale) as i32, (height * scale) as i32);
    // The other edges stay.
    if matches!(side, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT) { area.left = area.right - w } else { area.right = area.left + w }
    if matches!(side, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT) { area.top = area.bottom - h } else { area.bottom = area.top + h }
}

pub fn create_window() -> Result<HWND> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_edge_keeps_the_shape() {
        let work = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let drag = |side, right, bottom| {
            let mut area = RECT { left: 100, top: 100, right, bottom };
            keep_shape(&mut area, side, 590.0, 780.0, 0.8, work);
            (area.left, area.top, area.right - area.left, area.bottom - area.top)
        };
        assert_eq!(drag(WMSZ_RIGHT, 100 + 1170, 300), (100, 100, 1170, 885));
        assert_eq!(drag(WMSZ_BOTTOMRIGHT, 200, 200), (100, 100, 624, 472));
        // No larger than the screen, and from the top the bottom edge stays.
        let large = drag(WMSZ_TOP, 880, 3000);
        assert!(large.3 <= 1040 && large.1 + large.3 == 3000, "{large:?}");
    }
}
