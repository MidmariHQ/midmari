//! iOS. The system can stop the app soon after it leaves the screen, and end it without a word.

use super::apple::{Observers, own_folder};
use super::{Alert, Live, Signal, lasting};
use crate::treadmill::log;

pub use super::apple::{Notifier, ask_for_bluetooth, bluetooth, bluetooth_is_on, language};
pub use super::phone::*;
use block2::RcBlock;
use jiff::tz::TimeZone;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{ClassType, MainThreadMarker, msg_send};
use objc2_avf_audio::{
    AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayback,
};
use objc2_foundation::{NSArray, NSDictionary, NSNotificationCenter, NSString, NSTimeZone, NSURL};
use objc2_ui_kit::{
    UIAccessibilityIsReduceMotionEnabled, UIApplication, UIApplicationDidBecomeActiveNotification,
    UIApplicationDidEnterBackgroundNotification, UIApplicationOpenNotificationSettingsURLString,
    UIApplicationOpenSettingsURLString, UIApplicationWillTerminateNotification,
    UIBackgroundTaskIdentifier, UIBackgroundTaskInvalid, UITraitChangeRegistration,
    UITraitCollection, UITraitEnvironment, UITraitUserInterfaceStyle, UIUserInterfaceStyle,
    UIWindowScene,
};
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString, c_char};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// iOS stops the app off the screen, so it gets the alerts ahead of time and plays their sound.
pub const PLANS_ALERTS: bool = true;

/// iOS keeps this many waiting notifications of one app.
pub const MOST_ALERTS: usize = 64;

/// Slint draws nothing while the app is off the screen, and iOS shows a picture of the window among the open apps.
pub const HIDES_WINDOW: bool = false;

/// iOS lets an app start a Live Activity only while a person looks at the app, and hides it there.
pub const LASTS_ON_SCREEN: bool = true;

/// An iPhone has no Back button.
pub fn leave_screen() {}

/// The seconds on a clock that never jumps. It goes on while the phone sleeps, which `Instant` does not.
pub fn steady() -> f64 {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the system writes the time to `now`, which lives for the call.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &mut now) };
    now.tv_sec as f64 + now.tv_nsec as f64 / 1e9
}

/// The time zone of the person. iOS keeps the files of the zones away from an app, and gives the data of this one.
pub fn zone() -> TimeZone {
    static LAST: Mutex<Option<(String, TimeZone)>> = Mutex::new(None);
    let zone = NSTimeZone::localTimeZone();
    let name = zone.name().to_string();
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, zone)) = last.as_ref().filter(|(known, _)| *known == name) {
        return zone.clone();
    }
    let read = TimeZone::tzif(&name, &zone.data().to_vec()).unwrap_or_else(|e| {
        eprintln!("The time zone does not open: {e}");
        TimeZone::system()
    });
    *last = Some((name, read.clone()));
    read
}

/// The app as iOS knows it. It is not there until the event loop runs, and `sharedApplication` panics then.
fn application() -> Option<Retained<UIApplication>> {
    MainThreadMarker::new()?;
    // SAFETY: the method takes nothing, and gives an object of this class or none.
    unsafe { msg_send![UIApplication::class(), sharedApplication] }
}

fn hold_screen(on: bool) -> bool {
    application()
        .map(|app| app.setIdleTimerDisabled(on))
        .is_some()
}

/// Holds the screen awake while the app is on it, until this is dropped.
pub struct Awake(());

impl Awake {
    /// It fails before the event loop runs. The app asks again when iOS says that it is in front.
    pub fn start() -> Result<Self> {
        if hold_screen(true) {
            Ok(Self(()))
        } else {
            Err(ErrorKind::NotConnected.into())
        }
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        hold_screen(false);
    }
}

// The Swift part of the app. The lasting notification is in `ios/Midmari/Live.swift`.
unsafe extern "C" {
    fn midmari_lasting_show(json: *const c_char);
    fn midmari_lasting_end();
    /// Whether iOS still has the notification, as far as it told the app.
    fn midmari_lasting_is_there() -> bool;
    // In `ios/Midmari/Pages.swift`.
    fn midmari_open_page(url: *const c_char);
}

/// Asks iOS for time after the app leaves the screen, which is about half a minute. A belt that the app stops needs it until
/// it is still. Dropping this gives the time back.
struct MoreTime(Rc<Cell<UIBackgroundTaskIdentifier>>);

impl MoreTime {
    fn start() -> Option<Self> {
        let app = application()?;
        // SAFETY: the name comes from the system.
        let none = unsafe { UIBackgroundTaskInvalid };
        let task = Rc::new(Cell::new(none));
        let over = task.clone();
        // iOS ends an app that keeps the time for longer. It calls this on the main thread.
        let end = RcBlock::new(move || {
            log::note("iOS gives the app no more time");
            end_task(&over);
        });
        task.set(app.beginBackgroundTaskWithExpirationHandler(Some(&end)));
        Some(Self(task))
    }

    fn is_over(&self) -> bool {
        // SAFETY: the name comes from the system.
        self.0.get() == unsafe { UIBackgroundTaskInvalid }
    }
}

impl Drop for MoreTime {
    fn drop(&mut self) {
        end_task(&self.0);
    }
}

fn end_task(task: &Cell<UIBackgroundTaskIdentifier>) {
    // SAFETY: the name comes from the system.
    let none = unsafe { UIBackgroundTaskInvalid };
    let task = task.replace(none);
    if task != none
        && let Some(app) = application()
    {
        app.endBackgroundTask(task);
    }
}

/// Shows the lasting notification, a Live Activity, and holds the time that a belt needs. The notification keeps nothing
/// alive. A moving belt does: iOS wakes the app for each word of the treadmill, which comes twice a second. The app has the
/// background mode for Bluetooth in `ios/project.yml`.
pub struct StayAlive {
    /// A belt needs the app.
    awake: Cell<bool>,
    /// The first half a minute off the screen, also when the treadmill says nothing.
    time: RefCell<Option<MoreTime>>,
    /// What the notification got last.
    shown: RefCell<Option<lasting::State>>,
}

impl StayAlive {
    pub fn start(live: &Live, next: &[Alert], awake: bool) -> Self {
        let shows = Self {
            awake: Cell::new(awake),
            time: RefCell::new(None),
            shown: RefCell::new(None),
        };
        shows.show(live, next, awake);
        shows
    }

    pub fn show(&self, live: &Live, next: &[Alert], awake: bool) {
        self.awake.set(awake);
        let mut time = self.time.borrow_mut();
        if !awake {
            *time = None;
        } else if time.as_ref().is_none_or(MoreTime::is_over) {
            *time = MoreTime::start();
        }
        drop(time);
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0.0, |passed| passed.as_secs_f64());
        let state = lasting::State::new(live, next, now);
        let mut shown = self.shown.borrow_mut();
        // SAFETY: the call takes nothing. The app calls this on the main thread.
        let is_there = unsafe { midmari_lasting_is_there() };
        if is_there && shown.as_ref().is_some_and(|old| old.covers(&state, now)) {
            return;
        }
        if let Ok(json) = CString::new(state.json()) {
            // SAFETY: Swift reads the text during the call. The app calls this on the main thread.
            unsafe { midmari_lasting_show(json.as_ptr()) };
        }
        *shown = Some(state);
    }

    /// iOS does not say whether it keeps the app awake. When it did not, the app sees the gap and stops the belt.
    pub fn is_alive(&self) -> bool {
        self.awake.get()
    }
}

impl Drop for StayAlive {
    fn drop(&mut self) {
        // SAFETY: the call takes nothing. The app drops this on the main thread.
        unsafe { midmari_lasting_end() };
    }
}

/// Lets the app play while the phone is locked or silent, beside the music of another app. Without this, iOS stops the sound
/// at the lock. The app has the background mode for audio in `ios/project.yml`.
pub fn before_sound() {
    // SAFETY: iOS lets any thread set this up, and only the thread of the sounds calls this.
    let ready = unsafe {
        let session = AVAudioSession::sharedInstance();
        AVAudioSessionCategoryPlayback.map_or(Ok(()), |playback| {
            let mix = AVAudioSessionCategoryOptions::MixWithOthers;
            session.setCategory_withOptions_error(playback, mix)?;
            session.setActive_error(true)
        })
    };
    if let Err(error) = ready {
        log::note(&format!(
            "iOS allows no sound: {}",
            error.localizedDescription()
        ));
    }
}

/// iOS stops an app without a sound soon after it leaves the screen.
pub const SOUND_KEEPS_ALIVE: bool = true;

/// Whether the system tells what the other apps play.
pub fn tells_others() -> bool {
    true
}

/// Whether another app plays now. An app that plays beside others, as this one does, does not count.
pub fn others_sound(_: bool) -> bool {
    // SAFETY: the call takes nothing, and iOS lets any thread ask.
    unsafe { AVAudioSession::sharedInstance().secondaryAudioShouldBeSilencedHint() }
}

type Tell = Rc<dyn Fn(Signal)>;

thread_local! {
    /// Who hears the buttons of the lasting notification. They come on the main thread.
    static HEARS: RefCell<Option<Tell>> = const { RefCell::new(None) };
}

/// A button of the lasting notification. Swift calls this on the main thread.
#[unsafe(no_mangle)]
extern "C" fn midmari_press(what: i32) {
    let Some(press) = press(what) else {
        return;
    };
    log::note(&format!("lasting notification: {press:?}"));
    if let Some(tell) = HEARS.with_borrow(Clone::clone) {
        tell(Signal::Press(press));
    }
}

/// A line from Swift for the log.
#[unsafe(no_mangle)]
extern "C" fn midmari_note(text: *const c_char) {
    if !text.is_null() {
        // SAFETY: Swift passes a text that ends with a zero and lives for the call.
        log::note(&unsafe { CStr::from_ptr(text) }.to_string_lossy());
    }
}

pub fn settings_folder() -> Option<PathBuf> {
    own_folder()
}

pub fn data_folder() -> Option<PathBuf> {
    own_folder()
}

/// The app Files shows the folder of Midmari in place of downloads. `ios/project.yml` asks for this.
pub const HAS_DOWNLOADS: bool = false;

/// The file is already where a person finds it.
pub fn give(_: &Path) -> Result<()> {
    Ok(())
}

pub fn downloads_folder() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Documents"))
}

pub fn asks_for_less_motion() -> bool {
    UIAccessibilityIsReduceMotionEnabled()
}

/// The part of the screen that iOS gives to the app. Its look is the one of the phone: a window can have another one.
fn scene() -> Option<Retained<UIWindowScene>> {
    let scenes = application()?.connectedScenes();
    scenes
        .iter()
        .find_map(|scene| scene.downcast::<UIWindowScene>().ok())
}

/// Makes iOS work out the free part of the screen again. A window that iOS showed before its scene was there keeps the edges of an
/// upright phone when a person turns it, until it gets its content again.
pub fn turned() {
    let Some(scene) = scene() else { return };
    for window in scene.windows().iter() {
        if let Some(content) = window.rootViewController() {
            window.setRootViewController(None);
            window.setRootViewController(Some(&content));
        }
    }
}

pub fn is_dark() -> bool {
    // SAFETY: the calls take nothing.
    scene().is_none_or(|scene| unsafe {
        scene.traitCollection().userInterfaceStyle() != UIUserInterfaceStyle::Light
    })
}

/// Tells when the look changes, also while the app is in front. iOS gives the change later than it says that the app is back.
fn follow_look(call: &Arc<impl Fn(Signal) + 'static>) -> bool {
    let Some(scene) = scene() else {
        return false;
    };
    let call = call.clone();
    let changed = RcBlock::new(
        move |_: NonNull<ProtocolObject<dyn UITraitEnvironment>>, _: NonNull<UITraitCollection>| {
            call(Signal::Look);
        },
    );
    let style = NSArray::from_slice(&[UITraitUserInterfaceStyle::class()]);
    // SAFETY: the method takes classes of traits and a block with these two arguments. It calls the block on the main
    // thread, and the scene keeps both.
    let _: Retained<ProtocolObject<dyn UITraitChangeRegistration>> =
        unsafe { msg_send![&*scene, registerForTraitChanges: &*style, withHandler: &*changed] };
    true
}

/// Opens a page of iOS or of the browser.
fn open(url: &NSString) {
    if let (Some(app), Some(url)) = (application(), NSURL::URLWithString(url)) {
        // SAFETY: there are no options, so none has a wrong type.
        unsafe { app.openURL_options_completionHandler(&url, &NSDictionary::new(), None) };
    }
}

pub fn open_notification_settings() {
    // SAFETY: the name comes from the system.
    open(unsafe { UIApplicationOpenNotificationSettingsURLString });
}

/// The page of Midmari in the settings, with the switch for Bluetooth.
pub fn open_bluetooth_settings() {
    // SAFETY: the name comes from the system.
    open(unsafe { UIApplicationOpenSettingsURLString });
}

/// The page of Midmari in the settings, with the switch for the calendars.
pub fn open_calendar_settings() {
    open_bluetooth_settings();
}

/// Opens a page of the web over the app. In a browser of its own, iOS would stop the app, which waits for the answer of the page.
pub fn open_page(url: &str) {
    if let Ok(url) = CString::new(url) {
        // SAFETY: Swift copies the text during the call, and takes the call on any thread.
        unsafe { midmari_open_page(url.as_ptr()) };
    }
}

/// iOS lets no app switch Bluetooth on. It shows a question with a way to its settings.
pub fn turn_on_bluetooth() {
    ask_for_bluetooth();
}

/// Calls back when iOS tells the app something, until it is dropped.
pub struct Watch(#[expect(dead_code)] Observers);

impl Watch {
    /// Call it on the main thread. iOS calls back there too.
    pub fn start(call: impl Fn(Signal) + Send + Sync + 'static) -> Self {
        let app = NSNotificationCenter::defaultCenter();
        let call = Arc::new(call);
        let hears = call.clone();
        HEARS.set(Some(Rc::new(move |signal| hears(signal))));
        let follows = Cell::new(false);
        let told = call.clone();
        let tell = move |signal| {
            if signal == Signal::Look && !follows.get() {
                follows.set(follow_look(&told));
            }
            told(signal);
        };
        // SAFETY: the names come from the system, and iOS posts them on the main thread.
        Self(unsafe {
            Observers::start(
                &[
                    (
                        &app,
                        UIApplicationDidBecomeActiveNotification,
                        Signal::Front,
                    ),
                    // What needs the object of the app is asked again now.
                    (&app, UIApplicationDidBecomeActiveNotification, Signal::Look),
                    (
                        &app,
                        UIApplicationDidEnterBackgroundNotification,
                        Signal::Away,
                    ),
                    (&app, UIApplicationWillTerminateNotification, Signal::Quit),
                ],
                &Arc::new(tell),
            )
        })
    }
}
