//! The service that keeps the app alive while a session goes on without the screen, and its notification.

use super::{Alert, Live, Signal, activity, java, steady, tell};
use crate::phrases::phrases;
use jni::objects::{JClass, JObject, JString};
use jni::strings::JNIStr;
use jni::sys::jint;
use jni::{Env, EnvUnowned, NativeMethod, jni_sig, jni_str};
use midmari_core::routine::Kind;
use serde_json::{Value, json};

/// Android does not stop the app while this lives. It has to start while the app is on the screen, or just after.
pub struct StayAlive;

impl StayAlive {
    /// With `awake`, the processor also stays awake.
    pub fn start(live: &Live, next: &[Alert], awake: bool) -> Self {
        // Dropping one ends the service, so the one that shows the step is the one that stays.
        let alive = Self;
        alive.show(live, next, awake);
        alive
    }

    /// `Alerts` has the next steps, so this shows only one.
    pub fn show(&self, live: &Live, _: &[Alert], awake: bool) {
        let end = live
            .left
            .map_or(0, |left| ((steady() + left) * 1000.0) as i64);
        let step = step(live).to_string();
        with_running(|env, running, activity| {
            let step = JString::from_str(env, step)?;
            env.call_static_method(
                running,
                jni_str!("show"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;JZ)V"),
                &[activity.into(), (&step).into(), end.into(), awake.into()],
            )?
            .v()
        });
    }

    /// Whether Android agreed. The answer comes a moment after the start.
    pub fn is_alive(&self) -> bool {
        let alive = with_running(|env, running, _| {
            env.call_static_method(running, jni_str!("isAlive"), jni_sig!("()Z"), &[])?
                .z()
        });
        alive == Some(true)
    }
}

impl Drop for StayAlive {
    fn drop(&mut self) {
        with_running(|env, running, activity| {
            env.call_static_method(
                running,
                jni_str!("end"),
                jni_sig!("(Landroid/content/Context;)V"),
                &[activity.into()],
            )?
            .v()
        });
    }
}

/// What the class `Lasting` reads.
pub fn step(live: &Live) -> Value {
    let words = phrases();
    let bar = live.bar.iter().map(|&(secs, kind)| {
        let kind = match kind {
            Kind::Prepare => "prepare",
            Kind::Focus => "focus",
            Kind::Rest => "rest",
        };
        // Android refuses a part without a length.
        json!([(secs.round() as i64).max(1), kind])
    });
    json!({
        "routine": live.routine,
        "title": live.title,
        "text": live.text,
        "beside": live.beside,
        "round": live.round.as_ref().map(|r| json!({ "text": r.text, "now": r.now, "dots": r.dots })),
        "button": live.button,
        "skip": words.skip,
        "stop": words.stop,
        "channel": words.running,
        "mirrored": words.mirrored,
        "runs": live.runs,
        "done": live.done.round() as i64,
        "until": live.until.round() as i64,
        "bar": bar.collect::<Vec<_>>(),
    })
}

fn with_running<T>(call: impl FnOnce(&mut Env, &JClass, &JObject) -> java::Result<T>) -> Option<T> {
    let done = java::with_activity(&activity()?, |env, activity| {
        let running = env.load_class(jni_str!("com.midmari.app.Running"))?;
        call(env, &running, activity)
    });
    done.map_err(|e| eprintln!("Android refused the service of a session: {e}"))
        .ok()
}

/// Lets the buttons of the notification reach the app. Call it when the activity is known.
pub fn listen() {
    const NAME: &JNIStr = jni_str!("press");
    const SIGNATURE: &JNIStr = jni_str!("(I)V");
    with_running(|env, running, _| {
        // SAFETY: `press` is a static method of `Running` that takes one int and gives nothing back, as the function does.
        unsafe {
            let press = NativeMethod::from_raw_parts(NAME, SIGNATURE, press as *mut _);
            env.register_native_methods(running, &[press])
        }
    });
}

/// Android calls this on its own thread.
extern "system" fn press<'local>(_: EnvUnowned<'local>, _: JClass<'local>, what: jint) {
    if let Some(press) = super::press(what) {
        tell(Signal::Press(press));
    }
}
