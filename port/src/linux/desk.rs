//! What the desktop does for programs, mostly over D-Bus: the tray, messages, its dialog for files, and its settings.

use crate::Choice;
use crate::Win32::Foundation::{HWND, LPARAM, WPARAM};
use crate::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_LBUTTONUP};
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::{env, fs, thread};
use zbus::blocking::{Connection, MessageIterator, connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, message};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

pub fn is_flatpak() -> bool {
    Path::new("/.flatpak-info").exists()
}

fn session() -> Option<&'static Connection> {
    static SESSION: OnceLock<Option<Connection>> = OnceLock::new();
    SESSION.get_or_init(|| Connection::session().ok()).as_ref()
}

/// Opens a page in the browser.
pub fn open(address: &str) {
    if let Ok(mut opener) = Command::new("xdg-open").arg(address).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        thread::spawn(move || opener.wait());
    }
}

struct Icon {
    window: usize,
    message: u32,
    on: bool,
    strokes: bool,
    picture: fn(bool) -> (Vec<u8>, i32),
}

impl Icon {
    fn say(&self, what: usize, how: isize) {
        let _ = unsafe { PostMessageW(HWND(self.window as _), self.message, WPARAM(what), LPARAM(how)) };
    }
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        "khotkhot".into()
    }

    fn title(&self) -> String {
        "KhotKhot".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let (mut data, size) = (self.picture)(self.on);
        // From red, green, blue and transparency to the order of the tray, with the transparency first.
        data.chunks_exact_mut(4).for_each(|pixel| pixel.rotate_right(1));
        vec![ksni::Icon { width: size, height: size, data }]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: if self.on { "KhotKhot · On" } else { "KhotKhot · Paused" }.into(), ..Default::default() }
    }

    fn activate(&mut self, _: i32, _: i32) {
        self.say(0, WM_LBUTTONUP as isize);
    }

    fn menu(&self) -> Vec<MenuItem<Icon>> {
        let button = |label: &str, choice: Choice| {
            let activate = Box::new(move |icon: &mut Icon| icon.say(choice as usize, 0));
            MenuItem::Standard(StandardItem { label: label.into(), activate, ..Default::default() })
        };
        let switch = |label: &str, checked, choice: Choice| {
            let activate = Box::new(move |icon: &mut Icon| icon.say(choice as usize, 0));
            MenuItem::Checkmark(CheckmarkItem { label: label.into(), checked, activate, ..Default::default() })
        };
        vec![
            switch("Typing sounds", self.on, Choice::Power),
            switch("Show keystrokes", self.strokes, Choice::Strokes),
            MenuItem::Separator,
            button("Next sound", Choice::Next),
            button("Previous sound", Choice::Previous),
            MenuItem::Separator,
            button("Open KhotKhot", Choice::Open),
            button("Settings", Choice::Settings),
            MenuItem::Separator,
            button("Quit", Choice::Quit),
        ]
    }
}

static TRAY: Mutex<Option<Handle<Icon>>> = Mutex::new(None);

/// Shows the icon in the tray, or changes it. The window gets `message` with a `Choice`, or 0 for a click.
pub fn tray(window: HWND, message: u32, on: bool, strokes: bool, picture: fn(bool) -> (Vec<u8>, i32)) {
    let window = window.0 as usize;
    // The answers of the tray can take a while.
    thread::spawn(move || {
        let mut tray = TRAY.lock().unwrap_or_else(|broken| broken.into_inner());
        match &*tray {
            Some(tray) => {
                tray.update(|icon| (icon.on, icon.strokes) = (on, strokes));
            }
            None => {
                let icon = Icon { window, message, on, strokes, picture };
                // Waits for a tray that comes later. A sandbox has its own names on the bus.
                *tray = icon.disable_dbus_name(is_flatpak()).assume_sni_available(true).spawn().ok();
            }
        }
    });
}

pub fn no_tray() {
    if let Some(tray) = TRAY.lock().unwrap_or_else(|broken| broken.into_inner()).take() {
        tray.shutdown().wait();
    }
}

/// Shows a short message.
pub fn tell(text: &str) {
    let text = text.to_owned();
    thread::spawn(move || {
        let hints: HashMap<&str, Value> = [("suppress-sound", Value::from(true)), ("desktop-entry", Value::from("io.github.genway.khotkhot"))].into();
        let body = ("KhotKhot", 0u32, "io.github.genway.khotkhot", "KhotKhot", text, Vec::<&str>::new(), hints, 4000i32);
        let name = "org.freedesktop.Notifications";
        let _ = session()?.call_method(Some(name), "/org/freedesktop/Notifications", Some(name), "Notify", &body);
        Some(())
    });
}

/// Asks the portal for something, and waits for the user's answer.
fn ask_portal(interface: &str, method: &str, title: Option<&str>, mut options: HashMap<&str, Value>) -> Option<HashMap<String, OwnedValue>> {
    let bus = Connection::session().ok()?;
    let token = format!("khotkhot{}", crate::now());
    options.insert("handle_token", Value::from(token.clone()));
    // The place of the answer is known before the question, so the answer cannot be missed.
    let sender = bus.unique_name()?.trim_start_matches(':').replace('.', "_");
    let path = format!("{PORTAL_PATH}/request/{sender}/{token}");
    let rule = MatchRule::builder().msg_type(message::Type::Signal).interface("org.freedesktop.portal.Request").ok()?;
    let rule = rule.member("Response").ok()?.path(path).ok()?.build();
    let mut answers = MessageIterator::for_match_rule(rule, &bus, None).ok()?;
    let _: OwnedObjectPath = match title {
        Some(title) => bus.call_method(Some(PORTAL), PORTAL_PATH, Some(interface), method, &("", title, options)),
        None => bus.call_method(Some(PORTAL), PORTAL_PATH, Some(interface), method, &("", options)),
    }
    .ok()?
    .body()
    .deserialize()
    .ok()?;
    let answer = answers.next()?.ok()?;
    let (code, results): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize().ok()?;
    (code == 0).then_some(results)
}

/// Asks the user for files. Empty when they cancel.
pub fn ask_files(title: &str, about: &str, types: &[&str]) -> Vec<PathBuf> {
    // Names may be in capitals too, and 0 stands for a pattern.
    let any = |kind: &str| kind.chars().map(|c| format!("[{}{}]", c, c.to_ascii_uppercase())).collect::<String>();
    let patterns: Vec<(u32, String)> = types.iter().map(|kind| (0, format!("*.{}", any(kind)))).collect();
    let options: HashMap<&str, Value<'static>> = [("multiple", Value::from(true)), ("filters", Value::from(vec![(about.to_owned(), patterns)]))].into();
    let title = title.to_owned();
    let ask = move || ask_portal("org.freedesktop.portal.FileChooser", "OpenFile", Some(&title), options);
    let answer = crate::wait_for(ask).flatten();
    let files = answer.and_then(|mut answer| Vec::<String>::try_from(answer.remove("uris")?).ok()).unwrap_or_default();
    files.iter().filter_map(|file| Some(PathBuf::from(decode(file.strip_prefix("file://")?)))).collect()
}

/// Turns `%20` and its like back into what they stand for.
fn decode(address: &str) -> String {
    let (bytes, mut out, mut i) = (address.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        let code = (bytes[i] == b'%').then(|| address.get(i + 1..i + 3)).flatten().and_then(|code| u8::from_str_radix(code, 16).ok());
        out.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Moves a file to the trash. Where there is none, the file stays.
pub fn trash(file: &Path) -> bool {
    let done = |mut command: Command| command.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|status| status.success());
    let mut gio = Command::new("gio");
    gio.arg("trash").arg(file);
    done(gio)
}

/// Whether the desktop prefers dark windows.
pub fn is_dark() -> bool {
    let ask = || -> Option<u32> {
        let body = ("org.freedesktop.appearance", "color-scheme");
        let answer = session()?.call_method(Some(PORTAL), PORTAL_PATH, Some("org.freedesktop.portal.Settings"), "Read", &body).ok()?;
        let value: OwnedValue = answer.body().deserialize().ok()?;
        // The value is inside of another one.
        let mut value = Value::from(value);
        while let Value::Value(inner) = value {
            value = *inner;
        }
        u32::try_from(value).ok()
    };
    ask() == Some(1)
}

fn startup_file() -> PathBuf {
    let home = || PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config");
    env::var_os("XDG_CONFIG_HOME").map_or_else(home, PathBuf::from).join("autostart/io.github.genway.khotkhot.desktop")
}

/// Whether the app starts with the desktop. A sandbox cannot look, and gives None.
pub fn starts() -> Option<bool> {
    (!is_flatpak()).then(|| startup_file().exists())
}

pub fn start(on: bool) {
    if is_flatpak() {
        thread::spawn(move || {
            let command = Value::from(vec!["khotkhot", "--tray"]);
            let options = [("reason", Value::from("Keyboard sounds from the start")), ("autostart", Value::from(on)), ("commandline", command)].into();
            ask_portal("org.freedesktop.portal.Background", "RequestBackground", None, options)
        });
        return;
    }
    let file = startup_file();
    if !on {
        let _ = fs::remove_file(file);
        return;
    }
    let program = env::current_exe().unwrap_or_default();
    // Quotes keep a path with spaces together.
    let program = program.display().to_string().replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");
    let entry = format!("[Desktop Entry]\nType=Application\nName=KhotKhot\nExec=\"{program}\" --tray\nIcon=io.github.genway.khotkhot\n");
    let _ = file.parent().map(fs::create_dir_all);
    let _ = fs::write(file, entry);
}

/// Whether a player says that it plays.
pub fn music_plays() -> Option<bool> {
    let bus = session()?;
    let names: Vec<String> = bus.call_method(Some("org.freedesktop.DBus"), "/", Some("org.freedesktop.DBus"), "ListNames", &()).ok()?.body().deserialize().ok()?;
    let plays = |name: &String| {
        let body = ("org.mpris.MediaPlayer2.Player", "PlaybackStatus");
        let answer = bus.call_method(Some(name.as_str()), "/org/mpris/MediaPlayer2", Some("org.freedesktop.DBus.Properties"), "Get", &body).ok()?;
        let value: OwnedValue = answer.body().deserialize().ok()?;
        String::try_from(value).ok()
    };
    Some(names.iter().filter(|name| name.starts_with("org.mpris.MediaPlayer2.")).any(|name| plays(name).as_deref() == Some("Playing")))
}

fn pactl(words: &[&str]) -> Option<String> {
    let answer = Command::new("pactl").args(words).env("LC_ALL", "C").stderr(Stdio::null()).output().ok()?;
    answer.status.success().then(|| String::from_utf8_lossy(&answer.stdout).into_owned())
}

pub fn microphone_in_use() -> Option<bool> {
    // Meters that only show how loud it is do not record.
    let list = pactl(&["list", "source-outputs"])?;
    Some(list.split("Source Output #").skip(1).any(|user| user.contains("Corked: no") && !user.contains("media.name = \"Peak detect\"")))
}

pub fn no_headphones() -> Option<bool> {
    let (name, list) = (pactl(&["get-default-sink"])?, pactl(&["list", "sinks"])?);
    let line = format!("Name: {}", name.trim());
    let sink = list.split("Sink #").find(|sink| sink.lines().any(|part| part.trim() == line))?.to_lowercase();
    let port = sink.lines().find_map(|part| part.trim().strip_prefix("active port:").map(str::to_owned)).unwrap_or_default();
    let on_ears = |text: &str| text.contains("head");
    Some(!on_ears(&port) && !sink.contains("device.form_factor = \"head"))
}

static IN_PASSWORD: AtomicBool = AtomicBool::new(false);
static WATCHED: AtomicBool = AtomicBool::new(false);

pub fn in_password() -> bool {
    WATCHED.load(Relaxed) && IN_PASSWORD.load(Relaxed)
}

/// Follows the keyboard's focus the way that screen readers do.
pub fn watch_passwords(on: bool) {
    static STARTED: OnceLock<()> = OnceLock::new();
    WATCHED.store(on, Relaxed);
    if on {
        STARTED.get_or_init(|| _ = thread::spawn(follow_focus));
    }
}

fn follow_focus() -> Option<()> {
    let bus = session()?;
    // Programs tell nothing until someone asks for it.
    let set = ("org.a11y.Status", "IsEnabled", Value::from(true));
    let _ = bus.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.freedesktop.DBus.Properties"), "Set", &set);
    let address: String = bus.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.a11y.Bus"), "GetAddress", &()).ok()?.body().deserialize().ok()?;
    let bus = connection::Builder::address(address.as_str()).ok()?.build().ok()?;
    let registry = "org.a11y.atspi.Registry";
    let _ = bus.call_method(Some(registry), "/org/a11y/atspi/registry", Some(registry), "RegisterEvent", &("object:state-changed:focused"));
    let rule = MatchRule::builder().msg_type(message::Type::Signal).interface("org.a11y.atspi.Event.Object").ok()?;
    let rule = rule.member("StateChanged").ok()?.arg(0, "focused").ok()?.build();
    for event in MessageIterator::for_match_rule(rule, &bus, Some(64)).ok()?.flatten() {
        let header = event.header();
        let (Some(sender), Some(path)) = (header.sender(), header.path()) else { continue };
        let Ok((_, gained)) = event.body().deserialize::<(String, i32)>().or_else(|_| {
            event.body().deserialize::<(String, i32, i32, OwnedValue, HashMap<String, OwnedValue>)>().map(|body| (body.0, body.1))
        }) else {
            continue;
        };
        if gained == 0 {
            continue;
        }
        let role = bus.call_method(Some(sender.as_str()), path, Some("org.a11y.atspi.Accessible"), "GetRole", &());
        let role: Option<u32> = role.ok().and_then(|role| role.body().deserialize().ok());
        // The number for fields that hide what is typed.
        IN_PASSWORD.store(role == Some(40), Relaxed);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_files_become_paths() {
        assert_eq!(decode("/home/a%20b/100%25%E0%A6%95.wav"), "/home/a b/100%ক.wav");
        assert_eq!(decode("/odd%zz%2"), "/odd%zz%2");
    }
}
