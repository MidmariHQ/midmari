//! The treadmill in the app: its connection, the notice before the belt starts, and what to do in a failure.
//! The rules of the belt are in `core`.

use crate::chooser::Pick;
use crate::connection::Connection;
use crate::controller::{App, Handle};
use crate::treadmills::{Search, give_help, help, why};
use crate::words::{self, decimal, tr};
use crate::{Notice, Notices, Role, view_model as view};
use midmari_adapters::audio::Cue;
use midmari_adapters::platform;
use midmari_adapters::treadmill::{Marker, News as MillNews, log};
use midmari_core::belt::sample::Sample;
use midmari_core::belt::{Command, Reason, Report, Trouble};
use midmari_core::session::{Event, State};
use midmari_core::treadmills::{self, Treadmill as Saved};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::time::Duration;

/// How often the rules look at a belt that starts, moves, or stops.
pub(crate) const LOOK: Duration = Duration::from_millis(250);
/// The longest wait for a stop to go out before the computer sleeps.
const FLUSH: Duration = Duration::from_secs(2);

/// The connection, and the search for more treadmills.
#[derive(Default)]
pub(crate) struct Mills {
    pub link: Connection,
    /// The ID of the one that a person chose, until they pick another walk. Without one, it is the default.
    pub chosen: Option<String>,
    /// The person chose to walk without a treadmill.
    pub without: bool,
    /// The routine that waits for a treadmill.
    pub pick: Option<Pick>,
    pub search: Search,
    /// The notice of a start and the trouble that a person sees, to notice a change.
    shown: (bool, Option<Trouble>),
    /// The file that a crash leaves behind while a belt moves, and whether it is there.
    pub marker: Option<Marker>,
    marked: bool,
    /// The last run of the app ended while its belt moved, and this one stops it.
    recovers: bool,
    /// The last note in the log.
    noted: (&'static str, Option<State>, Option<Trouble>),
}

/// What an answer to a trouble does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Retry,
    Start,
    Plain,
    Close,
    Still,
    /// Helps the person to make Bluetooth work.
    Help(Reason),
}

impl App {
    /// The treadmill of this session: the one that a person chose, or the default.
    pub fn treadmill(&self) -> Option<&Saved> {
        let all = &self.settings.treadmills;
        let chosen = self.mills.chosen.as_deref().and_then(|id| all.get(id));
        chosen.or_else(|| all.the_default())
    }

    /// Uses the belt with the settings of now.
    pub fn set_belt(&mut self) {
        let sample = self.mills.link.is_sample();
        let saved = self.treadmill();
        let highest = saved.map_or(treadmills::HIGHEST, |t| t.highest);
        let (known, range) = (saved.is_some(), saved.and_then(|t| t.range));
        self.belt.used = sample || known;
        self.belt.allow(highest);
        if let Some((lowest, fastest)) = range {
            self.belt.expect(lowest, fastest);
        }
    }

    /// Uses a treadmill without hardware. Its belt can move already.
    pub fn use_sample(&mut self, speed: f64, refuses: bool) {
        let mut sample = Sample::default();
        (sample.refuses_start, sample.speed, sample.target) = (refuses, speed, speed);
        let report = self.mills.link.use_sample(sample);
        self.set_belt();
        self.belt.hear(report, &mut self.session);
        self.show_all();
    }

    pub fn has_real_treadmill(&self) -> bool {
        self.mills.link.is_real()
    }

    /// Connects to the treadmill of a session that runs, when the routine needs it.
    pub fn connect_when_needed(&mut self) {
        // A press on Pause connects nothing: a session that waits for the person needs no treadmill.
        let runs = self.session.state == State::Running;
        if !runs || !self.session.routine.treadmill || self.mills.without {
            return;
        }
        if !self.belt.is_linked()
            && let Some(report) = self.mills.link.connect_sample()
        {
            return self.belt.hear(report, &mut self.session);
        }
        let right = self.mills.link.id() == self.treadmill().map(|t| &t.id);
        let busy = self.belt.is_linked() || self.mills.link.is_connecting();
        if !self.mills.link.is_sample() && !(right && busy) {
            self.connect_treadmill();
        }
    }

    pub fn connect_treadmill(&mut self) {
        if let Some(id) = self.treadmill().map(|t| t.id.clone()) {
            self.connect_to(id, false);
        }
    }

    /// Connects for a moment, to see whether a treadmill works and which speeds it has.
    pub fn test_treadmill(&mut self, id: String) {
        self.connect_to(id, true);
    }

    fn connect_to(&mut self, id: String, tests: bool) {
        if !self.outside {
            return;
        }
        // The connection that knows of a moving belt looks for it by itself.
        if !self.belt.is_still() {
            return;
        }
        if self.mills.link.id() != Some(&id) {
            self.belt.unlink();
            self.set_belt();
        }
        self.belt.dial();
        // The time of the checks would drive a real belt too fast.
        self.speed = 1.0;
        let app = Handle::of(self);
        self.mills.link.open(id, tests, false, app);
        self.show_settings();
    }

    /// Stops a belt that the last run of the app left moving, such as after a crash.
    pub fn recover_belt(&mut self) {
        let Some(id) = self.mills.marker.as_ref().and_then(Marker::read) else {
            return;
        };
        log::note("the last run ended while the belt moved");
        (self.mills.marked, self.mills.recovers) = (true, true);
        self.mills.chosen = Some(id.clone());
        self.set_belt();
        self.belt.doubt();
        if self.outside {
            let app = Handle::of(self);
            self.mills.link.open(id, false, true, app);
        } else {
            self.mills.link.dial(id, false);
        }
        self.after_belt();
    }

    /// Keeps the marker as long as the app can move the belt. A belt that a person started is theirs.
    fn mark_belt(&mut self, moves: bool) {
        if moves == self.mills.marked {
            return;
        }
        self.mills.marked = moves;
        self.mills.recovers &= moves;
        let id = self.mills.link.id();
        match (&self.mills.marker, id) {
            (Some(marker), Some(id)) if moves => marker.set(id),
            (Some(marker), _) if !moves => marker.clear(),
            _ => {}
        }
    }

    /// Ends the connection before the app does. This waits until a belt that the app moves is still.
    pub fn close_belt(&mut self) {
        let mills = std::mem::take(&mut self.mills);
        if mills.link.close()
            && let Some(marker) = mills.marker
        {
            marker.clear();
        }
    }

    pub fn hear_mill(&mut self, turn: u32, news: MillNews) {
        if turn != self.mills.link.turn() {
            return;
        }
        match news {
            MillNews::Found(_) | MillNews::Searched(_) => {}
            // For the belt, this is a connection that failed. The worker goes on when Bluetooth works.
            MillNews::Blocked(reason) => {
                return self.hear_mill(turn, MillNews::Report(Report::Gone(reason)));
            }
            MillNews::Unblocked => {
                self.mills.link.goes_on();
                self.belt.dial();
                self.show_notice();
            }
            MillNews::Report(report) => {
                match &report {
                    Report::Connected(range) => {
                        self.learn(*range.start(), *range.end());
                        let tested = self.mills.link.connected();
                        let trouble = matches!(self.belt.trouble(), Some(Trouble::NoTreadmill(_)));
                        if tested && !self.session.is_live() {
                            let name = self.mills.link.id();
                            let name = name.and_then(|id| self.settings.treadmills.get(id));
                            let name =
                                name.map_or_else(|| tr!("The treadmill"), |t| words::name(&t.name));
                            let (lowest, fastest) = (range.start(), range.end());
                            self.say(tr!(
                                "{0} is ready. Speed: {1} to {2} km/h",
                                name,
                                decimal(*lowest),
                                decimal(*fastest)
                            ));
                        } else if trouble && self.session.state == State::Paused {
                            self.say(tr!("Connected. Start when you're ready."));
                        }
                    }
                    Report::Gone(reason) => {
                        // After a loss with a moving belt, the connection comes back by itself.
                        if self.mills.link.gone(*reason) && self.session.state == State::Ready {
                            self.say(why(*reason));
                        }
                    }
                    _ => {
                        self.belt.hear(report, &mut self.session);
                        return self.after_belt();
                    }
                }
                self.belt.hear(report, &mut self.session);
                self.after_belt();
            }
        }
        self.show_settings();
    }

    /// Forgets a treadmill. The one of the session stays while its belt moves.
    pub fn remove_treadmill(&mut self, id: &str) {
        if self.treadmill().is_some_and(|t| t.id == id) {
            if !self.belt.is_still() {
                return;
            }
            if self.belt.follows(&self.session) {
                self.session.pause();
            }
            self.let_go();
        }
        self.settings.treadmills.remove(id);
        self.use_settings();
    }

    /// Forgets all of them. Gives the name of the one that stays, because its belt moves.
    pub fn remove_treadmills(&mut self) -> Option<String> {
        let all = self.settings.treadmills.list().iter();
        for id in all.map(|t| t.id.clone()).collect::<Vec<_>>() {
            self.remove_treadmill(&id);
        }
        let stays = self.settings.treadmills.list().first();
        stays.map(|t| t.name.clone())
    }

    /// Ends the connection. The belt is still.
    fn let_go(&mut self) {
        self.mills.link.forget();
        self.mills.chosen = None;
        self.belt.forget();
    }

    /// The time until the app lets the treadmill go, when it has one.
    pub fn next_parting(&self) -> Option<Duration> {
        let has = self.belt.is_linked() || self.mills.link.connects_for_session();
        let left = self.belt.parts_in(&self.session, !self.away.is_off());
        left.filter(|_| has).map(Duration::from_secs_f64)
    }

    /// A treadmill takes one connection. The app keeps it only while a session needs it, so another device can use it.
    pub fn part_when_free(&mut self) {
        if !self.next_parting().is_some_and(|left| left.is_zero()) {
            return;
        }
        self.belt.unlink();
        if self.mills.link.end() {
            log::note("no session runs with the treadmill, so the app lets it go");
        }
    }

    /// Changes the default. A session that already uses the old one keeps it.
    pub fn make_default(&mut self, id: &str) {
        if self.session.is_live() && self.mills.chosen.is_none() {
            self.mills.chosen = self.treadmill().map(|t| t.id.clone());
        }
        self.settings.treadmills.make_default(id);
        self.use_settings();
    }

    /// Saves what the connected belt can do.
    fn learn(&mut self, lowest: f64, fastest: f64) {
        let Some(id) = self.mills.link.id().cloned() else {
            return;
        };
        let before = self.settings.treadmills.clone();
        self.settings.treadmills.learn(&id, lowest, fastest);
        if self.settings.treadmills != before {
            self.use_settings();
        }
    }

    /// Moves the time of the session together with the belt.
    pub fn advance(&mut self, mut secs: f64) -> Vec<Event> {
        let mut events = Vec::new();
        if self.mills.link.is_sample() {
            while secs > 0.0 {
                let part = secs.min(LOOK.as_secs_f64());
                secs -= part;
                if let Some(report) = self.mills.link.advance_sample(part)
                    && self.belt.is_linked()
                {
                    self.belt.hear(report, &mut self.session);
                }
                events.extend(self.belt.advance(part, &mut self.session));
                self.pass_on();
            }
        } else {
            events = self.belt.advance(secs, &mut self.session);
            self.pass_on();
            if !self.mills.link.is_connecting() && self.belt.wants_connection(&self.session) {
                self.connect_treadmill();
            }
        }
        events
    }

    fn pass_on(&mut self) {
        loop {
            let commands = self.belt.take();
            if commands.is_empty() {
                return;
            }
            for command in commands {
                let real = self.has_real_treadmill();
                if real && matches!(command, Command::Start | Command::Speed(_)) {
                    self.mark_belt(true);
                }
                if let Some(answer) = self.mills.link.send(command) {
                    self.belt.hear(answer, &mut self.session);
                }
            }
        }
    }

    /// The belt answers to a command of a person at once, and not at the next second.
    pub fn after_belt(&mut self) {
        let before = (self.session.state, self.session.index);
        let events = self.belt.advance(0.0, &mut self.session);
        self.pass_on();
        self.follow_session();
        if self.belt.is_still() {
            self.mark_belt(false);
        } else if self.has_real_treadmill() && self.belt.is_ours() {
            self.mark_belt(true);
        }
        self.note_belt();
        let caution = self.belt.caution(&self.session);
        let now = (
            // A person who pressed start expects the belt already.
            caution.is_some_and(|c| !c.pressed),
            self.belt.trouble(),
        );
        if !events.is_empty() || before != (self.session.state, self.session.index) {
            self.show_all();
        }
        if now != self.mills.shown {
            let new_notice = now.0 && !self.mills.shown.0;
            let new_trouble = now.1.is_some() && now.1 != self.mills.shown.1;
            self.mills.shown = now;
            if new_notice {
                self.play(Cue::Prepare);
            }
            // A person near the belt has to see these, also when the window is closed.
            if !platform::OPENS_ITSELF && self.away.is_off() {
                if let Some(trouble) = now.1.filter(|_| new_trouble) {
                    let (title, text, ..) = self.trouble_words(trouble);
                    self.notify(&title, &text);
                } else if new_notice {
                    self.notify(
                        &tr!("Treadmill starting soon"),
                        &tr!("Step onto the belt within 10 seconds or press Pause."),
                    );
                }
            } else if (new_notice || new_trouble) && self.is_hidden() {
                self.open_window();
            }
            self.show_all();
        }
        self.show_notice();
        if self.mills.pick.is_some() {
            self.show_mills();
        }
        self.part_when_free();
    }

    /// Whether a belt needs the app all the time: the app moves it, or the session can start it at any moment.
    pub fn needs_the_app(&self) -> bool {
        let s = &self.session;
        self.belt.is_ours() || (self.belt.follows(s) && s.state == State::Running)
    }

    /// The app is not on the screen, and the system can stop it. The belt stops before anything else.
    pub fn leave_belt(&mut self) {
        let paused = self.belt.leave(&mut self.session);
        self.flush_belt();
        if paused {
            log::note("nobody watches the belt, so the walk paused");
            let title = tr!("{0} is paused", words::name(&self.session.routine.name));
            self.notify(
                &title,
                &tr!(
                    "Midmari couldn't keep running in the background, so the treadmill is stopping."
                ),
            );
        }
    }

    /// The app is on the screen again. The time that it missed passes first, so it moves no belt.
    pub fn return_to_belt(&mut self) {
        if self.belt.is_away() {
            self.catch_up();
            self.belt.come_back(&mut self.session);
            // "Paused" is on the screen now.
            if let Some(notifier) = &self.notifier {
                notifier.forget();
            }
        }
    }

    /// Notes each change of the belt, and why it does not move.
    fn note_belt(&mut self) {
        let s = &self.session;
        let now = (self.belt.why(s), Some(s.state), self.belt.trouble());
        if now != self.mills.noted {
            self.mills.noted = now;
            let (step, speed) = (s.index + 1, s.step().speed);
            log::note(&format!(
                "{}, {:?} at step {step}, speed {speed:?}, problem {:?}",
                now.0, s.state, now.2
            ));
        }
    }

    /// Whether a person can see the window. A phone can keep it while another app covers the screen.
    pub fn shows(&self, w: &crate::TimerWindow) -> bool {
        !self.away.is_off() && w.window().is_visible()
    }

    pub fn is_hidden(&self) -> bool {
        let window = self.window.upgrade();
        window.is_some_and(|w| !self.shows(&w))
    }

    /// Whether a person can start or go on now. A pause is always possible. Without it, the message on the screen says why.
    pub fn may_start(&self) -> bool {
        let running = self.session.state == State::Running;
        running || !(self.belt.is_blocked() && self.belt.follows(&self.session))
    }

    /// Sends the stop out before the computer sleeps.
    pub fn flush_belt(&mut self) {
        self.after_belt();
        self.mills.link.flush(FLUSH);
    }

    fn trouble_words(
        &self,
        trouble: Trouble,
    ) -> (
        SharedString,
        SharedString,
        SharedString,
        Vec<(SharedString, Act)>,
    ) {
        let plain = (tr!("Start without a treadmill"), Act::Plain);
        let ok = vec![(tr!("OK"), Act::Close)];
        let paused = self.session.state == State::Paused;
        let highest = self.belt.highest();
        let speed = self.belt.speed();
        let (title, text, more, acts): (SharedString, SharedString, SharedString, Vec<_>) =
            match trouble {
                Trouble::NoTreadmill(_) if self.mills.link.is_connecting() => (
                    SharedString::new(),
                    if paused {
                        tr!("Connecting takes a few seconds if your treadmill is on.")
                    } else {
                        tr!("Stay beside the belt. It starts when the app connects.")
                    },
                    SharedString::new(),
                    vec![plain],
                ),
                Trouble::NoTreadmill(Reason::NotFound | Reason::Lost) => (
                    tr!("Treadmill not found"),
                    tr!(
                        "Turn on your treadmill and stay nearby. Close the treadmill's own app, and Midmari on any other phone."
                    ),
                    SharedString::new(),
                    vec![(tr!("Try again"), Act::Retry), plain],
                ),
                Trouble::NoTreadmill(Reason::InUse) => (
                    tr!("Another app is using the treadmill"),
                    tr!("Close your treadmill's app on your phone, then try again."),
                    SharedString::new(),
                    vec![(tr!("Try again"), Act::Retry), plain],
                ),
                Trouble::NoTreadmill(Reason::Failed) => (
                    tr!("Bluetooth isn't working"),
                    tr!("Turn it off and on, then try again."),
                    SharedString::new(),
                    vec![(tr!("Try again"), Act::Retry), plain],
                ),
                Trouble::NoTreadmill(reason) => (
                    why(reason),
                    match reason {
                        Reason::NotAsked => tr!("Your system will ask for permission next."),
                        Reason::NotAllowed => tr!("Allow it in your system settings."),
                        _ => tr!("Turn on your treadmill. Midmari then connects automatically."),
                    },
                    SharedString::new(),
                    match help(reason) {
                        word if word.is_empty() => vec![plain],
                        word => vec![(word, Act::Help(reason)), plain],
                    },
                ),
                Trouble::DidNotStart => (
                    tr!("The treadmill didn't start"),
                    tr!("Midmari sent a stop command. Check the safety key, then try again."),
                    SharedString::new(),
                    vec![(tr!("Try again"), Act::Start), plain],
                ),
                Trouble::SpeedRefused(asked) => (
                    tr!("Couldn't set the treadmill speed"),
                    tr!(
                        "The treadmill couldn't switch to {0} km/h. It stays at {1} km/h until the next step.",
                        decimal(asked),
                        decimal(speed)
                    ),
                    SharedString::new(),
                    ok,
                ),
                Trouble::DoesNotStop => (
                    tr!("The belt isn't stopping. Press Stop on the treadmill"),
                    tr!("You can also pull the safety key."),
                    tr!("Midmari keeps sending stop commands until the treadmill stops."),
                    vec![],
                ),
                Trouble::Lost if self.belt.is_linked() => (
                    tr!("Stopping the treadmill"),
                    tr!("Reconnected. Stay off the belt until it stops."),
                    SharedString::new(),
                    vec![],
                ),
                Trouble::Lost if self.mills.link.failed() == Some(Reason::Off) => (
                    tr!("Bluetooth is off. Press Stop on the treadmill"),
                    tr!(
                        "The session is paused, but the app can't stop the treadmill until Bluetooth is on."
                    ),
                    SharedString::new(),
                    match help(Reason::Off) {
                        word if word.is_empty() => {
                            vec![(tr!("The treadmill has stopped"), Act::Still)]
                        }
                        word => vec![
                            (word, Act::Help(Reason::Off)),
                            (tr!("The treadmill has stopped"), Act::Still),
                        ],
                    },
                ),
                Trouble::Lost if self.mills.recovers => (
                    tr!("The belt may still be moving. Press Stop on the treadmill"),
                    tr!(
                        "Midmari closed during a walk. It will stop the treadmill when it reconnects."
                    ),
                    tr!("Connecting"),
                    vec![(tr!("The treadmill has stopped"), Act::Still)],
                ),
                Trouble::Lost => (
                    tr!("Treadmill disconnected. Press Stop on the treadmill"),
                    tr!("The session is paused, but the app can't stop the treadmill right now."),
                    tr!("Reconnecting"),
                    vec![(tr!("The treadmill has stopped"), Act::Still)],
                ),
                Trouble::Back if paused => (
                    tr!("Reconnected"),
                    tr!("The app stopped the treadmill. Resume when you're ready."),
                    SharedString::new(),
                    vec![(tr!("Resume"), Act::Start), (tr!("Not now"), Act::Close)],
                ),
                Trouble::Back => (
                    tr!("Reconnected"),
                    tr!("The app stopped the treadmill."),
                    SharedString::new(),
                    ok,
                ),
                Trouble::TooFast => (
                    tr!("The treadmill went over your maximum speed"),
                    tr!(
                        "The treadmill went over your maximum speed of {0} km/h. Midmari is stopping it.",
                        decimal(highest)
                    ),
                    SharedString::new(),
                    ok,
                ),
            };
        let title = if title.is_empty() {
            let name = self.treadmill().map(|m| words::name(&m.name));
            let name = name.unwrap_or_else(|| tr!("your treadmill"));
            tr!("Connecting to {0}", name)
        } else {
            title
        };
        (title, text, more, acts)
    }

    /// Shows what cannot wait: the belt first, and then a meeting.
    pub fn show_notice(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let s = &self.session;
        w.set_blocked(!self.may_start());
        let card = if let Some(trouble) = self.belt.trouble() {
            let (title, text, more, acts) = self.trouble_words(trouble);
            let answers: Vec<SharedString> = acts.into_iter().map(|(word, _)| word).collect();
            // The mini window has room for a few words.
            let brief = match trouble {
                Trouble::Lost if self.belt.is_linked() => SharedString::new(),
                Trouble::DoesNotStop | Trouble::Lost => tr!("Press Stop on the treadmill"),
                _ => SharedString::new(),
            };
            Notice {
                brief,
                kind: match trouble {
                    Trouble::Back => Notices::Back,
                    Trouble::NoTreadmill(_) if self.mills.link.is_connecting() => Notices::Connects,
                    _ => Notices::Trouble,
                },
                title,
                text,
                more,
                answers: ModelRc::new(VecModel::from(answers)),
                ..Default::default()
            }
        } else if let Some(caution) = self.belt.caution(s) {
            let step = &s.steps[caution.step];
            let speed = step
                .speed
                .unwrap_or_default()
                .min(*self.belt.speeds().end());
            let count = caution.secs.ceil();
            let title = if count > 0.0 {
                tr!("Treadmill starting soon")
            } else {
                tr!("Treadmill starting")
            };
            Notice {
                kind: Notices::Starts,
                count: if count > 0.0 {
                    format!("{count}").into()
                } else {
                    "".into()
                },
                left: (count / midmari_core::belt::NOTICE) as f32,
                title,
                text: tr!("{0} at {1} km/h", words::name(&step.name), decimal(speed)),
                role: view::role(step.kind),
                ..Default::default()
            }
        } else if let Some((title, text)) = self.reminder() {
            Notice {
                kind: Notices::Reminder,
                title,
                text,
                role: Role::Focus,
                ..Default::default()
            }
        } else {
            Notice::default()
        };
        if w.get_notice() != card {
            w.set_notice(card);
        }
    }

    pub fn answer_notice(&mut self, n: i32) {
        if self
            .window
            .upgrade()
            .is_some_and(|w| w.get_notice().kind == Notices::Reminder)
        {
            return self.close_reminder();
        }
        let Some(trouble) = self.belt.trouble() else {
            self.belt.not_yet(&mut self.session);
            self.show_all();
            return self.say(tr!(
                "The treadmill won't start on its own. Press Start when you're ready to walk."
            ));
        };
        let acts = self.trouble_words(trouble).3;
        let Some((_, act)) = acts.get(n as usize) else {
            return;
        };
        match act {
            Act::Close => self.belt.dismiss(),
            Act::Still => {
                self.belt.trust_still();
                // Nothing is left to stop, so the app does not look for this treadmill for ever.
                if self.mills.recovers {
                    self.mark_belt(false);
                    self.let_go();
                    self.set_belt();
                }
            }
            Act::Help(reason) => give_help(*reason),
            // The message stays, and says that the app looks for it.
            // One press looks for it and starts.
            Act::Retry if self.session.state != State::Running => self.toggle(),
            Act::Retry => self.connect_treadmill(),
            Act::Start => {
                self.belt.dismiss();
                self.toggle();
            }
            Act::Plain => {
                self.belt.run_without();
                // A session that waits for the connection runs already.
                if self.session.state != State::Running {
                    self.toggle();
                }
            }
        }
    }
}
