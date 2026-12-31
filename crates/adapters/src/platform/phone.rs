//! What Android and iOS answer in the same way. Each has a file of its own for the rest.

use super::{Login, Press};
use midmari_core::shortcut::Shortcut;
use std::io::{ErrorKind, Result};

/// A phone has no login that opens apps, no shortcut for every app, and is always on its battery.
pub const HAS_DESKTOP: bool = false;

/// The settings hold every choice, and the menu would stand under the clock of the phone.
pub const HAS_MENU: bool = false;

/// A session goes on while the phone sleeps.
pub const RUNS_ASLEEP: bool = true;

/// A phone opens a window only when a person asks for it.
pub const OPENS_ITSELF: bool = false;

/// The word on the button that helps to switch Bluetooth on.
pub const TURN_ON_BLUETOOTH: Option<&str> = Some("Turn on");

pub const MODIFIERS: &str = "";

pub fn keeps_awake() -> bool {
    true
}

/// The switch for the battery is about a laptop, so a phone does not ask.
pub fn is_on_battery() -> bool {
    false
}

/// A phone runs one Midmari at a time.
pub fn is_only() -> bool {
    true
}

/// The system decides which app is in front.
pub fn to_front() {}

/// The app fills the screen.
pub fn place_window() {}

/// A window on a phone has no title bar.
pub fn color_title(_: bool) {}

/// A phone has no tray.
pub fn to_tray() {}

pub fn stays_in_tray() -> bool {
    false
}

/// A phone has no login.
pub fn login() -> Login {
    Login::Missing
}

pub fn set_login(_: bool) -> Result<()> {
    Err(ErrorKind::Unsupported.into())
}

pub fn open_login_settings() {}

pub fn has_keys() -> bool {
    false
}

pub fn keys_name(_: &Shortcut, _: impl Fn(&str) -> String) -> String {
    String::new()
}

pub fn system_uses(_: &Shortcut) -> bool {
    false
}

/// The button of the lasting notification with this number. The Java and the Swift part count them in the same way.
pub fn press(button: i32) -> Option<Press> {
    [Press::Pause, Press::Go, Press::Skip, Press::Stop]
        .get(usize::try_from(button).ok()?)
        .copied()
}
