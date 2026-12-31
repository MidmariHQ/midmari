//! The screens of Midmari, and the code that connects them to the rules and to the system.

mod away;
mod calendars;
mod chooser;
mod clock;
mod connect;
mod connection;
mod controller;
mod data;
mod day;
mod editor;
mod general;
mod keeper;
mod pictures;
mod scenes;
mod settings;
mod show;
mod slack;
mod sounds;
mod stats;
mod tasks;
mod tray;
mod treadmill;
mod treadmills;
mod view_model;
mod welcome;
#[cfg_attr(target_os = "android", path = "window_android.rs")]
#[cfg_attr(target_os = "ios", path = "window_ios.rs")]
mod window;
mod words;

slint::include_modules!();

pub use controller::{Controller, Outside};

/// Android starts the app here, once for each activity.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    use midmari_adapters::platform;
    platform::begin(app.clone());
    let ended = slint::android::init_with_event_listener(app, platform::hear)
        .map_err(slint::PlatformError::SetPlatformError)
        .and_then(|()| Controller::new(Outside::real())?.run());
    if let Err(e) = ended {
        eprintln!("Midmari does not start: {e}");
    }
}

/// The Swift part of the iPhone app starts Midmari here. iOS ends the process, so this comes back only after a failure.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
extern "C" fn midmari_main() {
    if let Err(e) = Controller::new(Outside::real()).and_then(|app| app.run()) {
        eprintln!("Midmari does not start: {e}");
    }
}

/// The first moment of a day, in seconds since 1970, for the checks.
pub fn midnight(day: i32) -> i64 {
    clock::bounds(day).0
}

/// The style of the menus that Slint draws, chosen when the app is built.
pub const MENU_STYLE: &str = env!("CONTROL_STYLE");
