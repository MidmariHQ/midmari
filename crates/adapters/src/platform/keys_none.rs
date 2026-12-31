//! For a system where no key works in every app.

use midmari_core::shortcut::Shortcut;

pub struct Keys;

impl Keys {
    pub fn start(_: impl Fn() + Send + Sync + 'static) -> Self {
        Self
    }

    /// It is false when the system does not give the keys.
    pub fn set(&mut self, shortcut: Option<&Shortcut>) -> bool {
        shortcut.is_none()
    }
}
