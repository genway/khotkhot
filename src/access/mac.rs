//! Hands the description of a window to the screen reader of the Mac.

use super::Handler;
use crate::watch;
use accesskit::{ActivationHandler, TreeUpdate};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// None without a view, as in tests.
pub struct Adapter(Option<accesskit_macos::SubclassingAdapter>);

pub use accesskit_macos::QueuedEvents;

struct Start(usize);

impl ActivationHandler for Start {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // The app may be in use. The window describes itself when it is drawn again.
        let _ = unsafe { PostMessageW(HWND(self.0 as _), watch::CHANGED, WPARAM(0), LPARAM(0)) };
        None
    }
}

impl Adapter {
    pub fn new(window: HWND, _: bool, handler: Handler) -> Adapter {
        let view = port::os::view(window);
        // The view lives as long as its window, which goes after the adapter.
        Adapter((!view.is_null()).then(|| unsafe { accesskit_macos::SubclassingAdapter::new(view, Start(window.0 as usize), handler) }))
    }

    pub fn update_if_active(&mut self, tree: impl FnOnce() -> TreeUpdate) -> Option<QueuedEvents> {
        self.0.as_mut()?.update_if_active(tree)
    }

    pub fn update_window_focus_state(&mut self, focused: bool) -> Option<QueuedEvents> {
        self.0.as_mut()?.update_view_focus_state(focused)
    }
}
