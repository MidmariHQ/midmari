//! The texts that Rust writes, in the language of the app.
//!
//! The code holds the English text. `Words` in `words.slint` has the same text for the translators, and gives it back in
//! the language of now. Without an entry, a person sees the English one, and a test fails.

use crate::{TimerWindow, Words};
use slint::{ComponentHandle, Model, SharedString, Weak};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct Catalog {
    texts: HashMap<SharedString, SharedString>,
    names: HashMap<SharedString, SharedString>,
    window: Weak<TimerWindow>,
}

thread_local! {
    static CATALOG: RefCell<Catalog> = RefCell::default();
}

/// Takes the texts of the language that Slint shows now.
pub fn load(window: &TimerWindow) {
    let words = window.global::<Words>();
    let all = |entries: slint::ModelRc<crate::Entry>| {
        let entries = entries.iter();
        entries.map(|e| (e.english, e.shown)).collect()
    };
    let new = Catalog {
        texts: all(words.get_texts()),
        names: all(words.get_names()),
        window: window.as_weak(),
    };
    CATALOG.with(|c| c.replace(new));
}

/// A text with its values in the places {0}, {1}, and so on.
///
/// It is always a whole sentence or a whole label, because languages order their words in different ways.
macro_rules! tr {
    ($english:literal $(, $value:expr)* $(,)?) => {
        $crate::words::fill($english, &[$(&$value as &dyn std::fmt::Display),*])
    };
}
pub(crate) use tr;

pub fn fill(english: &str, values: &[&dyn std::fmt::Display]) -> SharedString {
    let text = CATALOG.with(|c| c.borrow().texts.get(english).cloned());
    let text = text.unwrap_or_else(|| english.into());
    if values.is_empty() {
        return text;
    }
    // A value can hold a brace itself, so nothing looks at it again.
    let mut parts = text.split('{');
    let mut filled = String::from(parts.next().unwrap_or_default());
    for part in parts {
        let (place, rest) = part.split_once('}').unwrap_or(("", part));
        if let Some(value) = place.parse().ok().and_then(|n: usize| values.get(n)) {
            filled += &value.to_string();
        }
        filled += rest;
    }
    filled.into()
}

/// The name of something that comes with the app, such as a preset. A name that a person typed stays as it is.
pub fn name(english: &str) -> SharedString {
    let found = CATALOG.with(|c| c.borrow().names.get(english).cloned());
    found.unwrap_or_else(|| english.into())
}

/// Parts beside each other, such as "16 min, 4 rounds".
pub fn list<T: std::fmt::Display>(parts: impl IntoIterator<Item = T>) -> SharedString {
    let all = parts.into_iter().map(|part| part.to_string().into());
    all.reduce(|a, b| tr!("{0}, {1}", a, b)).unwrap_or_default()
}

/// One digit after the point, or after the comma where the language has one.
pub fn decimal(value: f64) -> String {
    let point = name("0.5");
    let point = point.trim_matches(|c: char| c.is_ascii_digit());
    format!("{value:.1}").replace('.', point)
}

/// A number with its word. Slint picks the plural form.
macro_rules! counts {
    ($($name:ident, $invoke:ident;)*) => {$(
        pub fn $name(n: usize) -> SharedString {
            let window = CATALOG.with(|c| c.borrow().window.upgrade());
            window.map_or_else(|| n.to_string().into(), |w| w.global::<Words>().$invoke(n as i32))
        }
    )*};
}
counts! {
    seconds, invoke_seconds;
    minutes, invoke_minutes;
    days, invoke_days;
    weeks, invoke_weeks;
    rounds, invoke_rounds;
    sessions, invoke_sessions;
    sessions_word, invoke_sessions_word;
    routines, invoke_routines;
    planned_routines, invoke_planned_routines;
    planned, invoke_planned;
    scenes, invoke_scenes;
    sounds, invoke_sounds;
    goals, invoke_goals;
    tasks, invoke_tasks;
    deleted_tasks, invoke_deleted_tasks;
    meetings, invoke_meetings;
    treadmills, invoke_treadmills;
    calendars, invoke_calendars;
}

/// Such as "4 training sessions".
pub fn sessions_of(n: usize, kind: &str) -> SharedString {
    let window = CATALOG.with(|c| c.borrow().window.upgrade());
    let words = |w: TimerWindow| {
        w.global::<Words>()
            .invoke_sessions_of(n as i32, kind.into())
    };
    window.map_or_else(|| kind.into(), words)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The catalog in English. It lasts as long as the window.
    pub fn english() -> TimerWindow {
        i_slint_backend_testing::init_no_event_loop();
        let window = TimerWindow::new().expect("a window");
        slint::select_bundled_translation("en").expect("English is there");
        load(&window);
        window
    }

    #[test]
    fn a_value_goes_to_its_place_and_stays_as_it_is() {
        assert_eq!(tr!("{1} before {0}", "a{1}", 2), "2 before a{1}");
        assert_eq!(tr!("Nothing here"), "Nothing here");
        assert_eq!(list(["16 min", "4 rounds"]), "16 min, 4 rounds");
        assert_eq!(name("My own name"), "My own name");
    }
}
