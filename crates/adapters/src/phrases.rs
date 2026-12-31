//! The texts that the system shows for the app, outside of its window. The app hands them over in its language.

use std::sync::{Arc, LazyLock, PoisonError, RwLock};

#[derive(Clone, PartialEq, Debug)]
pub struct Phrases {
    /// Whether the language reads from the right.
    pub mirrored: bool,
    /// The buttons of the lasting notification.
    pub skip: String,
    pub stop: String,
    /// The step after the ones that the lasting notification knows.
    pub goes_on: String,
    pub open_app: String,
    /// Names of kinds of notifications, in the settings of the system.
    pub running: String,
    pub changes: String,
    pub changes_silent: String,
    /// What a click on a notification does.
    pub open: String,
    /// Why the app holds the screen or the sleep of the computer.
    pub on_screen: String,
    pub pauses: String,
    /// The page in the browser after the login of Slack.
    pub connected: String,
    pub not_connected: String,
    pub nothing: String,
    /// The first line of the notes of a planned event.
    pub planned: String,
}

/// English, until the app says more.
impl Default for Phrases {
    fn default() -> Self {
        Self {
            mirrored: false,
            skip: "Skip".into(),
            stop: "Stop".into(),
            goes_on: "Your session goes on".into(),
            open_app: "Open Midmari to see the step".into(),
            running: "A session that runs".into(),
            changes: "Changes of a session".into(),
            changes_silent: "Changes of a session, without a sound".into(),
            open: "Open".into(),
            on_screen: "A session is on the screen".into(),
            pauses: "Pauses the session".into(),
            connected: "You can close this page and go back to Midmari.".into(),
            not_connected: "Slack is not connected. You can close this page.".into(),
            nothing: "There is nothing here.".into(),
            planned: "Planned in Midmari".into(),
        }
    }
}

static NOW: LazyLock<RwLock<Arc<Phrases>>> = LazyLock::new(RwLock::default);

pub fn speak(phrases: Phrases) {
    *NOW.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(phrases);
}

/// The phrases of now. Any thread can ask, such as the one that waits for the browser.
pub fn phrases() -> Arc<Phrases> {
    NOW.read().unwrap_or_else(PoisonError::into_inner).clone()
}
