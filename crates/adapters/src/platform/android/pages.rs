//! The pages of Android for files, and a page of the web. The class `Pages` opens them.

use super::{activity, java};
use crate::files::{PICTURES, SOUNDS};
use jni::objects::{JClass, JObject, JString};
use jni::strings::JNIStr;
use jni::{Env, EnvUnowned, NativeMethod, jni_sig, jni_str};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use tokio::sync::oneshot::{Sender, channel};

/// Who waits for the file. A new question drops the one before.
static WAITS: Mutex<Option<Sender<PathBuf>>> = Mutex::new(None);

fn with_pages<T>(call: impl FnOnce(&mut Env, &JClass, &JObject) -> java::Result<T>) -> Result<T> {
    let app = activity().ok_or(std::io::ErrorKind::NotConnected)?;
    java::with_class(&app, jni_str!("com.midmari.app.Pages"), call).map_err(Error::other)
}

/// Lets the file reach the app. Call it when the activity is known.
pub fn listen() {
    const NAME: &JNIStr = jni_str!("picked");
    const SIGNATURE: &JNIStr = jni_str!("(Ljava/lang/String;)V");
    let ready = with_pages(|env, pages, _| {
        // SAFETY: `picked` is a static method of `Pages` that takes one text and gives nothing back, as the function does.
        unsafe {
            let picked = NativeMethod::from_raw_parts(NAME, SIGNATURE, picked as *mut _);
            env.register_native_methods(pages, &[picked])
        }
    });
    if let Err(e) = ready {
        eprintln!("The app cannot open a file: {e}");
    }
}

/// Asks for a file on a page of Android, which has words of its own.
pub fn pick(_: &str, _: &str, endings: &[&str]) -> impl Future<Output = Option<PathBuf>> + use<> {
    let (give, get) = channel();
    *WAITS.lock().unwrap_or_else(PoisonError::into_inner) = Some(give);
    // Apps for files often do not know the type of an exported file, so the page then offers each one.
    let kind = match endings {
        PICTURES => "image/*",
        SOUNDS => "audio/*",
        _ => "*/*",
    };
    let opened = with_pages(|env, pages, activity| {
        let kind = JString::from_str(env, kind)?;
        env.call_static_method(
            pages,
            jni_str!("pick"),
            jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
            &[activity.into(), (&kind).into()],
        )?
        .v()
    });
    if let Err(e) = opened {
        eprintln!("Android opens no page for files: {e}");
        WAITS.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
    async move { get.await.ok() }
}

/// The place of the copy, or null when the person picked nothing. Android calls this on its own thread.
extern "system" fn picked<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    path: JString<'local>,
) {
    let waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner).take();
    let read = env.with_env(|env| java::text(env, path.into()));
    let path = read.resolve::<jni::errors::LogErrorAndDefault>();
    if let (Some(waits), Some(path)) = (waits, path) {
        let _ = waits.send(path.into());
    }
}

fn with_text(method: &'static JNIStr, text: &str) -> Result<()> {
    with_pages(|env, pages, activity| {
        let text = JString::from_str(env, text)?;
        env.call_static_method(
            pages,
            method,
            jni_sig!("(Landroid/content/Context;Ljava/lang/String;)V"),
            &[activity.into(), (&text).into()],
        )?
        .v()
    })
}

/// Moves a file to the downloads.
pub fn give(path: &Path) -> Result<()> {
    with_text(jni_str!("give"), &path.to_string_lossy())
}

/// Opens a page in the browser. Android lets the app before it run on, so the app hears the answer of the page.
pub fn open_page(url: &str) {
    if let Err(e) = with_text(jni_str!("open"), url) {
        eprintln!("There is no way to open a page: {e}");
    }
}
