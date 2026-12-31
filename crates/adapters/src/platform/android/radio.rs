//! Whether the person lets the app use Bluetooth, and whether it is on.

use super::java::{self, Result};
use super::question::Question;
use super::{Permission, activity};
use android_activity::AndroidApp;
use jni::objects::{JObject, JString};
use jni::{Env, jni_sig, jni_str};

/// The first Android that asks for Bluetooth itself. An older one asks for the location, because a search can tell it.
const ASKS_FOR_BLUETOOTH: i32 = 31;

static QUESTION: Question = Question::new();

/// Makes the Bluetooth library ready.
pub fn begin(app: &AndroidApp) {
    let ready = java::with_activity(app, |env, _| Ok(btleplug::platform::init(env)));
    if let Ok(Err(e)) = ready.map_err(|e| eprintln!("Bluetooth did not start: {e}")) {
        eprintln!("Bluetooth did not start: {e}");
    }
}

/// The app is in front again, so the person answered a question that was open.
pub fn back_in_front() {
    QUESTION.back_in_front();
}

fn permissions() -> &'static [&'static str] {
    if AndroidApp::sdk_version() >= ASKS_FOR_BLUETOOTH {
        &[
            "android.permission.BLUETOOTH_SCAN",
            "android.permission.BLUETOOTH_CONNECT",
        ]
    } else {
        &["android.permission.ACCESS_FINE_LOCATION"]
    }
}

pub fn permission() -> Permission {
    QUESTION.permission(permissions())
}

pub fn ask() {
    QUESTION.ask(permissions());
}

/// Whether Bluetooth is on. A phone without Bluetooth gives no answer.
pub fn is_on() -> Option<bool> {
    let read = java::with_activity(&activity()?, |env, activity| {
        let Some(adapter) = adapter(env, activity)? else {
            return Ok(None);
        };
        let on = env.call_method(&adapter, jni_str!("isEnabled"), jni_sig!("()Z"), &[])?;
        on.z().map(Some)
    });
    read.unwrap_or_else(|e| {
        eprintln!("Android does not say whether Bluetooth is on: {e}");
        None
    })
}

fn adapter<'a>(env: &mut Env<'a>, activity: &JObject) -> Result<Option<JObject<'a>>> {
    let name = JString::from_str(env, "bluetooth")?;
    let manager = env.call_method(
        activity,
        jni_str!("getSystemService"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[(&name).into()],
    )?;
    let manager = manager.l()?;
    if manager.is_null() {
        return Ok(None);
    }
    let adapter = env.call_method(
        &manager,
        jni_str!("getAdapter"),
        jni_sig!("()Landroid/bluetooth/BluetoothAdapter;"),
        &[],
    )?;
    let adapter = adapter.l()?;
    Ok((!adapter.is_null()).then_some(adapter))
}

/// Android asks the person whether to switch Bluetooth on.
pub fn turn_on() {
    if let Some(app) = activity() {
        java::open(
            &app,
            "android.bluetooth.adapter.action.REQUEST_ENABLE",
            false,
        );
    }
}

pub fn open_settings() {
    if let Some(app) = activity() {
        java::open(&app, "android.settings.APPLICATION_DETAILS_SETTINGS", true);
    }
}
