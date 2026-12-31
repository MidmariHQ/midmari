//! One file for each system. Each file offers the same names, and says what its system supports.

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
#[cfg_attr(
    any(target_os = "macos", target_os = "ios"),
    path = "calendar_apple.rs"
)]
#[cfg_attr(
    any(target_os = "linux", target_os = "windows"),
    path = "calendar_none.rs"
)]
#[cfg(not(target_os = "android"))]
mod calendar;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod computer;
#[cfg_attr(any(target_os = "android", target_os = "ios"), path = "keys_none.rs")]
mod keys;
#[cfg(any(target_os = "ios", test))]
mod lasting;
#[cfg(any(target_os = "linux", all(test, unix)))]
mod linux_desktop;
#[cfg_attr(target_os = "macos", path = "macos_others.rs")]
#[cfg_attr(target_os = "windows", path = "windows_others.rs")]
mod others;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod phone;
#[cfg(not(target_os = "android"))]
#[cfg_attr(target_os = "ios", path = "picker_ios.rs")]
mod picker;
#[cfg(not(target_os = "android"))]
#[cfg_attr(target_os = "ios", path = "store_ios.rs")]
mod store;
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "android", path = "android/mod.rs")]
#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(target_os = "windows", path = "windows.rs")]
mod system;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod unix;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use computer::{
    HAS_DESKTOP, HAS_DOWNLOADS, HIDES_WINDOW, LASTS_ON_SCREEN, MOST_ALERTS, OPENS_ITSELF,
    SOUND_KEEPS_ALIVE, StayAlive, before_sound, give, leave_screen, zone,
};
#[cfg(target_os = "windows")]
pub use system::{color_title, place_window, steady};
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use unix::{color_title, place_window, steady};

use midmari_core::routine::Kind;

#[cfg(not(target_os = "android"))]
pub use calendar::{HAS_CALENDAR, SystemCalendar};
pub use keys::Keys;
pub use others::Others;
#[cfg(not(target_os = "android"))]
pub use picker::pick;
#[cfg(not(target_os = "android"))]
pub use store::Stored;
#[cfg(target_os = "ios")]
pub use system::turned;
pub use system::{
    Awake, HAS_MENU, MODIFIERS, Notifier, RUNS_ASLEEP, TURN_ON_BLUETOOTH, Watch, ask_for_bluetooth,
    asks_for_less_motion, bluetooth, bluetooth_is_on, data_folder, downloads_folder, has_keys,
    is_dark, is_on_battery, is_only, keeps_awake, keys_name, language, login,
    open_bluetooth_settings, open_calendar_settings, open_login_settings,
    open_notification_settings, open_page, set_login, settings_folder, stays_in_tray, system_uses,
    tells_others, to_front, to_tray, turn_on_bluetooth,
};
#[cfg(target_os = "android")]
pub use system::{HAS_CALENDAR, Stored, SystemCalendar, begin, hear, pick, trusted};
#[cfg(any(target_os = "android", target_os = "ios"))]
pub use system::{
    HAS_DESKTOP, HAS_DOWNLOADS, HIDES_WINDOW, LASTS_ON_SCREEN, MOST_ALERTS, OPENS_ITSELF,
    SOUND_KEEPS_ALIVE, StayAlive, before_sound, color_title, give, leave_screen, place_window,
    steady, zone,
};

/// Leaves the check of a certificate to the system.
#[cfg(not(target_os = "android"))]
pub fn trusted() -> ureq::tls::RootCerts {
    ureq::tls::RootCerts::PlatformVerifier
}

/// What the system tells the app.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Signal {
    /// The computer is about to sleep. It waits for the call that says this.
    Sleep,
    Wake,
    /// The app came to the front, such as after a click on its icon.
    Front,
    /// Another app covers the screen, or the screen is off. Only a phone tells this.
    Away,
    /// A button of the lasting notification. Only a phone tells this.
    Press(Press),
    /// The look of the system changed, or what it offers.
    Look,
    /// The app is about to end. On macOS, it ends as soon as the call that says this comes back.
    Quit,
}

/// The buttons of the lasting notification. A late press does not do the opposite, so pausing and going on are two.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Pause,
    Go,
    Skip,
    Stop,
}

/// What a person gets to see at a change, some seconds from now.
#[derive(Clone, PartialEq, Debug)]
pub struct Alert {
    pub after: f64,
    pub title: String,
    pub text: String,
    /// The step from then on, or nothing at the end.
    pub live: Option<Live>,
}

/// The round of a session, in words and as a row of dots.
#[derive(Clone, PartialEq, Debug)]
pub struct Round {
    pub text: String,
    pub now: usize,
    /// One for each round, or none when there are too many to see.
    pub dots: usize,
}

/// Where a session is, for a notification that stays while the app is not on the screen.
#[derive(Clone, PartialEq, Debug)]
pub struct Live {
    pub routine: String,
    pub title: String,
    /// The round, and what comes next or why the time stands still.
    pub text: String,
    /// The same without the round, for a place that shows the round by itself.
    pub beside: String,
    /// Nothing in a session of one round.
    pub round: Option<Round>,
    /// The seconds of the round before this step. When the time stands still, also the ones of this step.
    pub done: f64,
    /// The seconds of the round at the end of this step. While the time runs, the system moves the bar up to here.
    pub until: f64,
    /// The seconds until the end of the step, or nothing when the time stands still.
    pub left: Option<f64>,
    /// Whether the first button pauses. If not, it goes on.
    pub runs: bool,
    /// The word on the first button. Without one, there are no buttons.
    pub button: String,
    /// The seconds and the kind of each step of the round.
    pub bar: Vec<(f64, Kind)>,
}

/// Whether the system opens the app when a person logs in. The system keeps this, not the app.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Login {
    On,
    Off,
    /// The person has to allow it in the settings of the system.
    Waits,
    /// This system, or this way to start the app, does not offer it.
    Missing,
}

/// Whether the system lets the app do something, such as show notifications or use Bluetooth.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Permission {
    Allowed,
    Refused,
    NotAsked,
    /// This system, or this way to start the app, does not offer it.
    Missing,
}
