//! The keys that start and pause a session from any app.

use std::fmt;
use std::str::FromStr;

/// The keys that a person holds, and the one that they press.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Shortcut {
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    pub command: bool,
    /// The place of the key on the keyboard, in the names of the W3C, such as "KeyM". It is the same
    /// in every language that a person types in.
    pub key: String,
}

/// Why keys make no shortcut.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Refusal {
    /// Other apps use a key with only one of Control, Option, and Command, or type a letter with it.
    HoldMore,
    /// The key has no name that fits on a button.
    Key,
}

impl Shortcut {
    pub fn check(&self) -> Result<(), Refusal> {
        key_name(&self.key).ok_or(Refusal::Key)?;
        let held = [self.control, self.option, self.command];
        if held.iter().filter(|on| **on).count() < 2 {
            return Err(Refusal::HoldMore);
        }
        Ok(())
    }
}

/// The word on a key, or nothing for a key that cannot be in a shortcut.
pub fn key_name(key: &str) -> Option<&str> {
    let short = key
        .strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"));
    if let Some(name) = short {
        let one = name.len() == 1 && name.bytes().all(|b| b.is_ascii_alphanumeric());
        return one.then_some(name);
    }
    if let Some(n) = key.strip_prefix('F') {
        return n
            .parse::<u8>()
            .is_ok_and(|n| (1..=20).contains(&n))
            .then_some(key);
    }
    Some(match key {
        "Space" => "Space",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "Minus" => "-",
        "Equal" => "=",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Semicolon" => ";",
        "Quote" => "'",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" => "\\",
        "Backquote" => "`",
        _ => return None,
    })
}

/// The form in the settings file, such as "control+option+KeyM".
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let held = [
            (self.control, "control+"),
            (self.option, "option+"),
            (self.shift, "shift+"),
            (self.command, "command+"),
        ];
        for (_, word) in held.iter().filter(|(on, _)| *on) {
            f.write_str(word)?;
        }
        f.write_str(&self.key)
    }
}

impl FromStr for Shortcut {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let mut shortcut = Self::default();
        let mut words: Vec<&str> = text.split('+').collect();
        shortcut.key = words.pop().unwrap_or_default().into();
        for word in words {
            match word {
                "control" => shortcut.control = true,
                "option" => shortcut.option = true,
                "shift" => shortcut.shift = true,
                "command" => shortcut.command = true,
                _ => return Err(()),
            }
        }
        shortcut.check().map(|()| shortcut).map_err(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_holds_two_keys_that_type_nothing() {
        let mut keys = Shortcut {
            key: "KeyM".into(),
            option: true,
            ..Shortcut::default()
        };
        assert_eq!(keys.check(), Err(Refusal::HoldMore), "Option types a sign");
        keys.shift = true;
        assert_eq!(keys.check(), Err(Refusal::HoldMore), "and with Shift too");
        keys.control = true;
        assert_eq!(keys.check(), Ok(()));
        keys.key = "Enter".into();
        assert_eq!(keys.check(), Err(Refusal::Key));
    }

    #[test]
    fn a_key_has_the_word_that_is_on_it() {
        for (key, name) in [
            ("KeyM", Some("M")),
            ("Digit4", Some("4")),
            ("F5", Some("F5")),
            ("F21", None),
            ("Fn", None),
            ("ArrowUp", Some("Up")),
            ("Escape", None),
            ("", None),
        ] {
            assert_eq!(key_name(key), name, "{key}");
        }
    }

    #[test]
    fn the_settings_file_keeps_a_shortcut() {
        let text = "control+option+shift+command+Space";
        let keys: Shortcut = text.parse().expect("a shortcut");
        assert_eq!(keys.to_string(), text);
        for wrong in ["", "KeyM", "option+KeyM", "hyper+control+option+KeyM"] {
            assert_eq!(wrong.parse::<Shortcut>(), Err(()), "{wrong}");
        }
    }
}
