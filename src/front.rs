//! Watches which app is in front and whether the cursor is in a password field.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PWSTR, w};

/// Parts of Windows that come forward on the way to the tray or the Start menu.
const SHELL: [&str; 5] =
    ["explorer.exe", "searchhost.exe", "shellexperiencehost.exe", "startmenuexperiencehost.exe", "lockapp.exe"];

pub fn is_shell(app: &str) -> bool {
    SHELL.contains(&app)
}

/// Parts of Windows that ask for a password, a PIN or a permission.
pub const SIGN_IN: [&str; 5] = ["credentialuibroker.exe", "pickerhost.exe", "consent.exe", "logonui.exe", "lockapp.exe"];

/// Whether what is typed here must stay private, even while no password field has the cursor.
pub fn is_sign_in(app: &str) -> bool {
    SIGN_IN.contains(&app)
}

/// The program that owns a window, as a lowercase file name.
pub fn app_of(window: HWND) -> Option<String> {
    unsafe {
        // Store apps draw inside a frame that belongs to Windows.
        let inner = FindWindowExW(window, None, w!("Windows.UI.Core.CoreWindow"), None).unwrap_or(window);
        let mut id = 0;
        GetWindowThreadProcessId(inner, Some(&mut id));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let mut path = [0; 1024];
        let mut length = path.len() as u32;
        let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        found.ok()?;
        let path = String::from_utf16_lossy(&path[..length as usize]);
        path.rsplit('\\').next().map(str::to_lowercase)
    }
}

static IN_PASSWORD: AtomicBool = AtomicBool::new(false);

pub fn in_password() -> bool {
    IN_PASSWORD.load(Relaxed)
}

/// Follows the focus on its own thread, because an app can answer slowly.
pub struct PasswordWatch(u32);

impl PasswordWatch {
    pub fn start() -> PasswordWatch {
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let mut message = MSG::default();
            // Creates the queue, so that a quick stop is not lost.
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
            let _ = send.send(GetCurrentThreadId());
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            check_focus();
            let (event, flags) = (EVENT_OBJECT_FOCUS, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            let hook = SetWinEventHook(event, event, None, Some(on_focus), 0, 0, flags);
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&message);
            }
            let _ = UnhookWinEvent(hook);
            IN_PASSWORD.store(false, Relaxed);
        });
        PasswordWatch(receive.recv().unwrap_or(0))
    }
}

impl Drop for PasswordWatch {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn on_focus(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    check_focus();
}

fn check_focus() {
    thread_local!(static CLIENT: Option<IUIAutomation> = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).ok() });
    let secret = CLIENT.with(|client| unsafe {
        let focused = client.as_ref()?.GetFocusedElement().ok()?;
        Some(focused.CurrentIsPassword().ok()?.as_bool())
    });
    IN_PASSWORD.store(secret.unwrap_or(false), Relaxed);
}
