//! Android. The activity is the one screen of the app, and Android can take it away at any time.

mod alerts;
mod calendar;
mod java;
mod pages;
mod question;
mod radio;
mod running;
mod store;
mod trust;

use super::{Alert, Live, Permission, Signal};
use android_activity::{AndroidApp, MainEvent, PollEvent, WindowManagerFlags};
use jiff::tz::TimeZone;
use jni::{jni_sig, jni_str};
use ndk::configuration::UiModeNight;
use std::io::{ErrorKind, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

pub use super::phone::*;

/// The activity that runs now. Android can end it and start another one in the same process.
static ACTIVITY: Mutex<Option<AndroidApp>> = Mutex::new(None);

type Listener = Arc<dyn Fn(Signal) + Send + Sync>;

/// The app, for what Android tells it.
static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

/// Takes the activity. Call it before everything else.
pub fn begin(app: AndroidApp) {
    // The activity is a class of Android, so its loader finds nothing of the app.
    if let Err(e) = java::with_activity(&app, java::see_the_app) {
        eprintln!("The Java part of the app is not there: {e}");
    }
    radio::begin(&app);
    *ACTIVITY.lock().unwrap_or_else(PoisonError::into_inner) = Some(app);
    running::listen();
    pages::listen();
}

fn activity() -> Option<AndroidApp> {
    let activity = ACTIVITY.lock().unwrap_or_else(PoisonError::into_inner);
    activity.clone()
}

/// Goes behind the other apps, as the Home button does, so a session goes on.
pub fn leave_screen() {
    let Some(app) = activity() else {
        return;
    };
    java::on_screen(&app, |env, activity| {
        let moved = env.call_method(
            activity,
            jni_str!("moveTaskToBack"),
            jni_sig!("(Z)Z"),
            &[true.into()],
        )?;
        moved.z().map(drop)
    });
}

/// Passes on what Android tells the activity.
pub fn hear(event: &PollEvent<'_>) {
    if let PollEvent::Main(MainEvent::Resume { .. }) = event {
        radio::back_in_front();
        alerts::back_in_front();
        calendar::back_in_front();
    }
    let signal = match event {
        PollEvent::Main(MainEvent::Resume { .. }) => Signal::Front,
        PollEvent::Main(MainEvent::Stop) => Signal::Away,
        PollEvent::Main(MainEvent::ConfigChanged { .. }) => Signal::Look,
        _ => return,
    };
    tell(signal);
}

fn tell(signal: Signal) {
    let listener = LISTENER.lock().unwrap_or_else(PoisonError::into_inner);
    // The call can take a while, and must not keep the others out.
    let call = listener.clone();
    drop(listener);
    if let Some(call) = call {
        call(signal);
    }
}

/// The seconds on a clock that never jumps. It goes on while the phone sleeps.
pub fn steady() -> f64 {
    /// The last answer, for the moment without an activity.
    static LAST: AtomicI64 = AtomicI64::new(0);
    let read = activity().and_then(|app| {
        java::with_activity(&app, |env, _| {
            let clock = jni_str!("android/os/SystemClock");
            let now =
                env.call_static_method(clock, jni_str!("elapsedRealtime"), jni_sig!("()J"), &[])?;
            now.j()
        })
        .map_err(|e| eprintln!("Android does not tell the time: {e}"))
        .ok()
    });
    if let Some(now) = read {
        LAST.fetch_max(now, Ordering::Relaxed);
    }
    LAST.load(Ordering::Relaxed) as f64 / 1000.0
}

/// The time zone of the person.
pub fn zone() -> TimeZone {
    TimeZone::system()
}

/// Holds the screen awake while the app is on it, until this is dropped.
pub struct Awake(AndroidApp);

impl Awake {
    pub fn start() -> Result<Self> {
        let app = activity().ok_or(ErrorKind::NotConnected)?;
        app.set_window_flags(
            WindowManagerFlags::KEEP_SCREEN_ON,
            WindowManagerFlags::empty(),
        );
        Ok(Self(app))
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.0.set_window_flags(
            WindowManagerFlags::empty(),
            WindowManagerFlags::KEEP_SCREEN_ON,
        );
    }
}

/// The folder that only this app can read. Android deletes it with the app.
fn folder() -> Option<PathBuf> {
    activity()?.internal_data_path()
}

pub fn settings_folder() -> Option<PathBuf> {
    folder()
}

pub fn data_folder() -> Option<PathBuf> {
    folder()
}

pub const HAS_DOWNLOADS: bool = true;

/// A folder of the app, where `give` takes the file from. An older Android keeps it there.
pub fn downloads_folder() -> Option<PathBuf> {
    activity()?.external_data_path()
}

pub fn asks_for_less_motion() -> bool {
    false
}

/// Android can give the app a language of its own, and tells it here.
pub fn language() -> String {
    let language = activity().and_then(|app| app.config().language());
    language.unwrap_or_default()
}

pub fn is_dark() -> bool {
    activity().is_none_or(|app| app.config().ui_mode_night() != UiModeNight::No)
}

pub use running::StayAlive;

/// `Alerts` asks Android for one at a time, so there is no limit.
pub const MOST_ALERTS: usize = usize::MAX;

/// The app itself shows the session while it is on the screen.
pub const LASTS_ON_SCREEN: bool = false;

/// Android plays a sound of the app at any time.
pub fn before_sound() {}

/// Whether the app stays alive because it sounds.
pub const SOUND_KEEPS_ALIVE: bool = false;

/// Whether the system tells what the other apps play.
pub fn tells_others() -> bool {
    true
}

/// Whether another app plays now, or the person is in a call. With `speakers`, those of this app are open and count too.
pub fn others_sound(speakers: bool) -> bool {
    let Some(app) = activity() else { return false };
    let name = jni_str!("com.midmari.app.Speakers");
    let others = java::with_class(&app, name, |env, class, activity| {
        let signature = jni_sig!("(Landroid/content/Context;Z)Z");
        let args = &[activity.into(), speakers.into()];
        env.call_static_method(class, jni_str!("others"), signature, args)?
            .z()
    });
    others
        .map_err(|e| eprintln!("Android does not tell what plays: {e}"))
        .unwrap_or_default()
}

/// A window that nobody sees goes away, so nothing draws it.
pub const HIDES_WINDOW: bool = true;

pub use alerts::{Notifier, open_settings as open_notification_settings};

pub use radio::{
    ask as ask_for_bluetooth, is_on as bluetooth_is_on, open_settings as open_bluetooth_settings,
    permission as bluetooth, turn_on as turn_on_bluetooth,
};

/// The page of Midmari in the settings, with the switch for the calendars.
pub fn open_calendar_settings() {
    open_bluetooth_settings();
}

pub use calendar::{HAS_CALENDAR, SystemCalendar};
pub use pages::{give, open_page, pick};
pub use store::Stored;
pub use trust::trusted;

/// Calls back when Android tells the app something, until it is dropped.
pub struct Watch;

impl Watch {
    /// It calls back on the thread of the windows.
    pub fn start(call: impl Fn(Signal) + Send + Sync + 'static) -> Self {
        *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(call));
        Self
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        *LISTENER.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}
