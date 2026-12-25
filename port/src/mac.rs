//! Windows, the mouse and screens on a Mac, with AppKit. Places count from the top of the first screen, in the points of
//! the Mac. Pictures have `density` pixels for each point.

#[path = "mac/desk.rs"]
mod desk;
#[path = "mac/hear.rs"]
mod hear;
#[path = "mac/sound.rs"]
mod sound;

pub use desk::*;
pub use hear::{follow_mouse, hear, hold_keys, modifiers, trouble, typed};
pub use sound::{FRAMES, RATE, Speaker, microphone_in_use, music_plays, no_headphones};

use crate::Win32::Foundation::*;
use crate::Win32::UI::Controls::WM_MOUSELEAVE;
use crate::Win32::UI::Input::KeyboardAndMouse::*;
use crate::Win32::UI::WindowsAndMessaging::*;
use crate::core::Result;
use crate::{Screen, change};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

struct Shown {
    window: Retained<Pane>,
    view: Retained<Face>,
}

thread_local! {
    static SHOWN: RefCell<HashMap<usize, Shown>> = RefCell::default();
    static LAST: Cell<usize> = const { Cell::new(0) };
    static UNDER: Cell<Option<usize>> = const { Cell::new(None) };
    static SHAPE: Cell<usize> = const { Cell::new(0) };
    static WHEEL: Cell<f64> = const { Cell::new(0.0) };
}

struct Name {
    id: usize,
    /// Whether it may have the keyboard.
    keys: bool,
}

define_class!(
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "KhotKhotPane"]
    #[ivars = Name]
    struct Pane;

    impl Pane {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            self.ivars().keys
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            self.ivars().keys
        }

        #[unsafe(method(becomeKeyWindow))]
        fn become_key(&self) {
            let _: () = unsafe { msg_send![super(self), becomeKeyWindow] };
            crate::activated(HWND(self.ivars().id as _), true);
        }

        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            let _: () = unsafe { msg_send![super(self), resignKeyWindow] };
            crate::activated(HWND(self.ivars().id as _), false);
        }
    }
);

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "KhotKhotFace"]
    #[ivars = usize]
    struct Face;

    impl Face {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn left_down(&self, event: &NSEvent) {
            if crate::pressed(self.name(), self.place(event), false)
                && let Some(window) = self.window()
            {
                window.performWindowDragWithEvent(event);
                learn_place(self.name());
            }
        }

        #[unsafe(method(mouseUp:))]
        fn left_up(&self, event: &NSEvent) {
            crate::released(self.name(), self.place(event), false);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_down(&self, event: &NSEvent) {
            crate::pressed(self.name(), self.place(event), true);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_up(&self, event: &NSEvent) {
            crate::released(self.name(), self.place(event), true);
        }

        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            crate::moved(self.name(), self.place(event));
        }

        #[unsafe(method(mouseDragged:))]
        fn dragged(&self, event: &NSEvent) {
            crate::moved(self.name(), self.place(event));
        }

        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _: &NSEvent) {
            UNDER.set(Some(*self.ivars()));
        }

        #[unsafe(method(mouseExited:))]
        fn left(&self, _: &NSEvent) {
            if UNDER.get() == Some(*self.ivars()) {
                UNDER.set(None);
            }
            let _ = unsafe { PostMessageW(self.name(), WM_MOUSELEAVE, WPARAM(0), LPARAM(0)) };
        }

        #[unsafe(method(scrollWheel:))]
        fn wheel(&self, event: &NSEvent) {
            // A notch of a wheel is 1, and a finger's movement is in points.
            let unit = if event.hasPreciseScrollingDeltas() { 3.0 } else { 120.0 };
            let turned = WHEEL.get() + event.scrollingDeltaY() * unit;
            WHEEL.set(turned.fract());
            if turned.trunc() != 0.0 {
                crate::wheeled(self.name(), self.place(event), turned.clamp(-1200.0, 1200.0) as i32);
            }
        }

        #[unsafe(method(keyDown:))]
        fn key(&self, event: &NSEvent) {
            let flags = event.modifierFlags();
            SHIFT.store(flags.contains(NSEventModifierFlags::Shift), Relaxed);
            let command = flags.contains(NSEventModifierFlags::Command);
            let key = match event.keyCode() {
                // Command with W closes, M minimizes and Q quits.
                13 if command => return self.post(WM_CLOSE, 0),
                46 if command => return self.post(WM_SYSCOMMAND, SC_MINIMIZE as usize),
                12 if command => return desk::choose(crate::Choice::Quit),
                36 | 76 => VK_RETURN,
                48 => VK_TAB,
                49 => VK_SPACE,
                53 => VK_ESCAPE,
                115 => VK_HOME,
                119 => VK_END,
                123 => VK_LEFT,
                124 => VK_RIGHT,
                125 => VK_DOWN,
                126 => VK_UP,
                _ => return,
            };
            key_down(self.name(), key, false);
        }

        #[unsafe(method(updateTrackingAreas))]
        fn track(&self) {
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
            self.trackingAreas().iter().for_each(|area| self.removeTrackingArea(&area));
            let how = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            let area = unsafe { NSTrackingArea::initWithRect_options_owner_userInfo(NSTrackingArea::alloc(), self.bounds(), how, Some(self), None) };
            self.addTrackingArea(&area);
        }
    }
);

impl Face {
    fn name(&self) -> HWND {
        HWND(*self.ivars() as _)
    }

    fn post(&self, message: u32, wparam: usize) {
        let _ = unsafe { PostMessageW(self.name(), message, WPARAM(wparam), LPARAM(0)) };
    }

    fn place(&self, event: &NSEvent) -> POINT {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        POINT { x: at.x.floor() as i32, y: at.y.floor() as i32 }
    }
}

/// The app, which has no icon in the Dock. Only the first thread has it.
fn app() -> Option<Retained<NSApplication>> {
    thread_local!(static READY: Cell<bool> = const { Cell::new(false) });
    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    if !READY.replace(true) {
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        desk::answer_reopen(&app);
        app.finishLaunching();
    }
    Some(app)
}

fn with<T>(window: HWND, act: impl FnOnce(&Shown) -> T) -> Option<T> {
    // A copy, because AppKit calls back while it works.
    let shown = SHOWN.with_borrow(|list| list.get(&(window.0 as usize)).map(|shown| Shown { window: shown.window.clone(), view: shown.view.clone() }))?;
    Some(act(&shown))
}

/// The height of the first screen. The Mac counts from its bottom.
fn floor() -> f64 {
    MainThreadMarker::new().and_then(|main| NSScreen::screens(main).firstObject()).map_or(0.0, |screen| screen.frame().size.height)
}

fn to_mac(area: &RECT) -> NSRect {
    let size = NSSize::new((area.right - area.left).max(1) as f64, (area.bottom - area.top).max(1) as f64);
    NSRect::new(NSPoint::new(area.left as f64, floor() - area.top as f64 - size.height), size)
}

fn from_mac(area: NSRect) -> RECT {
    let (left, top) = (area.origin.x.round() as i32, (floor() - area.origin.y - area.size.height).round() as i32);
    RECT { left, top, right: left + area.size.width.round() as i32, bottom: top + area.size.height.round() as i32 }
}

/// The user moved the window.
fn learn_place(window: HWND) {
    if let Some(area) = with(window, |shown| from_mac(shown.window.frame())) {
        change(window, |window| window.area = area);
    }
}

pub fn create(more: WINDOW_EX_STYLE, title: &str, area: &RECT) -> Result<HWND> {
    let id = LAST.get() + 1;
    LAST.set(id);
    // Tests run on other threads, where a Mac has no windows. They go on without seeing them.
    let (Some(main), Some(_)) = (MainThreadMarker::new(), app()) else { return Ok(HWND(id as _)) };
    let layer = more.contains(WS_EX_TRANSPARENT);
    let menu = more.contains(WS_EX_TOOLWINDOW) && !layer;
    let style = if layer || menu { NSWindowStyleMask::Borderless } else { NSWindowStyleMask::Borderless | NSWindowStyleMask::Miniaturizable };
    let keys = !layer && !more.contains(WS_EX_NOACTIVATE);
    let pane = Pane::alloc(main).set_ivars(Name { id, keys });
    let window: Retained<Pane> = unsafe {
        msg_send![super(pane), initWithContentRect: to_mac(area), styleMask: style, backing: NSBackingStoreType::Buffered, defer: false]
    };
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str(title));
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(!layer);
    window.setIgnoresMouseEvents(layer);
    window.setAcceptsMouseMovedEvents(true);
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);
    if layer || menu {
        // Above the Dock and the menu bar, in every space, and also over programs that fill the screen.
        window.setLevel(if menu { NSPopUpMenuWindowLevel } else { NSScreenSaverWindowLevel });
        let everywhere = NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary;
        window.setCollectionBehavior(everywhere | NSWindowCollectionBehavior::IgnoresCycle);
    } else {
        window.setCollectionBehavior(NSWindowCollectionBehavior::MoveToActiveSpace);
    }
    let face = Face::alloc(main).set_ivars(id);
    let view: Retained<Face> = unsafe { msg_send![super(face), initWithFrame: NSRect::new(NSPoint::ZERO, to_mac(area).size)] };
    view.setWantsLayer(true);
    window.setContentView(Some(&view));
    window.makeFirstResponder(Some(&view));
    SHOWN.with_borrow_mut(|list| list.insert(id, Shown { window, view }));
    Ok(HWND(id as _))
}

/// The view that fills a window.
pub fn view(window: HWND) -> *mut c_void {
    with(window, |shown| (&raw const *shown.view).cast_mut().cast()).unwrap_or(null_mut())
}

pub fn destroy(window: HWND) {
    let gone = SHOWN.with_borrow_mut(|list| list.remove(&(window.0 as usize)));
    if UNDER.get() == Some(window.0 as usize) {
        UNDER.set(None);
    }
    if let Some(shown) = gone {
        shown.window.orderOut(None);
        shown.window.close();
    }
}

pub fn place(window: HWND, area: &RECT) {
    with(window, |shown| shown.window.setFrame_display(to_mac(area), false));
}

pub fn show(window: HWND, active: bool) {
    with(window, |shown| {
        if shown.window.isMiniaturized() {
            shown.window.deminiaturize(None);
        }
        shown.window.orderFrontRegardless();
    });
    if active {
        focus(window);
    }
}

pub fn hide(window: HWND) {
    if UNDER.get() == Some(window.0 as usize) {
        UNDER.set(None);
    }
    with(window, |shown| shown.window.orderOut(None));
}

pub fn raise(window: HWND) {
    with(window, |shown| shown.window.orderFrontRegardless());
}

pub fn focus(window: HWND) {
    #[allow(deprecated)]
    app().iter().for_each(|app| app.activateIgnoringOtherApps(true));
    with(window, |shown| shown.window.makeKeyAndOrderFront(None));
}

pub fn minimize(window: HWND) {
    with(window, |shown| shown.window.miniaturize(None));
}

pub fn strength(window: HWND, share: f32) {
    with(window, |shown| shown.window.setAlphaValue(share as f64));
}

pub fn cursor(shape: usize) {
    SHAPE.set(shape);
    if MainThreadMarker::new().is_none() {
        return;
    }
    let cursor = match shape {
        1 => NSCursor::pointingHandCursor(),
        #[allow(deprecated)]
        2 => NSCursor::resizeLeftRightCursor(),
        _ => NSCursor::arrowCursor(),
    };
    cursor.set();
}

pub fn under_mouse() -> Option<HWND> {
    UNDER.get().map(|id| HWND(id as _))
}

/// Works on every thread.
pub fn mouse() -> POINT {
    hear::mouse()
}

/// Whether the system itself notices shortcuts from `grab`.
pub fn grabs() -> bool {
    true
}

/// Pixels of a picture for each unit of a window.
pub fn density() -> f32 {
    MainThreadMarker::new().map_or(1.0, |main| NSScreen::screens(main).iter().map(|screen| screen.backingScaleFactor()).fold(1.0, f64::max) as f32)
}

pub fn screens() -> Vec<Screen> {
    let screen = |screen: Retained<NSScreen>| Screen { area: from_mac(screen.frame()), work: from_mac(screen.visibleFrame()), scale: 1.0 };
    let list: Vec<Screen> = MainThreadMarker::new().map_or_else(Vec::new, |main| NSScreen::screens(main).iter().map(screen).collect());
    let area = RECT { left: 0, top: 0, right: 1440, bottom: 900 };
    if list.is_empty() { vec![Screen { area, work: area, scale: 1.0 }] } else { list }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut c_void;
    static kCGColorSpaceSRGB: *const c_void;
    fn CGDataProviderCreateWithCFData(data: *const c_void) -> *mut c_void;
    fn CGDataProviderRelease(provider: *mut c_void);
    #[allow(clippy::too_many_arguments)]
    fn CGImageCreate(
        width: usize, height: usize, bits: usize, pixel: usize, row: usize, space: *mut c_void, info: u32, provider: *mut c_void,
        decode: *const f64, smooth: bool, intent: i32,
    ) -> *mut c_void;
    fn CGImageRelease(image: *mut c_void);
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

/// Shows a picture in a window. It has red, green, blue and transparency for each pixel, already weakened by its
/// transparency. `round` is the radius of the corners, in pixels. A Mac always takes the whole picture.
pub fn put(window: HWND, picture: &[u8], width: usize, _: RECT, round: f32) {
    let height = picture.len() / 4 / width.max(1);
    with(window, |shown| unsafe {
        let data = NSData::with_bytes(picture);
        let provider = CGDataProviderCreateWithCFData((&raw const *data).cast());
        thread_local!(static SPACE: *mut c_void = unsafe { CGColorSpaceCreateWithName(kCGColorSpaceSRGB) });
        // 1 stands for transparency in the last place, which has weakened the colors.
        let image = SPACE.with(|space| CGImageCreate(width, height, 8, 32, width * 4, *space, 1, provider, std::ptr::null(), false, 0));
        CGDataProviderRelease(provider);
        let layer: *mut AnyObject = msg_send![&*shown.view, layer];
        let transaction = objc2::class!(CATransaction);
        // Pictures change at once, without a fade.
        let _: () = msg_send![transaction, begin];
        let _: () = msg_send![transaction, setDisableActions: true];
        let density = width as f64 / shown.view.bounds().size.width.max(1.0);
        let _: () = msg_send![layer, setContentsScale: density];
        let _: () = msg_send![layer, setCornerRadius: round as f64 / density];
        let _: () = msg_send![layer, setMasksToBounds: round > 0.0];
        let _: () = msg_send![layer, setContents: image.cast::<AnyObject>()];
        let _: () = msg_send![transaction, commit];
        CGImageRelease(image);
    });
}

static WOKEN: AtomicBool = AtomicBool::new(false);

/// Ends the wait of the thread that handles messages.
pub fn wake() {
    if WOKEN.swap(true, Relaxed) {
        return;
    }
    autoreleasepool(|_| unsafe {
        let class = objc2::class!(NSEvent);
        let zero = NSPoint::ZERO;
        let event: *mut AnyObject = msg_send![
            class, otherEventWithType: NSEventType::ApplicationDefined, location: zero, modifierFlags: 0usize, timestamp: 0f64,
            windowNumber: 0isize, context: null_mut::<AnyObject>(), subtype: 0i16, data1: 0isize, data2: 0isize
        ];
        let app: *mut AnyObject = msg_send![objc2::class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, postEvent: event, atStart: false];
    });
}

/// Brings in what happened, and waits for something when there is nothing. None waits for as long as it takes.
pub fn pump(wait: Option<Duration>) {
    autoreleasepool(|_| {
        let Some(app) = app() else { return };
        // Not when the event arrives: menus and moved windows take events for themselves, and it would never be sent again.
        WOKEN.store(false, Relaxed);
        let mut until = match wait {
            Some(wait) => NSDate::dateWithTimeIntervalSinceNow(wait.as_secs_f64()),
            None => NSDate::distantFuture(),
        };
        loop {
            let mode = unsafe { NSDefaultRunLoopMode };
            let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), mode, true) else { return };
            if event.r#type() != NSEventType::ApplicationDefined {
                app.sendEvent(&event);
            }
            // Only the first one is worth waiting for.
            until = NSDate::distantPast();
        }
    });
}
