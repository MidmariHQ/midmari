//! What macOS and iOS share.

use super::system::PLANS_ALERTS;
use super::{Alert, Permission, Signal};
use crate::treadmill::log;
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_core_bluetooth::{CBCentralManager, CBManager, CBManagerAuthorization};
use objc2_foundation::{
    NSArray, NSBundle, NSError, NSLocale, NSNotification, NSNotificationCenter, NSNotificationName,
    NSString,
};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNNotificationTrigger,
    UNTimeIntervalNotificationTrigger, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// The first language that a person picked in the system, such as "ar-EG".
pub fn language() -> String {
    let first = NSLocale::preferredLanguages().firstObject();
    first.map(|l| l.to_string()).unwrap_or_default()
}

/// The folder for the files of the app. On iOS, only the app can read it.
pub fn own_folder() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Library/Application Support/Midmari"))
}

/// Whether the person lets the app use Bluetooth.
pub fn bluetooth() -> Permission {
    // SAFETY: the call takes nothing.
    match unsafe { CBManager::authorization_class() } {
        CBManagerAuthorization::NotDetermined => Permission::NotAsked,
        CBManagerAuthorization::AllowedAlways => Permission::Allowed,
        _ => Permission::Refused,
    }
}

/// Whether Bluetooth is on. The Bluetooth library says it on these systems, so there is no answer here.
pub fn bluetooth_is_on() -> Option<bool> {
    None
}

thread_local! {
    static ASKS: RefCell<Option<Retained<CBCentralManager>>> = const { RefCell::new(None) };
}

/// The system asks the person when the app makes a manager without the permission. iOS also asks when Bluetooth is off.
/// The question stays while the manager is there.
pub fn ask_for_bluetooth() {
    // SAFETY: the call takes nothing. The manager stays on the thread that made it.
    ASKS.set(Some(unsafe { CBCentralManager::new() }));
}

type Observer = Retained<ProtocolObject<dyn NSObjectProtocol>>;

/// Passes on notifications of the system as signals, until it is dropped.
pub struct Observers(Vec<(Retained<NSNotificationCenter>, Observer)>);

impl Observers {
    /// # Safety
    ///
    /// The names are the ones of the system, and it posts them on the thread that calls this.
    pub unsafe fn start(
        signals: &[(&Retained<NSNotificationCenter>, &NSNotificationName, Signal)],
        call: &Arc<impl Fn(Signal) + 'static>,
    ) -> Self {
        let follow = |&(center, name, signal): &(&Retained<NSNotificationCenter>, _, _)| {
            let call = call.clone();
            let block = RcBlock::new(move |_: NonNull<NSNotification>| call(signal));
            // SAFETY: no object is passed, and the block runs on the thread where it was made.
            let observer = unsafe {
                center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
            };
            (center.clone(), observer)
        };
        Self(signals.iter().map(follow).collect())
    }
}

impl Drop for Observers {
    fn drop(&mut self) {
        for (center, observer) in &self.0 {
            // SAFETY: the observer came from this center.
            unsafe { center.removeObserver(observer.as_ref()) };
        }
    }
}

struct Click(Box<dyn Fn() + Send + Sync>);

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no Drop.
    #[unsafe(super(NSObject))]
    #[ivars = Click]
    struct Delegate;

    // SAFETY: the protocol has no rules of its own.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the names and the types of the methods match the protocol.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        // Without this, the system hides a notification while the app is in front, also when its window is closed.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            answer: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            answer.call((UNNotificationPresentationOptions::Banner,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            (self.ivars().0)();
            done.call(());
        }
    }
);

/// Shows notifications. The system gives them only to an app that runs from its bundle.
pub struct Notifier {
    system: Option<(Retained<UNUserNotificationCenter>, Retained<Delegate>)>,
    planned: RefCell<Vec<Planned>>,
}

/// An alert that the system has, with its time in seconds since 1970.
struct Planned {
    at: f64,
    title: String,
    text: String,
}

impl Planned {
    /// Hands it to the system, in the place of the same one before.
    fn send(&self, center: &UNUserNotificationCenter, sound: bool) {
        // iOS takes no wait of nothing.
        let after = (self.at - now()).max(0.1);
        let when = UNTimeIntervalNotificationTrigger::triggerWithTimeInterval_repeats(after, false);
        let id = format!("{:.3}", self.at);
        send(center, &id, &self.title, &self.text, sound, Some(&when));
    }
}

impl Notifier {
    /// Hands the next alerts to the system, in the place of the ones before. It is false when the app posts each itself.
    pub fn plan(&self, alerts: &[Alert], sound: bool) -> bool {
        let Some((center, _)) = self.system.as_ref().filter(|_| PLANS_ALERTS) else {
            return false;
        };
        center.removeAllPendingNotificationRequests();
        let first = alerts.first().map_or(0.0, |alert| alert.after);
        log::note(&format!(
            "{} alerts planned, the first in {first:.0} s",
            alerts.len()
        ));
        let now = now();
        let planned = alerts.iter().map(|alert| Planned {
            at: now + alert.after,
            title: alert.title.clone(),
            text: alert.text.clone(),
        });
        let planned: Vec<_> = planned.collect();
        for alert in &planned {
            alert.send(center, sound);
        }
        self.planned.replace(planned);
        true
    }

    /// Takes the sound from the next alert, because the app makes it. It is false when the app cannot do that.
    pub fn quiet_next(&self) -> bool {
        let Some((center, _)) = self.system.as_ref().filter(|_| PLANS_ALERTS) else {
            return false;
        };
        let now = now();
        let planned = self.planned.borrow();
        let next = planned.iter().find(|alert| alert.at > now);
        if let Some(alert) = next {
            alert.send(center, false);
            log::note("the app makes the sound of the next alert");
        }
        next.is_some()
    }

    /// Takes back the alerts that the system has, and the ones that it showed.
    pub fn forget(&self) {
        let Some((center, _)) = self.system.as_ref().filter(|_| PLANS_ALERTS) else {
            return;
        };
        center.removeAllPendingNotificationRequests();
        let shown = RcBlock::new(|shown: NonNull<NSArray<UNNotification>>| {
            // SAFETY: the system passes a list that lives for this call.
            let shown = unsafe { shown.as_ref() }.to_vec();
            let late = shown.iter().filter_map(|alert| {
                let planned: f64 = alert.request().identifier().to_string().parse().ok()?;
                Some(alert.date().timeIntervalSince1970() - planned)
            });
            if let Some(most) = late.reduce(f64::max) {
                log::note(&format!("{} alerts, {most:.2} s late at most", shown.len()));
            }
            // An alert that is planned after this call stays.
            let ids: Vec<_> = shown
                .iter()
                .map(|alert| alert.request().identifier())
                .collect();
            UNUserNotificationCenter::currentNotificationCenter()
                .removeDeliveredNotificationsWithIdentifiers(&NSArray::from_retained_slice(&ids));
        });
        center.getDeliveredNotificationsWithCompletionHandler(&shown);
    }

    /// Calls back when a person clicks a notification, on any thread.
    pub fn start(click: impl Fn() + Send + Sync + 'static) -> Self {
        // Outside a bundle, the system ends the app when it asks for the center.
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return Self {
                system: None,
                planned: RefCell::default(),
            };
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let object = Delegate::alloc().set_ivars(Click(Box::new(click)));
        // SAFETY: this is the usual start of an NSObject.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(object), init] };
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let notifier = Self {
            system: Some((center, delegate)),
            planned: RefCell::default(),
        };
        // The session of an app that ended is paused, so what it planned is not true any more.
        notifier.forget();
        notifier
    }

    /// Tells whether the system shows the notifications, on any thread.
    pub fn permission(&self, tell: impl Fn(Permission) + Send + 'static) {
        let Some((center, _)) = &self.system else {
            return tell(Permission::Missing);
        };
        let answer = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the system passes settings that live for this call.
            tell(match unsafe { settings.as_ref() }.authorizationStatus() {
                UNAuthorizationStatus::NotDetermined => Permission::NotAsked,
                UNAuthorizationStatus::Denied => Permission::Refused,
                _ => Permission::Allowed,
            });
        });
        center.getNotificationSettingsWithCompletionHandler(&answer);
    }

    /// Asks the person once. After that, the system answers by itself.
    pub fn ask(&self, tell: impl Fn(Permission) + Send + 'static) {
        let Some((center, _)) = &self.system else {
            return tell(Permission::Missing);
        };
        let answer = RcBlock::new(move |allowed: Bool, _: *mut NSError| {
            tell(if allowed.as_bool() {
                Permission::Allowed
            } else {
                Permission::Refused
            });
        });
        let mut wants = UNAuthorizationOptions::Alert;
        if PLANS_ALERTS {
            wants |= UNAuthorizationOptions::Sound;
        }
        center.requestAuthorizationWithOptions_completionHandler(wants, &answer);
    }

    /// Shows a notification now, in the place of the one before. With `sound`, the system plays its sound.
    pub fn post(&self, title: &str, text: &str, sound: bool, _: bool) {
        if let Some((center, _)) = &self.system {
            send(center, "alert", title, text, sound, None);
        }
    }
}

fn send(
    center: &UNUserNotificationCenter,
    id: &str,
    title: &str,
    text: &str,
    sound: bool,
    when: Option<&UNNotificationTrigger>,
) {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(text));
    // The lock screen shows all alerts as one pile.
    content.setThreadIdentifier(&NSString::from_str("session"));
    if sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    let id = NSString::from_str(id);
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, when);
    let added = RcBlock::new(|error: *mut NSError| {
        // SAFETY: the system passes nothing, or an error that lives for this call.
        if let Some(error) = unsafe { error.as_ref() } {
            log::note(&format!(
                "the system refused an alert: {}",
                error.localizedDescription()
            ));
        }
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&added));
}

fn now() -> f64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0.0, |passed| passed.as_secs_f64())
}
