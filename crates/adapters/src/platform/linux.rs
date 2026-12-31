//! Linux. The desktops differ, so the app asks the one that runs. `linux_desktop.rs` has the calls.

use super::linux_desktop::{self as desktop, Look};
use super::{Alert, Login, Permission, Signal, unix};
use midmari_core::shortcut::{Shortcut, key_name};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::thread::spawn;
use std::time::Duration;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

/// The time that a window waits for the desktop. A service that is slower counts as missing.
const PATIENCE: Duration = Duration::from_millis(300);
/// The time that another thread waits for an answer.
const ANSWER: Duration = Duration::from_secs(5);

static LOOK: Mutex<Look> = Mutex::new(Look::UNKNOWN);

type Listener = Arc<dyn Fn(Signal) + Send + Sync>;

/// The app, for what the desktop tells it.
static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

/// The bus of the desktop. A computer without a desktop has none, and then the app offers less.
static BUS: LazyLock<Option<Connection>> = LazyLock::new(|| {
    let bus = Builder::session()
        .and_then(|bus| desktop::offer(bus.method_timeout(ANSWER), || tell(Signal::Front)))
        .and_then(Builder::build);
    let bus = bus
        .map_err(|e| eprintln!("There is no desktop to ask: {e}"))
        .ok()?;
    let (first, read) = channel();
    let of_look = bus.clone();
    spawn(move || {
        let end = desktop::follow_look(&of_look, |look| {
            *LOOK.lock().unwrap_or_else(PoisonError::into_inner) = look;
            let _ = first.send(());
            tell(Signal::Look);
        });
        if let Err(e) = end {
            eprintln!("The app does not follow the look of the desktop: {e}");
        }
    });
    let _ = read.recv_timeout(PATIENCE);
    Some(bus)
});

fn tell(signal: Signal) {
    let listener = LISTENER.lock().unwrap_or_else(PoisonError::into_inner);
    // The call can take a while, and must not keep the others out.
    let call = listener.clone();
    drop(listener);
    if let Some(call) = call {
        call(signal);
    }
}

fn look() -> Look {
    LazyLock::force(&BUS);
    *LOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks the desktop on another thread, and waits only a moment for it.
fn ask<T: Send + 'static>(question: impl FnOnce(&Connection) -> T + Send + 'static) -> Option<T> {
    let bus = BUS.clone()?;
    let (answer, heard) = channel();
    spawn(move || answer.send(question(&bus)));
    heard.recv_timeout(PATIENCE).ok()
}

/// Whether the app can keep the screen awake.
pub fn keeps_awake() -> bool {
    look().holds_awake
}

/// Holds the screen awake until it is dropped. The desktop also lets go when the app ends.
pub struct Awake(#[allow(dead_code)] Sender<()>); // Its drop ends the thread.

impl Awake {
    pub fn start() -> Result<Self> {
        let bus = BUS.clone().ok_or(ErrorKind::Unsupported)?;
        let (awake, end) = channel::<()>();
        spawn(move || {
            let done = desktop::hold_awake(&bus).and_then(|hold| {
                let _ = end.recv();
                desktop::release(&bus, &hold)
            });
            if let Err(e) = done {
                eprintln!("The screen can sleep: {e}");
            }
        });
        Ok(Self(awake))
    }
}

/// Whether the app goes on in the tray after its window closes.
pub fn stays_in_tray() -> bool {
    ask(desktop::shows_tray).unwrap_or_default()
}

/// Whether this is the only Midmari of the person. When another one runs, that one opens its window.
/// Two of them would write to one history.
pub fn is_only() -> bool {
    let Some(bus) = &*BUS else { return true };
    desktop::claim(bus).unwrap_or_else(|e| {
        eprintln!("The app does not know whether another one runs: {e}");
        true
    })
}

/// A folder from the XDG standard, or its usual place in the home folder.
fn folder(variable: &str, usual: &str) -> Option<PathBuf> {
    match std::env::var_os(variable) {
        Some(path) if Path::new(&path).is_absolute() => Some(path.into()),
        _ => Some(std::env::home_dir()?.join(usual)),
    }
}

fn config_folder() -> Option<PathBuf> {
    folder("XDG_CONFIG_HOME", ".config")
}

/// The desktop knows the name of the folder in the language of the person.
pub fn downloads_folder() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    let answer = Command::new("xdg-user-dir").arg("DOWNLOAD").output();
    let named = answer.ok().and_then(|a| String::from_utf8(a.stdout).ok());
    let named = named.map(|path| PathBuf::from(path.trim_end()));
    // Without a name for it, the tool gives the home folder.
    let named = named.filter(|path| path.is_absolute() && *path != home);
    Some(named.unwrap_or_else(|| home.join("Downloads")))
}

pub fn settings_folder() -> Option<PathBuf> {
    Some(config_folder()?.join("midmari"))
}

pub fn data_folder() -> Option<PathBuf> {
    Some(folder("XDG_DATA_HOME", ".local/share")?.join("midmari"))
}

/// Whether the system asks every app to move less.
pub fn asks_for_less_motion() -> bool {
    look().less_motion
}

/// The language of the texts of the system. The first of these names that has a value counts.
pub fn language() -> String {
    let values = ["LC_ALL", "LC_MESSAGES", "LANG"].map(|name| std::env::var(name).ok());
    let first = values.into_iter().flatten().find(|value| !value.is_empty());
    first.unwrap_or_default()
}

/// Whether the system has a dark look.
pub fn is_dark() -> bool {
    look().dark
}

/// Whether the computer runs on its battery now: it has a power supply, and none of them is plugged in.
pub fn is_on_battery() -> bool {
    let Ok(all) = std::fs::read_dir("/sys/class/power_supply") else {
        return false;
    };
    let read = |path: PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let mut mains = all
        .flatten()
        .map(|supply| supply.path())
        .filter(|path| matches!(read(path.join("type")).trim(), "Mains" | "USB"))
        .map(|path| read(path.join("online")).trim() == "1")
        .peekable();
    mains.peek().is_some() && !mains.any(|plugged| plugged)
}

/// Brings the app in front of the others. Linux decides this by itself when a window opens.
pub fn to_front() {}

/// A desktop shows only open windows in its bar.
pub fn to_tray() {}

pub fn open_notification_settings() {}

pub fn open_bluetooth_settings() {}

/// Linux asks no person before an app uses Bluetooth.
pub fn bluetooth() -> Permission {
    Permission::Allowed
}

/// Whether Bluetooth is on. The Bluetooth library says it on this system, so there is no answer here.
pub fn bluetooth_is_on() -> Option<bool> {
    None
}

pub fn ask_for_bluetooth() {}

/// The menu would stand inside the window. The screens, the tray icon, and the keys hold every choice.
pub const HAS_MENU: bool = false;

/// A session pauses while the computer sleeps.
pub const RUNS_ASLEEP: bool = false;

/// The word on the button that helps to switch Bluetooth on. Each desktop has its own page for it, so there is no button.
pub const TURN_ON_BLUETOOTH: Option<&str> = None;

pub fn turn_on_bluetooth() {}

pub fn open_calendar_settings() {}

/// Opens a page in the browser.
pub fn open_page(url: &str) {
    unix::open_with("xdg-open", url);
}

/// The file in the folder of what opens at login.
fn login_file() -> Option<PathBuf> {
    let base = config_folder()?;
    Some(
        base.join("autostart")
            .join(format!("{}.desktop", desktop::APP)),
    )
}

pub fn login() -> Login {
    let Some(file) = login_file() else {
        return Login::Missing;
    };
    match std::fs::read_to_string(file) {
        Ok(entry) if desktop::opens_at_login(&entry) => Login::On,
        _ => Login::Off,
    }
}

pub fn set_login(on: bool) -> Result<()> {
    let file = login_file().ok_or(ErrorKind::NotFound)?;
    if !on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    // An AppImage runs from a folder that is gone after it ends, and names its own file here.
    let app = match std::env::var_os("APPIMAGE") {
        Some(image) => image.into(),
        None => std::env::current_exe()?,
    };
    let entry = desktop::login_entry(&app).ok_or(ErrorKind::InvalidInput)?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, entry)
}

pub fn open_login_settings() {}

/// Whether an app can have keys that work in every app. X11 gives them, and Wayland does not.
pub fn has_keys() -> bool {
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    is_set("DISPLAY") && !is_set("WAYLAND_DISPLAY")
}

/// Whether the system tells what the other apps play.
pub fn tells_others() -> bool {
    BUS.is_some()
}

/// Whether another app plays now. Browsers and players tell this, and a call does not.
pub fn others_sound(_: bool) -> bool {
    BUS.as_ref().is_some_and(desktop::plays)
}

/// The keys to hold in a shortcut, for a message.
pub const MODIFIERS: &str = "Control, Alt, and Super";

/// The keys as Linux writes them, such as "Ctrl+Alt+M".
/// `shown` gives the word of a key in the language of the app.
pub fn keys_name(keys: &Shortcut, shown: impl Fn(&str) -> String) -> String {
    let held = [
        (keys.control, "Ctrl"),
        (keys.option, "Alt"),
        (keys.shift, "Shift"),
        (keys.command, "Super"),
    ];
    let held = held.iter().filter(|(on, _)| *on).map(|(_, word)| *word);
    let words = held.chain(key_name(&keys.key)).map(shown);
    words.collect::<Vec<_>>().join("+")
}

/// Whether the system uses these keys itself. On Linux, a desktop refuses them when an app asks.
pub fn system_uses(_: &Shortcut) -> bool {
    false
}

/// Calls back when the system tells the app something, until it is dropped.
/// Without it, the app still notices sleep from its two clocks.
pub struct Watch;

impl Watch {
    /// It calls back on another thread.
    pub fn start(call: impl Fn(Signal) + Send + Sync + 'static) -> Self {
        *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(call));
        unix::follow_end(|| tell(Signal::Quit));
        spawn(|| {
            let signals = BUS.as_ref().map(desktop::tray_signals);
            for signals in signals.and_then(|all| all.ok()).into_iter().flatten() {
                spawn(|| signals.for_each(|_| tell(Signal::Look)));
            }
            // The look can come between the first windows and this call.
            if BUS.is_some() {
                tell(Signal::Look);
            }
            let end = Builder::system()
                .and_then(|bus| bus.method_timeout(ANSWER).build())
                .and_then(|bus| {
                    desktop::follow_sleep(&bus, |sleeps| {
                        tell(if sleeps { Signal::Sleep } else { Signal::Wake });
                    })
                });
            if let Err(e) = end {
                eprintln!("The computer does not tell when it sleeps: {e}");
            }
        });
        Self
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

enum Note {
    Show(String, String),
    Permission(Box<dyn Fn(Permission) + Send>),
}

/// Shows notifications, from a thread of its own.
pub struct Notifier(Sender<Note>);

impl Notifier {
    /// Hands the next alerts to the system. This one lets the app run, so the app posts each itself.
    pub fn plan(&self, _: &[Alert], _: bool) -> bool {
        false
    }

    /// Takes back the alerts that the system has.
    pub fn forget(&self) {}

    /// Takes the sound from the next alert, because the app makes it. It is false when the app cannot do that.
    pub fn quiet_next(&self) -> bool {
        false
    }

    /// Calls back when a person clicks a notification, on another thread.
    pub fn start(click: impl Fn() + Send + Sync + 'static) -> Self {
        let (notes, all) = channel();
        spawn(move || {
            let last = Arc::new(AtomicU32::new(0));
            if let Some(bus) = &*BUS {
                let (bus, last) = (bus.clone(), last.clone());
                spawn(move || {
                    if let Err(e) = desktop::follow_clicks(&bus, &last, click) {
                        eprintln!("A click on a notification does nothing: {e}");
                    }
                });
            }
            for note in all {
                match (note, &*BUS) {
                    (Note::Show(title, text), Some(bus)) => {
                        if let Err(e) = desktop::post(bus, &last, &title, &text) {
                            eprintln!("The notification does not show: {e}");
                        }
                    }
                    (Note::Show(..), None) => {}
                    // A desktop asks no person. It shows the notifications, or has none.
                    (Note::Permission(tell), bus) => tell(match bus {
                        Some(bus) if desktop::shows_notes(bus) => Permission::Allowed,
                        _ => Permission::Missing,
                    }),
                }
            }
        });
        Self(notes)
    }

    pub fn permission(&self, tell: impl Fn(Permission) + Send + 'static) {
        let _ = self.0.send(Note::Permission(Box::new(tell)));
    }

    pub fn ask(&self, tell: impl Fn(Permission) + Send + 'static) {
        self.permission(tell);
    }

    pub fn post(&self, title: &str, text: &str, _: bool, _: bool) {
        let _ = self.0.send(Note::Show(title.into(), text.into()));
    }
}
