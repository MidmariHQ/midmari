//! The one way to the Java side of Android.

use android_activity::AndroidApp;
use jni::objects::{JClass, JClassLoader, JObject, JString, JThread};
use jni::refs::Global;
use jni::strings::JNIStr;
use jni::{Env, JavaVM, jni_sig, jni_str};

pub type Result<T> = std::result::Result<T, jni::errors::Error>;

/// Runs a call with the activity, on the thread of the caller. An exception of Java comes back as an error.
pub fn with_activity<T>(
    app: &AndroidApp,
    call: impl FnOnce(&mut Env, &JObject) -> Result<T>,
) -> Result<T> {
    // SAFETY: the pointer is the one virtual machine of the process.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let activity = app.activity_as_ptr().cast();
        // SAFETY: the reference is a global one of `app`, which lives longer than this call.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&activity)? };
        let activity: &JObject = &activity;
        call(env, activity)
    })
}

/// Runs a call with a class of the app and the activity, on any thread.
pub fn with_class<T>(
    app: &AndroidApp,
    name: &'static JNIStr,
    call: impl FnOnce(&mut Env, &JClass, &JObject) -> Result<T>,
) -> Result<T> {
    with_activity(app, |env, activity| {
        see_the_app(env, activity)?;
        let class = env.load_class(name)?;
        call(env, &class, activity)
    })
}

/// The text of Java, or nothing for null.
pub fn text(env: &mut Env, text: JObject) -> Result<Option<String>> {
    if text.is_null() {
        return Ok(None);
    }
    let text = env.cast_local::<JString>(text)?;
    text.try_to_string(env).map(Some)
}

/// Lets this thread find the classes in the package of the app.
pub fn see_the_app(env: &mut Env, activity: &JObject) -> Result<()> {
    let loader = env.call_method(
        activity,
        jni_str!("getClassLoader"),
        jni_sig!("()Ljava/lang/ClassLoader;"),
        &[],
    )?;
    let loader = env.cast_local::<JClassLoader>(loader.l()?)?;
    JThread::current_thread(env)?.set_context_class_loader(env, &loader)
}

/// Runs a call on the thread that Android wants for screens and questions. A failure goes to the log.
pub fn on_screen(
    app: &AndroidApp,
    call: impl FnOnce(&mut Env, &JObject) -> Result<()> + Send + 'static,
) {
    let activity = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        if let Err(e) = with_activity(&activity, call) {
            eprintln!("Android refused a call: {e}");
        }
    }));
}

/// Opens a page of Android. With `of_app`, it is the page about this app.
pub fn open(app: &AndroidApp, action: &'static str, of_app: bool) {
    on_screen(app, move |env, activity| {
        let action = JString::from_str(env, action)?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;)V"),
            &[(&action).into()],
        )?;
        if of_app {
            let (scheme, none) = (JString::from_str(env, "package")?, JObject::null());
            let name = env.call_method(
                activity,
                jni_str!("getPackageName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let name = name.l()?;
            let page = env.call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("fromParts"),
                jni_sig!(
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Landroid/net/Uri;"
                ),
                &[(&scheme).into(), (&name).into(), (&none).into()],
            )?;
            let page = page.l()?;
            env.call_method(
                &intent,
                jni_str!("setData"),
                jni_sig!("(Landroid/net/Uri;)Landroid/content/Intent;"),
                &[(&page).into()],
            )?;
        }
        env.call_method(
            activity,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[(&intent).into()],
        )?;
        Ok(())
    });
}
