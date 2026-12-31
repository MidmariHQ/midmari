//! The status that others see while you focus, such as in Slack, and the one that comes back after it.

use crate::routine::Kind;
use crate::session::{Session, State};

/// The status ends by itself this long after the step, so the app can bring back the earlier one first.
const SPARE: i64 = 120;
/// Two times that differ by less than this are the same end.
const CLOSE: i64 = 30;
/// The longest text that Slack takes.
const LONGEST: usize = 100;
const EMOJI: &str = ":dart:";

/// Times are in seconds since 1970.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Status {
    pub text: String,
    pub emoji: String,
    pub until: Option<i64>,
}

/// What the app finds before it changes something.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Found {
    pub status: Status,
    /// The end of a pause of the notifications.
    pub quiet_until: Option<i64>,
}

/// What the app needs to bring everything back, also after a crash.
#[derive(Clone, PartialEq, Debug)]
pub struct Kept {
    pub before: Status,
    pub ours: Status,
    /// The end of the pause of notifications that the app began.
    pub quiet_until: Option<i64>,
}

/// The end of the focus step that others should see now, or nothing.
pub fn focus_until(s: &Session, now: i64, in_meeting: bool) -> Option<i64> {
    let focus = s.state == State::Running && s.step().kind == Kind::Focus;
    (focus && s.routine.slack && !in_meeting).then(|| now + s.left.ceil() as i64)
}

/// Whether the end moved, such as by an added minute, and not only by a part of a second.
pub fn moved(last: Option<i64>, now: Option<i64>) -> bool {
    match (last, now) {
        (Some(last), Some(now)) => (last - now).abs() >= CLOSE,
        (last, now) => last != now,
    }
}

impl Status {
    /// `with_end` puts the words into a text such as "Focusing until 10:50". Only the words get shorter when it is too long.
    pub fn focus(words: &str, with_end: impl Fn(&str) -> String, until: i64) -> Self {
        let room = LONGEST.saturating_sub(with_end("").chars().count());
        let words: String = words.trim().chars().take(room).collect();
        Self {
            text: with_end(&words),
            emoji: EMOJI.into(),
            until: Some(until + SPARE),
        }
    }

    fn is_empty(&self) -> bool {
        self.text.is_empty() && self.emoji.is_empty()
    }

    fn is_over(&self, now: i64) -> bool {
        self.until.is_some_and(|until| until <= now)
    }
}

impl Kept {
    /// What to save before the status changes to `ours`.
    pub fn of(found: &Found, last: Option<&Self>, ours: Status, now: i64) -> Self {
        let last = last.filter(|last| last.is_there(found, now));
        Self {
            before: last.map_or_else(|| found.status.clone(), |last| last.before.clone()),
            ours,
            quiet_until: last.and_then(|last| last.quiet_until),
        }
    }

    /// Whether the status is still the one of the app, or ended by itself.
    fn is_there(&self, found: &Found, now: i64) -> bool {
        found.status.text == self.ours.text || found.status.is_empty() && self.ours.is_over(now)
    }

    /// The status to bring back. A status that you set in the meantime stays.
    pub fn restore(&self, found: &Found, now: i64) -> Option<Status> {
        if !self.is_there(found, now) {
            return None;
        }
        let before = match self.before.is_over(now) {
            true => Status::default(),
            false => self.before.clone(),
        };
        (before != found.status).then_some(before)
    }

    /// Whether the pause of the notifications is still the one of the app.
    pub fn is_our_quiet(&self, found: &Found) -> bool {
        matches!((self.quiet_until, found.quiet_until), (Some(ours), Some(now)) if (ours - now).abs() < 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routine::presets;

    const NOW: i64 = 1_000_000;

    fn found(text: &str, until: Option<i64>) -> Found {
        Found {
            status: Status {
                text: text.into(),
                emoji: if text.is_empty() { "" } else { ":house:" }.into(),
                until,
            },
            quiet_until: None,
        }
    }

    fn ours() -> Status {
        Status::focus("Focusing", |w| format!("{w} until 10:50"), NOW + 600)
    }

    fn as_found(status: &Status) -> Found {
        Found {
            status: status.clone(),
            quiet_until: None,
        }
    }

    #[test]
    fn only_a_running_focus_step_of_a_chosen_routine_shows() {
        let mut routine = presets().remove(0);
        routine.slack = true;
        routine.prepare = 0.0;
        let mut s = Session::new(routine);
        assert_eq!(focus_until(&s, NOW, false), None);
        s.toggle();
        assert_eq!(focus_until(&s, NOW, false), Some(NOW + 120));
        assert_eq!(focus_until(&s, NOW, true), None, "a meeting comes first");
        s.toggle();
        assert_eq!(focus_until(&s, NOW, false), None, "paused");
        s.toggle();
        s.advance(121.0);
        assert_eq!(focus_until(&s, NOW, false), None, "a rest");
        s.advance(120.0);
        s.routine.slack = false;
        assert_eq!(focus_until(&s, NOW, false), None);
    }

    #[test]
    fn a_part_of_a_second_is_no_change() {
        assert!(!moved(Some(NOW), Some(NOW + 1)));
        assert!(moved(Some(NOW), Some(NOW + 60)));
        assert!(moved(None, Some(NOW)) && moved(Some(NOW), None));
        assert!(!moved(None, None));
    }

    #[test]
    fn the_status_always_ends_and_fits() {
        let long = "é".repeat(200);
        let status = Status::focus(&long, |w| format!("{w} until 10:50"), NOW);
        assert_eq!(status.text.chars().count(), 100);
        assert!(status.text.ends_with(" until 10:50"));
        assert_eq!(status.until, Some(NOW + 120));
    }

    #[test]
    fn the_earlier_status_comes_back() {
        let before = found("At home", None);
        let kept = Kept::of(&before, None, ours(), NOW);
        let back = kept.restore(&as_found(&kept.ours), NOW + 600);
        assert_eq!(back, Some(before.status));
    }

    #[test]
    fn a_second_step_keeps_the_first_status() {
        let before = found("At home", None);
        let first = Kept::of(&before, None, ours(), NOW);
        let next = Status::focus("Focusing", |w| format!("{w} until 11:20"), NOW + 2400);
        let second = Kept::of(&as_found(&first.ours), Some(&first), next, NOW + 600);
        assert_eq!(second.before, before.status);
    }

    #[test]
    fn a_status_that_you_set_in_the_meantime_stays() {
        let kept = Kept::of(&found("At home", None), None, ours(), NOW);
        assert_eq!(kept.restore(&found("Lunch", None), NOW + 60), None);
        assert_eq!(kept.restore(&found("", None), NOW + 60), None, "cleared");
        let next = Kept::of(&found("Lunch", None), Some(&kept), ours(), NOW + 60);
        assert_eq!(next.before.text, "Lunch");
    }

    #[test]
    fn after_a_crash_our_status_is_over_and_the_earlier_one_comes_back() {
        let before = found("At home", None);
        let kept = Kept::of(&before, None, ours(), NOW);
        let back = kept.restore(&found("", None), NOW + 9000);
        assert_eq!(back, Some(before.status));
    }

    #[test]
    fn an_earlier_status_that_is_over_does_not_come_back() {
        let before = found("In a call", Some(NOW + 300));
        let kept = Kept::of(&before, None, ours(), NOW);
        let back = kept.restore(&as_found(&kept.ours), NOW + 600);
        assert_eq!(back, Some(Status::default()));
        assert_eq!(kept.restore(&found("", None), NOW + 9000), None);
    }

    #[test]
    fn only_our_own_pause_of_notifications_ends() {
        let mut kept = Kept::of(&found("", None), None, ours(), NOW);
        let quiet = |until| Found {
            quiet_until: until,
            ..Found::default()
        };
        assert!(!kept.is_our_quiet(&quiet(Some(NOW + 600))));
        kept.quiet_until = Some(NOW + 600);
        assert!(kept.is_our_quiet(&quiet(Some(NOW + 600))));
        assert!(!kept.is_our_quiet(&quiet(Some(NOW + 7200))));
        assert!(!kept.is_our_quiet(&quiet(None)));
    }
}
