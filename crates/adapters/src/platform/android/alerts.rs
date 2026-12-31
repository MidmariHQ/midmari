//! Notifications. The class `Alerts` of the package shows them, because Android calls it when no Rust runs.

use super::java::{self, Result};
use super::question::Question;
use super::running::step;
use super::{Alert, Permission, activity, steady};
use crate::phrases::phrases;
use android_activity::AndroidApp;
use jni::objects::{JClass, JObject, JString};
use jni::{Env, jni_sig, jni_str};
use serde_json::json;

/// The first Android that asks a person before an app shows notifications.
const ASKS: i32 = 33;

static QUESTION: Question = Question::new();

pub fn back_in_front() {
    QUESTION.back_in_front();
}

/// Runs a call with the class `Alerts` and the activity. A failure goes to the log.
fn with_alerts<T>(call: impl FnOnce(&mut Env, &JClass, &JObject) -> Result<T>) -> Option<T> {
    let done = java::with_activity(&activity()?, |env, activity| {
        let alerts = env.load_class(jni_str!("com.midmari.app.Alerts"))?;
        call(env, &alerts, activity)
    });
    done.map_err(|e| eprintln!("Android refused a notification: {e}"))
        .ok()
}

fn permission() -> Permission {
    let names: &[&str] = if AndroidApp::sdk_version() >= ASKS {
        &["android.permission.POST_NOTIFICATIONS"]
    } else {
        &[]
    };
    match QUESTION.permission(names) {
        // A person can also block them without a question.
        Permission::Allowed => {
            let shows = with_alerts(|env, alerts, activity| {
                let shows = env.call_static_method(
                    alerts,
                    jni_str!("allowed"),
                    jni_sig!("(Landroid/content/Context;)Z"),
                    &[activity.into()],
                )?;
                shows.z()
            });
            match shows {
                Some(true) => Permission::Allowed,
                Some(false) => Permission::Refused,
                None => Permission::Missing,
            }
        }
        other => other,
    }
}

pub fn open_settings() {
    with_alerts(|env, alerts, activity| {
        env.call_static_method(
            alerts,
            jni_str!("openSettings"),
            jni_sig!("(Landroid/content/Context;)V"),
            &[activity.into()],
        )?
        .v()
    });
}

pub struct Notifier;

impl Notifier {
    /// A click opens the app by itself. Alerts of an app that Android ended are not true any more, because its session is paused.
    pub fn start(_: impl Fn() + Send + Sync + 'static) -> Self {
        Self.forget();
        Self
    }

    pub fn permission(&self, tell: impl Fn(Permission) + Send + 'static) {
        tell(permission());
    }

    /// Asks the person. The app reads the answer when it is in front again.
    pub fn ask(&self, _: impl Fn(Permission) + Send + 'static) {
        QUESTION.ask(&["android.permission.POST_NOTIFICATIONS"]);
    }

    /// Shows a notification now, in the place of the one before. With `sound`, Android plays its sound. A `brief` one goes by
    /// itself.
    pub fn post(&self, title: &str, text: &str, sound: bool, brief: bool) {
        with_alerts(|env, alerts, activity| {
            let (title, text, channel) = (
                JString::from_str(env, title)?,
                JString::from_str(env, text)?,
                JString::from_str(env, channel(sound))?,
            );
            env.call_static_method(
                alerts,
                jni_str!("show"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;ZZLjava/lang/String;)V"),
                &[
                    activity.into(),
                    (&title).into(),
                    (&text).into(),
                    sound.into(),
                    brief.into(),
                    (&channel).into(),
                ],
            )?
            .v()
        });
    }

    /// Hands the next alerts to Android, because the app sleeps with the phone. With `sound`, Android also plays its sound.
    pub fn plan(&self, alerts: &[Alert], sound: bool) -> bool {
        let now = steady();
        let list: Vec<_> = alerts
            .iter()
            .map(|a| {
                let at = ((now + a.after) * 1000.0) as i64;
                (at, &a.title, &a.text, a.live.as_ref().map(step))
            })
            .collect();
        let list = json!(list).to_string();
        let planned = with_alerts(|env, alerts, activity| {
            let list = JString::from_str(env, list)?;
            let channel = JString::from_str(env, channel(sound))?;
            env.call_static_method(
                alerts,
                jni_str!("plan"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;ZLjava/lang/String;)V"),
                &[
                    activity.into(),
                    (&list).into(),
                    sound.into(),
                    (&channel).into(),
                ],
            )?
            .v()
        });
        planned.is_some()
    }

    /// Takes the sound from the next alert, because the app makes it. It is false when the app cannot do that.
    pub fn quiet_next(&self) -> bool {
        false
    }

    /// Takes back the alerts that Android has.
    pub fn forget(&self) {
        with_alerts(|env, alerts, activity| {
            env.call_static_method(
                alerts,
                jni_str!("forget"),
                jni_sig!("(Landroid/content/Context;)V"),
                &[activity.into()],
            )?
            .v()
        });
    }
}

/// The name of the channel for the alerts, in the settings of Android.
fn channel(sound: bool) -> String {
    let words = phrases();
    if sound {
        words.changes.clone()
    } else {
        words.changes_silent.clone()
    }
}
