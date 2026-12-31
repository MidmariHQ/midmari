//! The secret store of a computer. One library gives it on every system that has one.

use crate::secrets::Secret;

/// The Keychain on macOS, the Secret Service on Linux, and the Credential Manager on Windows.
pub struct Stored(pub &'static str);

impl Stored {
    fn entry(&self) -> keyring::Result<keyring::Entry> {
        keyring::Entry::new("com.midmari.desktop", self.0)
    }
}

impl Secret for Stored {
    fn read(&self) -> Result<Option<String>, String> {
        match self.entry().and_then(|entry| entry.get_password()) {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn write(&self, value: &str) -> Result<(), String> {
        let written = self.entry().and_then(|entry| entry.set_password(value));
        written.map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        match self.entry().and_then(|entry| entry.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}
