//! The Keychain of iOS.

use crate::secrets::Secret;
use security_framework::access_control::{ProtectionMode, SecAccessControl};
use security_framework::base::{Error, Result};
use security_framework::passwords::{
    PasswordOptions, delete_generic_password_options, generic_password,
    set_generic_password_options,
};

/// What the Keychain says when it has no such secret.
const NOT_FOUND: i32 = -25300;

pub struct Stored(pub &'static str);

impl Stored {
    fn place(&self) -> PasswordOptions {
        PasswordOptions::new_generic_password("com.midmari", self.0)
    }

    fn put(&self, value: &str) -> Result<()> {
        // Slack can give a new token during a session on a locked phone, and takes the old one only once. By default, the
        // Keychain is closed then. The secret stays on this phone, also when a person moves to another one.
        let open = ProtectionMode::AccessibleAfterFirstUnlockThisDeviceOnly;
        let mut place = self.place();
        place.set_access_control(SecAccessControl::create_with_protection(Some(open), 0)?);
        set_generic_password_options(value.as_bytes(), place)
    }
}

fn unless_missing<T>(result: Result<T>) -> std::result::Result<Option<T>, String> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.code() == NOT_FOUND => Ok(None),
        Err(e) => Err(text(e)),
    }
}

fn text(error: Error) -> String {
    error.to_string()
}

impl Secret for Stored {
    fn read(&self) -> std::result::Result<Option<String>, String> {
        let bytes = unless_missing(generic_password(self.place()))?;
        let read = bytes.map(String::from_utf8).transpose();
        read.map_err(|_| "The secret is not a text".into())
    }

    fn write(&self, value: &str) -> std::result::Result<(), String> {
        self.put(value).map_err(text)
    }

    fn delete(&self) -> std::result::Result<(), String> {
        unless_missing(delete_generic_password_options(self.place())).map(|_| ())
    }
}
