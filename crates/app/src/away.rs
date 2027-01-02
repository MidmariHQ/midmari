//! The time while a phone shows another app, or its screen is off: who tells the changes, what the lasting notification
//! shows, and what keeps the app alive.

use crate::controller::App;
use crate::view_model as view;
use crate::words::{self, tr};
use midmari_adapters::audio::Cue;
use midmari_adapters::platform::{self, Alert, Live, Notifier, Permission, Press, StayAlive};
use midmari_core::belt::Belt;
use midmari_core::session::{Event, Session, State};
use slint::{ComponentHandle, SharedString};

/// A person who holds a speed button changes the speed many times a second. The lasting notification waits this long for the
/// last change, in seconds, because each new drawing is work for a phone.
const SETTLES: f64 = 1.0;

/// What the lasting notification shows.
#[derive(Clone, PartialEq, Debug)]
struct Lasting {
    live: Live,
    /// When its countdown ends, on the steady clock.
    end: Option<f64>,
    /// Whether the phone stays awake.
    awake: bool,
}

impl Lasting {
    /// Whether both look the same. A countdown moves by itself, so only its end counts.
    fn looks_like(&self, other: &Self) -> bool {
        let same_end = match (self.end, other.end) {
            (Some(a), Some(b)) => (a - b).abs() < 0.5,
            (None, None) => true,
            _ => false,
        };
        let left = other.live.left;
        let live = Live {
            left,
            ..self.live.clone()
        };
        same_end && self.awake == other.awake && live == other.live
    }

    fn is_same_step(&self, other: &Self) -> bool {
        let key = |l: &Self| (l.live.until, l.live.button.clone(), l.awake);
        key(self) == key(other)
    }
}

#[derive(Default)]
pub(crate) struct Away {
    /// A phone shows another app, or its screen is off.
    off: bool,
    /// The system tells the next alerts, because it can stop the app at any time.
    handed_over: bool,
    /// The app makes the sound of the next change itself, because its sound is on and the alert of the system is silent.
    sounds_itself: bool,
    /// Keeps the app alive while the session needs it, and shows the lasting notification.
    alive: Option<StayAlive>,
    lasting: Option<Lasting>,
    /// When the person changed the speed last, on the steady clock.
    speed_at: Option<f64>,
}

impl Away {
    pub fn is_off(&self) -> bool {
        self.off
    }

    /// Whether the system makes the sound of a change.
    pub fn is_silent(&self) -> bool {
        self.off && !self.sounds_itself
    }

    /// A change is over, and the next one can sound in another way.
    pub fn told(&mut self) {
        self.sounds_itself = false;
    }

    pub fn speed_changed(&mut self) {
        self.speed_at = Some(platform::steady());
    }

    /// Whether the system promised to keep the app alive.
    fn is_kept_alive(&self) -> bool {
        self.alive.as_ref().is_some_and(StayAlive::is_alive)
    }

    /// The lasting notification is drawn at the next look at the session.
    pub fn draw_again(&mut self) {
        self.lasting = None;
    }

    fn has_to_draw(&self, next: &Lasting, now: f64) -> bool {
        let Some(old) = &self.lasting else {
            return true;
        };
        // Off the screen, it is true at once.
        let settles = !self.off && self.speed_at.is_some_and(|at| now - at < SETTLES);
        !(old.looks_like(next) || settles && old.is_same_step(next))
    }

    fn draw(&mut self, next: Lasting, alerts: &[Alert]) {
        match &self.alive {
            Some(alive) => alive.show(&next.live, alerts, next.awake),
            None => self.alive = Some(StayAlive::start(&next.live, alerts, next.awake)),
        }
        self.lasting = Some(next);
    }

    /// The last words of the notification while the app ends.
    pub fn show_last(&self, live: &Live) {
        if let Some(alive) = &self.alive {
            alive.show(live, &[], true);
        }
    }

    /// Nothing keeps the app alive any more, and the notification goes away.
    pub fn let_go(&mut self) {
        (self.alive, self.lasting) = (None, None);
    }
}

impl App {
    pub fn leave_screen(&mut self) {
        if platform::HIDES_WINDOW
            && let Some(w) = self.window.upgrade()
            && let Err(e) = w.hide()
        {
            eprintln!("The window does not hide: {e}");
        }
        self.away.off = true;
        // Without a word from the system that the app stays alive, nobody could stop the belt.
        if self.needs_the_app() && !self.away.is_kept_alive() {
            self.leave_belt();
        }
        self.part_when_free();
        self.hand_over();
        self.show_all();
        // The system can end an app off the screen without a word.
        self.keep_for_next_time();
    }

    pub fn return_to_screen(&mut self) {
        let hidden = self.is_hidden();
        self.return_to_belt();
        self.take_back();
        // The lasting notification can be gone, and it comes back here.
        self.away.draw_again();
        self.check_permission();
        self.use_look();
        // A person can change what opens at login in the settings of the system.
        self.show_settings();
        self.read_calendars_now();
        if hidden {
            self.open_window();
        }
    }

    /// Whether the app makes the sounds of the change that comes next.
    pub fn sounds_next(&mut self) -> bool {
        // Only now, because a call can stop the sound of the app at any time before.
        if self.away.handed_over && !self.away.sounds_itself && self.is_heard() {
            self.away.sounds_itself = self.notifier.as_ref().is_some_and(Notifier::quiet_next);
        }
        !self.away.handed_over || self.away.sounds_itself
    }

    /// Shows a notification when the window is not in front.
    pub fn notify(&self, title: &str, text: &str) {
        let in_front = self.window.upgrade();
        let in_front = in_front.is_some_and(|w| self.shows(&w) && crate::window::is_in_front(&w));
        if self.settings.notifications
            && !in_front
            && let Some(notifier) = &self.notifier
        {
            // The app is silent off the screen, so there the system plays its own sound.
            let sound = self.away.off && !self.settings.mute_alerts;
            let brief = self.away.off && self.session.state == State::Running;
            notifier.post(title, text, sound, brief);
        }
    }

    /// Plays and shows a change of the session, as long as the system does not.
    pub fn tell(&self, cue: Cue, event: Event) {
        if !self.away.handed_over || self.away.sounds_itself {
            self.play(cue);
        }
        if !self.away.handed_over {
            let (title, text) = self.alert_words(&self.session, event);
            self.notify(&title, &text);
        }
    }

    /// The title and the text of a notification for a change. `s` is the session just after it.
    fn alert_words(&self, s: &Session, event: Event) -> (SharedString, SharedString) {
        let step = s.step();
        match (event, &self.before) {
            (Event::Finished, Some(before)) => (
                tr!("Your rest is over"),
                tr!("{0} is ready.", words::name(&before.name)),
            ),
            (Event::Finished, None) => {
                let focus = view::span(s.focused());
                let text = tr!("{0}: {1} of focus.", words::name(&s.routine.name), focus);
                (tr!("Session finished"), text)
            }
            (Event::StepWaits, _) => (
                words::name(&step.name),
                tr!("Press Start to begin this step."),
            ),
            (Event::StepStarted, _) => {
                let text = tr!("Lasts {0}.", view::length(step.secs));
                (words::name(&step.name), text)
            }
        }
    }

    /// The alerts of this session from now on.
    pub fn alerts(&self) -> Vec<Alert> {
        let ahead = self
            .session
            .ahead(|s, event| (self.alert_words(s, event), view::live(s, &Belt::default())));
        let alerts = ahead
            .into_iter()
            .map(|(after, ((title, text), live))| Alert {
                after,
                title: title.into(),
                text: text.into(),
                live,
            });
        first(alerts.collect(), platform::MOST_ALERTS)
    }

    /// Whether a person sees the notifications of this app.
    pub fn may_notify(&self) -> bool {
        self.notifier.is_some()
            && self.settings.notifications
            && self.permission == Permission::Allowed
    }

    /// Lets the system tell the next alerts, because the app sleeps with the phone. With a belt, the phone stays awake, and the
    /// app tells them itself: the start of a belt can move them.
    fn hand_over(&mut self) {
        let Some(notifier) = &self.notifier else {
            return;
        };
        let alerts = if self.needs_the_app() || !self.may_notify() {
            Vec::new()
        } else {
            self.alerts()
        };
        if !alerts.is_empty() {
            self.away.handed_over = notifier.plan(&alerts, !self.settings.mute_alerts);
        } else if std::mem::take(&mut self.away.handed_over) {
            notifier.forget();
        }
    }

    /// The app tells everything itself again.
    pub fn take_back(&mut self) {
        self.away.sounds_itself = false;
        let was_away = std::mem::take(&mut self.away.off);
        if (std::mem::take(&mut self.away.handed_over) || was_away)
            && let Some(notifier) = &self.notifier
        {
            notifier.forget();
        }
    }

    /// Keeps the lasting notification true, and the app alive as long as the session needs it.
    pub fn follow_session(&mut self) {
        let needed = self.needs_the_app();
        let s = &self.session;
        // A pause before the app left the screen shows nothing there. A pause after it keeps the button to go on.
        let told = self.away.off
            && ((s.state == State::Running && self.may_notify())
                || (s.is_live() && self.away.alive.is_some()))
            || platform::LASTS_ON_SCREEN && s.is_live();
        if !needed && !told {
            return self.away.let_go();
        }
        let live = view::live(s, &self.belt).unwrap_or_else(|| view::live_belt(s));
        let next = Lasting {
            end: live.left.map(|left| self.last + left),
            live,
            awake: needed,
        };
        if self.away.has_to_draw(&next, self.last) {
            let alerts = self.alerts();
            self.away.draw(next, &alerts);
        }
    }

    /// A button of the lasting notification.
    pub fn press(&mut self, press: Press) {
        let runs = self.session.state == State::Running;
        // The person agrees to a belt again, and the app is there to stop it.
        let safe = self.away.is_kept_alive();
        if matches!(press, Press::Go | Press::Skip) && safe && self.belt.is_away() {
            self.belt.come_back(&mut self.session);
        }
        // The system has no alert for a change that comes from a press.
        self.away.sounds_itself = self.away.off && self.is_heard();
        match press {
            Press::Pause if runs => self.toggle(),
            Press::Go if self.session.is_live() && !runs => self.toggle(),
            Press::Skip if self.session.is_live() => self.skip(),
            // No question here: a person on a belt wants it to stop now.
            Press::Stop if self.session.is_live() => self.stop(),
            _ => {}
        }
        self.away.sounds_itself = false;
        if self.away.off {
            self.hand_over();
        }
    }
}

/// The next alerts that the system takes. The last one says that the app has more.
fn first(mut alerts: Vec<Alert>, most: usize) -> Vec<Alert> {
    if alerts.len() > most {
        alerts.truncate(most);
        if let Some(last) = alerts.last_mut() {
            last.text += &format!(" {}", tr!("Open Midmari to keep receiving alerts."));
        }
    }
    alerts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::tests::walking;
    use crate::controller::{Controller, Outside, command};
    use midmari_adapters::platform::Signal;

    #[test]
    fn a_walk_goes_on_when_the_app_leaves_the_screen() {
        let c = walking();
        command(&c.app, |a| {
            a.signal(Signal::Away);
            a.advance(5.0);
            assert_eq!(a.session.state, State::Running);
            assert!(!a.belt.is_still());
        });
        let title = |c: &Controller| {
            let a = c.app.borrow();
            let live = &a.away.lasting.as_ref().expect("a notification").live;
            (live.title.clone(), live.button.clone())
        };
        assert_eq!(title(&c), ("Slow, 3.0 km/h".into(), "Pause".into()));

        command(&c.app, |a| a.signal(Signal::Press(Press::Pause)));
        assert_eq!(title(&c).1, "Resume");
        command(&c.app, |a| {
            a.advance(20.0);
            assert_eq!(a.session.state, State::Paused);
            assert!(a.belt.is_still(), "a pause stops the belt");
        });
        assert_eq!(title(&c).1, "Resume", "a person can go on from there");

        // A second press that comes late does not start the belt.
        command(&c.app, |a| a.signal(Signal::Press(Press::Pause)));
        assert_eq!(c.read(|s| s.state), State::Paused);

        command(&c.app, |a| {
            a.signal(Signal::Press(Press::Go));
            a.advance(20.0);
            assert_eq!(a.session.state, State::Running);
            assert!(!a.belt.is_still());
            a.signal(Signal::Press(Press::Skip));
        });
        assert_eq!(title(&c), ("Fast, 6.0 km/h".into(), "Pause".into()));
        command(&c.app, |a| {
            a.signal(Signal::Front);
            assert_eq!(
                a.session.state,
                State::Running,
                "coming back changes nothing"
            );
        });
    }

    #[test]
    fn the_notification_waits_until_the_speed_settles() {
        let c = walking();
        let title = |c: &Controller| {
            let a = c.app.borrow();
            a.away
                .lasting
                .as_ref()
                .expect("a notification")
                .live
                .title
                .clone()
        };
        command(&c.app, |_| {});
        assert_eq!(title(&c), "Slow, 3.0 km/h");
        for _ in 0..5 {
            command(&c.app, |a| a.change_speed(-1));
        }
        assert_eq!(title(&c), "Slow, 3.0 km/h");
        command(&c.app, |a| {
            a.away.speed_at = a.away.speed_at.map(|at| at - 2.0 * SETTLES)
        });
        assert_eq!(title(&c), "Slow, 2.5 km/h");
        // On the lock screen it is true at once.
        command(&c.app, |a| a.change_speed(-1));
        command(&c.app, |a| a.signal(Signal::Away));
        assert_eq!(title(&c), "Slow, 2.4 km/h");
    }

    #[test]
    fn the_app_stays_alive_until_the_belt_is_still() {
        let c = walking();
        command(&c.app, |a| {
            a.signal(Signal::Away);
            a.signal(Signal::Press(Press::Stop));
        });
        let a = c.app.borrow();
        assert!(a.away.alive.is_some() && !a.belt.is_still());
        let Lasting { live, awake, .. } = a.away.lasting.as_ref().expect("a notification");
        assert_eq!(
            (&*live.title, &*live.button),
            ("Stopping the treadmill", "")
        );
        assert!(*awake);
        drop(a);
        command(&c.app, |a| drop(a.advance(20.0)));
        assert!(c.app.borrow().away.alive.is_none());
    }

    #[test]
    fn a_session_without_a_belt_shows_its_place_only_off_the_screen() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        command(&c.app, |a| {
            a.notifier = Some(Notifier::start(|| {}));
            a.permission = Permission::Allowed;
            a.toggle();
        });
        let shows = |c: &Controller| c.app.borrow().away.lasting.clone();
        assert_eq!(shows(&c), None);
        command(&c.app, |a| a.signal(Signal::Away));
        let Lasting { live, end, awake } = shows(&c).expect("a notification");
        assert!(live.runs && end.is_some() && !awake, "the phone may sleep");
        command(&c.app, |a| a.signal(Signal::Press(Press::Pause)));
        let Lasting { live, end, .. } = shows(&c).expect("the way to go on");
        assert_eq!((live.button.as_str(), end), ("Resume", None));
        assert_eq!(live.text, "Paused, 02:00 left");
        command(&c.app, |a| a.signal(Signal::Press(Press::Stop)));
        assert_eq!(shows(&c), None, "nothing is left to show");
        assert_eq!(c.read(|s| s.state), State::Ready);
        command(&c.app, |a| a.signal(Signal::Front));
        command(&c.app, App::toggle);
        command(&c.app, App::toggle);
        command(&c.app, |a| a.signal(Signal::Away));
        assert_eq!(
            shows(&c),
            None,
            "a session that was paused before stays quiet"
        );
    }

    #[test]
    fn the_alerts_ahead_say_what_the_app_says_at_each_change() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let alerts = |c: &Controller| c.app.borrow().alerts();
        assert!(alerts(&c).is_empty(), "nothing runs");
        command(&c.app, App::toggle);
        let all = alerts(&c);
        assert_eq!(all.len(), 8);
        assert_eq!(
            (&*all[0].title, &*all[0].text),
            ("Rest", "Lasts 2 minutes.")
        );
        let now = view::live(&c.app.borrow().session, &Belt::default()).expect("a step runs");
        assert_eq!((&*now.routine, &*now.title), ("Training", "Train"));
        assert_eq!(now.text, "Round 1 of 4. Next: Rest, 02:00");
        assert_eq!((now.done, now.until, now.bar.len()), (0.0, 120.0, 2));
        let rest = all[0].live.as_ref().expect("the rest runs by itself");
        assert_eq!(
            (&*rest.title, rest.done, rest.until),
            ("Rest", 120.0, 240.0)
        );
        assert_eq!(rest.text, "Round 1 of 4. Next: Train, 02:00");
        let end = all[6].live.as_ref().expect("the last step runs");
        assert_eq!(end.text, "Round 4 of 4. Last step");
        assert_eq!((end.done, end.until, end.bar.len()), (120.0, 240.0, 2));
        assert_eq!(all[7].live, None, "nothing runs after the end");
        let last = &all[7];
        assert_eq!(last.title, "Session finished");
        assert_eq!(last.text, "Training: 8 min of focus.");
        assert!((959.0..=960.0).contains(&last.after), "{}", last.after);

        command(&c.app, App::rest);
        let all = alerts(&c);
        assert_eq!(all.len(), 1);
        assert_eq!(
            (&*all[0].title, &*all[0].text),
            ("Your rest is over", "Training is ready.")
        );
    }

    #[test]
    fn a_system_with_a_limit_gets_the_next_alerts_and_a_word_about_the_rest() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        command(&c.app, App::toggle);
        let all = c.app.borrow().alerts();
        assert_eq!(all.len(), 8, "seven changes and the end");
        assert_eq!(first(all.clone(), 8), all);
        let some = first(all.clone(), 3);
        assert_eq!(some[..2], all[..2]);
        assert!(some.len() == 3 && some[2].after == all[2].after);
        assert!(
            some[2]
                .text
                .ends_with("Open Midmari to keep receiving alerts.")
        );
    }
}
