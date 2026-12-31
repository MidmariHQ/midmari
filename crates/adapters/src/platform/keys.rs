//! The keys that start and pause from any app. One library gives them on every system that has them.

use super::system::has_keys;
use global_hotkey::hotkey::{HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use midmari_core::shortcut::Shortcut;

/// The keys that start and pause from any app, until this is dropped.
pub struct Keys {
    manager: Option<GlobalHotKeyManager>,
    now: Option<HotKey>,
}

impl Keys {
    /// Call it on the main thread. It calls back for each press, and not for the release.
    pub fn start(pressed: impl Fn() + Send + Sync + 'static) -> Self {
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                pressed();
            }
        }));
        // Without a place that gives keys, the library says yes and does nothing.
        let manager = has_keys().then(GlobalHotKeyManager::new);
        let manager = manager.and_then(|made| {
            made.map_err(|e| eprintln!("There is no shortcut for every app: {e}"))
                .ok()
        });
        Self { manager, now: None }
    }

    /// Takes these keys in place of the ones before. It is false when the system does not give them.
    pub fn set(&mut self, shortcut: Option<&Shortcut>) -> bool {
        let Some(manager) = &self.manager else {
            return shortcut.is_none();
        };
        if let Some(old) = self.now.take()
            && let Err(e) = manager.unregister(old)
        {
            eprintln!("The old shortcut stays: {e}");
        }
        let Some(shortcut) = shortcut else {
            return true;
        };
        let Ok(key) = shortcut.key.parse() else {
            return false;
        };
        let mut held = Modifiers::empty();
        held.set(Modifiers::CONTROL, shortcut.control);
        held.set(Modifiers::ALT, shortcut.option);
        held.set(Modifiers::SHIFT, shortcut.shift);
        held.set(Modifiers::META, shortcut.command);
        let keys = HotKey::new(Some(held), key);
        match manager.register(keys) {
            Ok(()) => {
                self.now = Some(keys);
                true
            }
            Err(e) => {
                eprintln!("The shortcut is not free: {e}");
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use midmari_core::shortcut::key_name;

    /// The library reads the names of the keys that the rules allow.
    #[test]
    fn the_library_knows_every_key() {
        let letters = ('A'..='Z').map(|c| format!("Key{c}"));
        let digits = (0..10).map(|n| format!("Digit{n}"));
        let functions = (1..=20).map(|n| format!("F{n}"));
        let others = [
            "Space",
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
            "Minus",
            "Equal",
            "Comma",
            "Period",
            "Slash",
            "Semicolon",
            "Quote",
            "BracketLeft",
            "BracketRight",
            "Backslash",
            "Backquote",
        ];
        let others = others.into_iter().map(String::from);
        for key in letters.chain(digits).chain(functions).chain(others) {
            assert!(key_name(&key).is_some(), "{key} has a name");
            assert!(
                key.parse::<global_hotkey::hotkey::Code>().is_ok(),
                "{key} is a key"
            );
        }
    }
}
