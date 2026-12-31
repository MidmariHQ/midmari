//! macOS.

use super::apple::{Observers, own_folder};
use super::{Login, Signal, unix};

pub use super::apple::{Notifier, ask_for_bluetooth, bluetooth, bluetooth_is_on, language};
pub use super::others::tells_others;
use midmari_core::shortcut::{Shortcut, key_name};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2_app_kit::{
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSApplicationActivationPolicy,
    NSApplicationDidBecomeActiveNotification, NSApplicationWillTerminateNotification, NSWorkspace,
    NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSArray, NSBundle, NSNotificationCenter};
use objc2_io_kit::{IOPSGetTimeRemainingEstimate, kIOPSTimeRemainingUnlimited};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Arc;

/// Whether the app can keep the screen awake.
pub fn keeps_awake() -> bool {
    true
}

/// Holds the screen awake until it is dropped.
pub struct Awake(Child);

impl Awake {
    /// `-d` stops the sleep of the screen. `-w` ends the tool with this app, also after a crash.
    pub fn start() -> std::io::Result<Self> {
        let app = std::process::id().to_string();
        Command::new("/usr/bin/caffeinate")
            .args(["-d", "-w", &app])
            .spawn()
            .map(Self)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Whether the app goes on in the tray after its window closes.
pub fn stays_in_tray() -> bool {
    true
}

pub fn downloads_folder() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Downloads"))
}

pub fn settings_folder() -> Option<PathBuf> {
    own_folder()
}

pub fn data_folder() -> Option<PathBuf> {
    own_folder()
}

/// Whether this is the only Midmari of the person. macOS brings the running one to the front by itself.
pub fn is_only() -> bool {
    true
}

/// Whether the computer runs on its battery now.
pub fn is_on_battery() -> bool {
    // The time that is left has no limit on a power supply. Below zero it can also be unknown.
    IOPSGetTimeRemainingEstimate() != kIOPSTimeRemainingUnlimited
}

/// Whether the system asks every app to move less.
pub fn asks_for_less_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Whether the system has a dark look.
pub fn is_dark() -> bool {
    let Some(main) = MainThreadMarker::new() else {
        return true;
    };
    // SAFETY: both names come from the system.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let looks = NSArray::from_slice(&[light, dark]);
    NSApplication::sharedApplication(main)
        .effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&looks)
        .is_some_and(|look| &*look == dark)
}

/// Brings the app in front of the others, and back into the Dock.
pub fn to_front() {
    if let Some(main) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(main);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        #[allow(deprecated)] // The new call needs macOS 14, and the app runs on 11.
        app.activateIgnoringOtherApps(true);
    }
}

/// Leaves the Dock, for an app that goes on only in the menu bar.
pub fn to_tray() {
    if let Some(main) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }
}

/// Opens the page of the system settings where a person allows notifications.
pub fn open_notification_settings() {
    open_settings("com.apple.Notifications-Settings.extension");
}

pub fn open_bluetooth_settings() {
    open_settings("com.apple.preference.security?Privacy_Bluetooth");
}

/// The menu of the app is at the top of the screen.
pub const HAS_MENU: bool = true;

/// The app runs without its window, so it posts each alert itself, with its own sound.
pub const PLANS_ALERTS: bool = false;

/// A session pauses while the computer sleeps.
pub const RUNS_ASLEEP: bool = false;

/// The word on the button that helps to switch Bluetooth on. macOS lets no app do it.
pub const TURN_ON_BLUETOOTH: Option<&str> = Some("Open settings");

pub fn turn_on_bluetooth() {
    open_settings("com.apple.BluetoothSettings");
}

pub fn open_calendar_settings() {
    open_settings("com.apple.preference.security?Privacy_Calendars");
}

fn open_settings(page: &str) {
    open_page(&format!("x-apple.systempreferences:{page}"));
}

/// Opens a page in the browser, or in the system settings.
pub fn open_page(url: &str) {
    unix::open_with("/usr/bin/open", url);
}

/// Calls back when the system tells the app something, until it is dropped.
pub struct Watch(#[expect(dead_code)] Observers);

impl Watch {
    /// Call it on the main thread. macOS calls back there too, except when a terminal ends the app.
    pub fn start(call: impl Fn(Signal) + Send + Sync + 'static) -> Self {
        let call = Arc::new(call);
        let end = call.clone();
        unix::follow_end(move || end(Signal::Quit));
        let computer = NSWorkspace::sharedWorkspace().notificationCenter();
        let app = NSNotificationCenter::defaultCenter();
        // SAFETY: the names come from the system, and macOS posts them on the main thread.
        Self(unsafe {
            Observers::start(
                &[
                    (&computer, NSWorkspaceWillSleepNotification, Signal::Sleep),
                    (&computer, NSWorkspaceDidWakeNotification, Signal::Wake),
                    (
                        &app,
                        NSApplicationDidBecomeActiveNotification,
                        Signal::Front,
                    ),
                    // Quit in the menu, the Dock, and a logout end the process without a return to `main`.
                    (&app, NSApplicationWillTerminateNotification, Signal::Quit),
                ],
                &call,
            )
        })
    }
}

/// The service that opens the app at login. macOS has it from version 13, and only for an app in a bundle.
fn login_service() -> Option<Retained<SMAppService>> {
    NSBundle::mainBundle().bundleIdentifier()?;
    AnyClass::get(c"SMAppService")?;
    // SAFETY: the class is there, and the call takes nothing.
    Some(unsafe { SMAppService::mainAppService() })
}

pub fn login() -> Login {
    let Some(service) = login_service() else {
        return Login::Missing;
    };
    // SAFETY: the call takes nothing.
    match unsafe { service.status() } {
        SMAppServiceStatus::Enabled => Login::On,
        SMAppServiceStatus::RequiresApproval => Login::Waits,
        // macOS also says "not found" for an app that it did not register before.
        _ => Login::Off,
    }
}

pub fn set_login(on: bool) -> std::io::Result<()> {
    let service = login_service().ok_or(std::io::ErrorKind::Unsupported)?;
    // SAFETY: the calls take nothing.
    let done = unsafe {
        if on {
            service.registerAndReturnError()
        } else {
            service.unregisterAndReturnError()
        }
    };
    done.map_err(|e| std::io::Error::other(e.localizedDescription().to_string()))
}

pub fn open_login_settings() {
    if login_service().is_some() {
        // SAFETY: the class is there, and the call takes nothing.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}

/// Whether an app can have keys that work in every app.
pub fn has_keys() -> bool {
    true
}

/// The keys to hold in a shortcut, for a message.
pub const MODIFIERS: &str = "Control, Option, and Command";

/// The keys as macOS writes them, such as "⌃⌥M".
/// `shown` gives the word of a key in the language of the app.
pub fn keys_name(keys: &Shortcut, shown: impl Fn(&str) -> String) -> String {
    let held = [
        (keys.control, '⌃'),
        (keys.option, '⌥'),
        (keys.shift, '⇧'),
        (keys.command, '⌘'),
    ];
    let held = held.iter().filter(|(on, _)| *on).map(|(_, sign)| *sign);
    held.collect::<String>() + &shown(key_name(&keys.key).unwrap_or_default())
}

/// Whether macOS uses these keys itself. It gives them to an app too, and then both act.
pub fn system_uses(keys: &Shortcut) -> bool {
    let Shortcut {
        control,
        option,
        command,
        ..
    } = *keys;
    match keys.key.as_str() {
        // The next language, the signs and emoji, and the search of the Finder.
        "Space" => !(control && option && command),
        // Locks the screen, or logs out.
        "KeyQ" => command,
        // Hides the Dock, and opens the dictionary.
        "KeyD" => command,
        // Fills the screen with a window, and hides the other apps.
        "KeyF" => control && command,
        "KeyH" => option && command,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_reads_as_macos_writes_it() {
        let keys: Shortcut = "control+option+shift+command+KeyM"
            .parse()
            .expect("a shortcut");
        assert_eq!(keys_name(&keys, str::to_owned), "⌃⌥⇧⌘M");
        assert!(!system_uses(&keys));
        let language = "control+option+Space".parse().expect("a shortcut");
        assert!(system_uses(&language));
    }

    #[test]
    fn a_test_is_no_app_that_opens_at_login() {
        assert_eq!(login(), Login::Missing);
        assert!(set_login(true).is_err());
    }
}
