//! Hands the description of a window to the screen readers of Linux.

use super::Handler;
use crate::watch;
use accesskit::{ActivationHandler, DeactivationHandler, TreeUpdate};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub struct Adapter(accesskit_unix::Adapter);

/// Windows wants its events later. Here they are on their way already.
pub struct QueuedEvents;

impl QueuedEvents {
    pub fn raise(self) {}
}

struct Start(usize);

impl ActivationHandler for Start {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // This is another thread. The window describes itself when it is drawn again.
        let _ = unsafe { PostMessageW(HWND(self.0 as _), watch::CHANGED, WPARAM(0), LPARAM(0)) };
        None
    }
}

struct End;

impl DeactivationHandler for End {
    fn deactivate_accessibility(&mut self) {}
}

impl Adapter {
    pub fn new(window: HWND, focused: bool, handler: Handler) -> Adapter {
        let mut adapter = accesskit_unix::Adapter::new(Start(window.0 as usize), handler, End);
        adapter.update_window_focus_state(focused);
        Adapter(adapter)
    }

    pub fn update_if_active(&mut self, tree: impl FnOnce() -> TreeUpdate) -> Option<QueuedEvents> {
        self.0.update_if_active(tree);
        None
    }

    pub fn update_window_focus_state(&mut self, focused: bool) -> Option<QueuedEvents> {
        self.0.update_window_focus_state(focused);
        None
    }
}
