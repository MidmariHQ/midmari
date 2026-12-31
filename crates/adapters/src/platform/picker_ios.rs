//! The pickers of iOS: the photos for a picture, and the files for a sound. Swift shows them, in `ios/Midmari/Pages.swift`.

use crate::files::PICTURES;
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::path::PathBuf;
use tokio::sync::oneshot::{Sender, channel};

unsafe extern "C" {
    /// The endings stand between commas. Swift answers with `midmari_picked`, on the main thread.
    fn midmari_pick(pictures: bool, endings: *const c_char);
}

thread_local! {
    /// Who waits for the file. A new question drops the one before.
    static WAITS: RefCell<Option<Sender<PathBuf>>> = const { RefCell::new(None) };
}

/// Asks for a file on a page of the system, which has words of its own. Call it on the thread of the windows.
pub fn pick(_: &str, _: &str, endings: &[&str]) -> impl Future<Output = Option<PathBuf>> + use<> {
    let (give, get) = channel();
    WAITS.set(Some(give));
    if let Ok(list) = CString::new(endings.join(",")) {
        // SAFETY: Swift reads the text during the call, on the main thread.
        unsafe { midmari_pick(endings == PICTURES, list.as_ptr()) };
    }
    async move { get.await.ok() }
}

/// The place of the file that the person picked, or nothing. Swift calls this on the main thread.
#[unsafe(no_mangle)]
extern "C" fn midmari_picked(path: *const c_char) {
    let waits = WAITS.take();
    if let (Some(waits), false) = (waits, path.is_null()) {
        // SAFETY: Swift passes a text that ends with a zero and lives for the call.
        let path = unsafe { CStr::from_ptr(path) }.to_string_lossy();
        let _ = waits.send(path.into_owned().into());
    }
}
