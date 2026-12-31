//! The window of an Android phone. It fills the screen, and has no keys for a shortcut.

use crate::TimerWindow;
use crate::controller::Shared;
use slint::ComponentHandle;

/// Whether a person sees the app.
pub(crate) fn is_in_front(w: &TimerWindow) -> bool {
    w.window().is_visible()
}

pub(crate) fn listen(_: &TimerWindow, _: &Shared) {}
