//! Secrets, such as the token of Slack, in the secret store of the system.

/// The place of one secret. Its calls can wait for the person, so never call them on the UI thread.
pub trait Secret: Send {
    fn read(&self) -> Result<Option<String>, String>;
    fn write(&self, value: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

pub use crate::platform::Stored;
