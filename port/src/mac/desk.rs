//! What the Mac does for programs: the menu bar, messages, its dialog for files, shortcuts, and its settings.

use super::hear;
use crate::Choice;
use crate::Win32::Foundation::{HWND, LPARAM, WPARAM};
use crate::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_HOTKEY, WM_LBUTTONUP, WM_RBUTTONUP};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{NonNull, null_mut};
use std::{env, fs};

thread_local! {
    static ICON: RefCell<Option<(Retained<NSStatusItem>, Retained<Ears>)>> = const { RefCell::new(None) };
    /// The window that hears about the icon, and the number of the message.
    static HEARER: Cell<(usize, u32)> = const { Cell::new((0, 0)) };
    static REOPENER: RefCell<Option<Retained<Ears>>> = const { RefCell::new(None) };
    static SHORTCUTS: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "KhotKhotEars"]
    struct Ears;

    unsafe impl NSObjectProtocol for Ears {}

    impl Ears {
        #[unsafe(method(clicked:))]
        fn clicked(&self, _: Option<&AnyObject>) {
            let event = NSApplication::sharedApplication(self.mtm()).currentEvent();
            let right = event.is_some_and(|event| {
                event.r#type() == NSEventType::RightMouseUp || event.modifierFlags().contains(NSEventModifierFlags::Control)
            });
            say(0, if right { WM_RBUTTONUP } else { WM_LBUTTONUP } as isize);
        }
    }

    unsafe impl NSApplicationDelegate for Ears {
        /// The user started the app again while it runs.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _: &NSApplication, _: bool) -> bool {
            choose(Choice::Open);
            false
        }

        #[unsafe(method(applicationShouldTerminate:))]
        fn asked_to_quit(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            // The app ends in its own way, so that it can save and clean up.
            choose(Choice::Quit);
            NSApplicationTerminateReply::TerminateCancel
        }
    }
);

impl Ears {
    fn new(main: MainThreadMarker) -> Retained<Ears> {
        unsafe { msg_send![Ears::alloc(main), init] }
    }
}

fn say(what: usize, how: isize) {
    let (window, message) = HEARER.get();
    if window != 0 {
        let _ = unsafe { PostMessageW(HWND(window as _), message, WPARAM(what), LPARAM(how)) };
    }
}

pub(super) fn choose(choice: Choice) {
    say(choice as usize, 0);
}

pub(super) fn answer_reopen(app: &NSApplication) {
    let ears = Ears::new(app.mtm());
    app.setDelegate(Some(ProtocolObject::from_ref(&*ears)));
    REOPENER.set(Some(ears));
}

/// Shows the icon in the menu bar, or changes it.
pub fn tray(window: HWND, message: u32, on: bool, _: bool, picture: fn(bool) -> (Vec<u8>, i32)) {
    let Some(main) = MainThreadMarker::new() else { return };
    HEARER.set((window.0 as usize, message));
    ICON.with_borrow_mut(|icon| {
        let (item, _) = icon.get_or_insert_with(|| {
            let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
            let ears = Ears::new(main);
            if let Some(button) = item.button(main) {
                unsafe {
                    button.setTarget(Some(&ears));
                    button.setAction(Some(sel!(clicked:)));
                }
                button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
            }
            (item, ears)
        });
        if let (Some(button), Some(image)) = (item.button(main), image(picture(on))) {
            image.setSize(NSSize::new(18.0, 18.0));
            button.setImage(Some(&image));
            button.setToolTip(Some(&NSString::from_str(if on { "KhotKhot · On" } else { "KhotKhot · Paused" })));
        }
    });
}

fn image((mut data, size): (Vec<u8>, i32)) -> Option<Retained<NSImage>> {
    // The Mac wants colors that are already weakened by their transparency.
    for pixel in data.chunks_exact_mut(4) {
        let alpha = pixel[3] as u32;
        pixel[..3].iter_mut().for_each(|part| *part = (*part as u32 * alpha / 255) as u8);
    }
    unsafe {
        let map = NSBitmapImageRep::alloc();
        let map: Option<Retained<NSBitmapImageRep>> = msg_send![
            map, initWithBitmapDataPlanes: null_mut::<*mut u8>(), pixelsWide: size as isize, pixelsHigh: size as isize, bitsPerSample: 8isize,
            samplesPerPixel: 4isize, hasAlpha: true, isPlanar: false, colorSpaceName: NSDeviceRGBColorSpace, bytesPerRow: size as isize * 4,
            bitsPerPixel: 32isize
        ];
        let map = map?;
        data.as_ptr().copy_to_nonoverlapping(map.bitmapData(), data.len());
        let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(size as f64, size as f64));
        image.addRepresentation(&map);
        Some(image)
    }
}

pub fn no_tray() {
    if let Some((item, _)) = ICON.take() {
        NSStatusBar::systemStatusBar().removeStatusItem(&item);
    }
}

/// Opens a page in the browser.
pub fn open(address: &str) {
    if let Some(address) = NSURL::URLWithString(&NSString::from_str(address)) {
        NSWorkspace::sharedWorkspace().openURL(&address);
    }
}

#[link(name = "UserNotifications", kind = "framework")]
unsafe extern "C" {}

/// Shows a short message. Only an app in its bundle may do that.
pub fn tell(text: &str) {
    unsafe {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return;
        }
        let text = NSString::from_str(text);
        let center: *mut AnyObject = msg_send![class!(UNUserNotificationCenter), currentNotificationCenter];
        let center = center as usize;
        let send = RcBlock::new(move |allowed: Bool, _: *mut AnyObject| {
            if allowed.as_bool() {
                let content: Retained<AnyObject> = msg_send![class!(UNMutableNotificationContent), new];
                let _: () = msg_send![&*content, setTitle: &*NSString::from_str("KhotKhot")];
                let _: () = msg_send![&*content, setBody: &*text];
                let request: Retained<AnyObject> = msg_send![
                    class!(UNNotificationRequest), requestWithIdentifier: &*NSString::from_str("khotkhot"), content: &*content,
                    trigger: null_mut::<AnyObject>()
                ];
                let _: () = msg_send![
                    center as *mut AnyObject, addNotificationRequest: &*request, withCompletionHandler: null_mut::<block2::Block<dyn Fn(*mut AnyObject)>>()
                ];
            }
        });
        // 4 stands for messages without a sound or a number.
        let _: () = msg_send![center as *mut AnyObject, requestAuthorizationWithOptions: 4usize, completionHandler: &*send];
    }
}

/// Asks the user for files. Empty when they cancel.
pub fn ask_files(title: &str, about: &str, types: &[&str]) -> Vec<PathBuf> {
    let Some(main) = MainThreadMarker::new() else { return Vec::new() };
    let panel = NSOpenPanel::openPanel(main);
    let kinds: Vec<Retained<NSString>> = types.iter().map(|kind| NSString::from_str(kind)).collect();
    panel.setAllowsMultipleSelection(true);
    panel.setCanChooseDirectories(false);
    panel.setTitle(Some(&NSString::from_str(title)));
    panel.setMessage(Some(&NSString::from_str(about)));
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&kinds)));
    if panel.runModal() != NSModalResponseOK {
        return Vec::new();
    }
    panel.URLs().iter().filter_map(|file| Some(PathBuf::from(file.path()?.to_string()))).collect()
}

/// Moves a file to the trash.
pub fn trash(file: &Path) -> bool {
    let address = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&address, None).is_ok()
}

pub fn is_dark() -> bool {
    let style = NSUserDefaults::standardUserDefaults().stringForKey(&NSString::from_str("AppleInterfaceStyle"));
    style.is_some_and(|style| style.to_string() == "Dark")
}

pub fn animations() -> bool {
    !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

fn library(name: &str) -> PathBuf {
    PathBuf::from(env::var_os("HOME").unwrap_or_default()).join("Library").join(name)
}

pub fn data() -> PathBuf {
    library("Application Support")
}

pub fn settings() -> PathBuf {
    library("Application Support")
}

/// Not the folder for temporary files, which is another one for programs that a terminal starts.
pub fn runtime() -> PathBuf {
    library("Application Support/khotkhot")
}

fn startup_file() -> PathBuf {
    library("LaunchAgents/io.github.genway.khotkhot.plist")
}

pub fn starts() -> Option<bool> {
    Some(startup_file().exists())
}

pub fn start(on: bool) {
    let file = startup_file();
    if !on {
        let _ = fs::remove_file(file);
        return;
    }
    let program = env::current_exe().unwrap_or_default().display().to_string();
    let program = program.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let entry = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\n<key>Label</key><string>io.github.genway.khotkhot</string>\n\
         <key>ProgramArguments</key><array><string>{program}</string><string>--tray</string></array>\n\
         <key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n"
    );
    let _ = file.parent().map(fs::create_dir_all);
    let _ = fs::write(file, entry);
}

/// Calls `act` whenever another program comes to the front.
pub fn watch_front(act: fn()) {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| act());
    unsafe {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let watch = center.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidActivateApplicationNotification), None, None, &block);
        // For as long as the app runs.
        std::mem::forget(watch);
    }
}

/// The name of the program in front, in lowercase, and whether it is this one.
pub fn front() -> Option<(String, bool)> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some((app.localizedName()?.to_string().to_lowercase(), app.processIdentifier() == std::process::id() as i32))
}

/// A Mac keeps the keys of password fields to itself.
pub fn in_password() -> bool {
    hear::is_secret()
}

pub fn watch_passwords(_: bool) {}

#[repr(C)]
#[derive(Clone, Copy)]
struct Key {
    app: u32,
    id: u32,
}

#[repr(C)]
struct Event {
    class: u32,
    kind: u32,
}

type Answer = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn RegisterEventHotKey(code: u32, modifiers: u32, id: Key, target: *mut c_void, options: u32, key: *mut *mut c_void) -> i32;
    fn UnregisterEventHotKey(key: *mut c_void) -> i32;
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(target: *mut c_void, act: Answer, count: usize, list: *const Event, user: *mut c_void, handler: *mut *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn GetEventParameter(event: *mut c_void, name: u32, kind: u32, actual: *mut u32, size: usize, length: *mut usize, data: *mut c_void) -> i32;
}

extern "C" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    let mut key = Key { app: 0, id: 0 };
    let (name, kind) = (u32::from_be_bytes(*b"----"), u32::from_be_bytes(*b"hkid"));
    let got = unsafe { GetEventParameter(event, name, kind, null_mut(), size_of::<Key>(), null_mut(), (&raw mut key).cast()) };
    if got == 0 {
        let _ = unsafe { PostMessageW(crate::MAIN.get(), WM_HOTKEY, WPARAM(key.id as usize), LPARAM(0)) };
    }
    0
}

/// Asks for a key together with Option and Shift, or gives it back. Returns whether it was free.
pub fn grab(id: usize, scan: u16, on: bool) -> bool {
    thread_local!(static READY: Cell<bool> = const { Cell::new(false) });
    crate::shortcut(id, scan, on);
    let Some(code) = hear::code(scan) else { return false };
    SHORTCUTS.with_borrow_mut(|list| unsafe {
        list.retain(|(other, key)| {
            if *other == id {
                UnregisterEventHotKey(*key as _);
            }
            *other != id
        });
        if !on {
            return true;
        }
        let target = GetApplicationEventTarget();
        if !READY.replace(true) {
            // 5 stands for a shortcut that went down.
            let event = Event { class: u32::from_be_bytes(*b"keyb"), kind: 5 };
            InstallEventHandler(target, pressed, 1, &event, null_mut(), null_mut());
        }
        let mut key = null_mut();
        let name = Key { app: u32::from_be_bytes(*b"khot"), id: id as u32 };
        // Shift and Option.
        let free = RegisterEventHotKey(code as u32, 0x200 | 0x800, name, target, 0, &mut key) == 0;
        list.extend(free.then_some((id, key as usize)));
        free
    })
}
