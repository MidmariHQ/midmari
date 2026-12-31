//! A question of Android to the person, for a permission.

use super::java;
use super::{Permission, activity};
use jni::objects::{JObject, JString};
use jni::{jni_sig, jni_str};
use std::sync::atomic::{AtomicU8, Ordering};

const NOT_YET: u8 = 0;
/// Android shows it, over the app.
const OPEN: u8 = 1;
const ANSWERED: u8 = 2;

/// How far the question to the person is.
pub struct Question(AtomicU8);

impl Question {
    pub const fn new() -> Self {
        Self(AtomicU8::new(NOT_YET))
    }

    /// The app is in front again, so the person answered a question that was open.
    pub fn back_in_front(&self) {
        let _ = self
            .0
            .compare_exchange(OPEN, ANSWERED, Ordering::Relaxed, Ordering::Relaxed);
    }

    /// Whether Android still shows it.
    pub fn is_open(&self) -> bool {
        self.0.load(Ordering::Relaxed) == OPEN
    }

    pub fn permission(&self, names: &[&str]) -> Permission {
        let Some(app) = activity() else {
            return Permission::Missing;
        };
        let read = java::with_activity(&app, |env, activity| {
            let mut may_ask = true;
            let mut allowed = true;
            for name in names {
                let name = JString::from_str(env, name)?;
                let state = env.call_method(
                    activity,
                    jni_str!("checkSelfPermission"),
                    jni_sig!("(Ljava/lang/String;)I"),
                    &[(&name).into()],
                )?;
                if state.i()? == 0 {
                    continue;
                }
                allowed = false;
                // Android says yes here after the first refusal, and no when it does not show the question again.
                let again = env.call_method(
                    activity,
                    jni_str!("shouldShowRequestPermissionRationale"),
                    jni_sig!("(Ljava/lang/String;)Z"),
                    &[(&name).into()],
                )?;
                may_ask &= again.z()?;
            }
            Ok((allowed, may_ask))
        });
        match read {
            Ok((true, _)) => Permission::Allowed,
            // Before the first question, Android gives the same answer as after the last one. So the app asks, and then knows.
            Ok((false, may_ask)) if may_ask || self.0.load(Ordering::Relaxed) != ANSWERED => {
                Permission::NotAsked
            }
            Ok(_) => Permission::Refused,
            Err(e) => {
                eprintln!("Android does not say what the app may do: {e}");
                Permission::Missing
            }
        }
    }

    pub fn ask(&self, names: &'static [&'static str]) {
        let Some(app) = activity() else {
            return;
        };
        self.0.store(OPEN, Ordering::Relaxed);
        java::on_screen(&app, move |env, activity| {
            let list = env.new_object_array(
                names.len() as i32,
                jni_str!("java/lang/String"),
                JObject::null(),
            )?;
            for (n, name) in names.iter().enumerate() {
                let name = JString::from_str(env, name)?;
                list.set_element(env, n, &name)?;
            }
            env.call_method(
                activity,
                jni_str!("requestPermissions"),
                jni_sig!("([Ljava/lang/String;I)V"),
                &[(&list).into(), 1.into()],
            )?;
            Ok(())
        });
    }
}
