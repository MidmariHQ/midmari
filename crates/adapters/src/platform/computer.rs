//! What every computer answers in the same way.

use super::{Alert, Live};
use jiff::tz::TimeZone;
use std::path::Path;

/// The settings offer what belongs to a computer: opening at login, a shortcut for every app, and saving the battery.
pub const HAS_DESKTOP: bool = true;

/// A computer has a folder for downloads.
pub const HAS_DOWNLOADS: bool = true;

/// The file is already where a person finds it.
pub fn give(_: &Path) -> std::io::Result<()> {
    Ok(())
}

/// The time zone of the person.
pub fn zone() -> TimeZone {
    TimeZone::system()
}

/// Keeps the app alive while a session needs it, until it is dropped. A computer does not stop an app without a window.
pub struct StayAlive;

impl StayAlive {
    pub fn start(_: &Live, _: &[Alert], _: bool) -> Self {
        Self
    }

    pub fn show(&self, _: &Live, _: &[Alert], _: bool) {}

    pub fn is_alive(&self) -> bool {
        true
    }
}

/// The app tells each alert itself, so there is no limit.
pub const MOST_ALERTS: usize = usize::MAX;

/// A computer plays a sound of the app at any time.
pub fn before_sound() {}

/// Whether the app stays alive because it sounds.
pub const SOUND_KEEPS_ALIVE: bool = false;

/// A computer has no lasting notification.
pub const LASTS_ON_SCREEN: bool = false;

/// A window that nobody sees goes away, so nothing draws it.
pub const HIDES_WINDOW: bool = true;

/// A computer has no button that leaves an app.
pub fn leave_screen() {}

/// The app can open its window without a person.
pub const OPENS_ITSELF: bool = true;
