//! The window of a computer that picks a file. One library opens it on every system.

use std::path::PathBuf;

/// Asks for a file in a window of the system. Call it on the thread of the windows, and await it there.
pub fn pick(
    title: &str,
    kind: &str,
    endings: &[&str],
) -> impl Future<Output = Option<PathBuf>> + use<> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter(kind, endings);
    #[cfg(target_os = "windows")]
    let dialog = match super::system::owner() {
        Some(owner) => dialog.set_parent(&owner),
        None => dialog,
    };
    let dialog = dialog.pick_file();
    async move { dialog.await.map(|file| file.path().to_owned()) }
}
