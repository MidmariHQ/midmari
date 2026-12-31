//! The secret store of Android: the class `Secrets`, whose key is in the Keystore.

use super::{activity, java};
use crate::secrets::Secret;
use jni::objects::{JClass, JObject, JString};
use jni::{Env, jni_sig, jni_str};

pub struct Stored(pub &'static str);

/// Runs a call with the class and the name of the secret. No message holds the secret itself.
fn with_secrets<T>(
    name: &str,
    call: impl FnOnce(&mut Env, &JClass, &JObject, &JString) -> java::Result<T>,
) -> Result<T, String> {
    let app = activity().ok_or("There is no activity")?;
    let class = jni_str!("com.midmari.app.Secrets");
    let done = java::with_class(&app, class, |env, secrets, activity| {
        let name = JString::from_str(env, name)?;
        call(env, secrets, activity, &name)
    });
    done.map_err(|e| e.to_string())
}

impl Secret for Stored {
    fn read(&self) -> Result<Option<String>, String> {
        with_secrets(self.0, |env, secrets, activity, name| {
            let value = env.call_static_method(
                secrets,
                jni_str!("read"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;"),
                &[activity.into(), name.into()],
            )?;
            java::text(env, value.l()?)
        })
    }

    fn write(&self, value: &str) -> Result<(), String> {
        with_secrets(self.0, |env, secrets, activity, name| {
            let value = JString::from_str(env, value)?;
            env.call_static_method(
                secrets,
                jni_str!("write"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)V"),
                &[activity.into(), name.into(), (&value).into()],
            )?
            .v()
        })
    }

    fn delete(&self) -> Result<(), String> {
        with_secrets(self.0, |env, secrets, activity, name| {
            env.call_static_method(
                secrets,
                jni_str!("delete"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
                &[activity.into(), name.into()],
            )?
            .v()
        })
    }
}
