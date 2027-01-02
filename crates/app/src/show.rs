//! Shows the session on the timer screen and in the tray. Each part is drawn only when it changes.

use crate::clock::Moment;
use crate::controller::App;
use crate::treadmill::LOOK;
use crate::words::{self, decimal, name, tr};
use crate::{Theme, TimerWindow, tray, view_model as view};
use midmari_core::routine::Kind;
use midmari_core::session::State;
use slint::{ComponentHandle, Model, ModelRc, SharedString, TimerMode, VecModel};
use std::time::{Duration, Instant};

/// Pictures a second for the fine lines around the ring, and for a scene.
pub(crate) const LINES: f64 = 2.0;
pub(crate) const SCENE: f64 = 20.0;
/// Pictures a second while the digits roll, and the seconds a roll takes.
const ROLL: f64 = 30.0;
const ROLL_SECS: f64 = 0.16;
/// How long a message stays.
const NOTE: Duration = Duration::from_secs(6);

impl App {
    /// Minutes after midnight, on the clock on the wall.
    pub fn now(&self) -> f64 {
        self.moment().minute
    }

    pub fn moment(&self) -> Moment {
        match self.fixed_now {
            Some(start) => Moment {
                unix: 1_798_527_600,
                day: 20_816,
                minute: start + self.session.done() / 60.0,
            },
            None => Moment::now(),
        }
    }

    /// When the session ends, in minutes after midnight, if nothing holds it.
    pub fn end(&self) -> f64 {
        self.now() + (self.session.total() - self.session.done()) / 60.0
    }

    /// Shows everything again: after a command, or when a step changes.
    pub fn show_all(&mut self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let s = &self.session;
        let step = s.step();
        let finished = s.state == State::Finished;
        w.set_ready(s.state == State::Ready);
        w.set_running(s.state == State::Running);
        w.set_paused(s.state == State::Paused);
        w.set_finished(finished);
        w.set_waiting(s.state == State::Waiting);
        w.set_role(view::role(if finished { Kind::Focus } else { step.kind }));
        w.set_routine(name(&s.routine.name));
        let rounds = s.routine.rounds;
        let mut info = vec![view::span(s.total())];
        if rounds > 1 {
            info.push(words::rounds(rounds));
        }
        let task = self.find_task(self.task.as_deref());
        info.extend(task.map(|t| tr!("for {0}", t.name)));
        w.set_routine_info(words::list(info));
        w.set_step(match s.state {
            State::Finished => tr!("Session finished"),
            State::Paused => tr!("Paused"),
            _ => name(&step.name),
        });
        w.set_action(match s.state {
            State::Ready => tr!("Start"),
            State::Running => tr!("Pause"),
            State::Paused => tr!("Resume"),
            State::Waiting => tr!("Start {0}", name(&step.name)),
            State::Finished => tr!("Start again"),
        });
        let ends = tr!("Ends {0}", view::clock(self.end()));
        let round = tr!("Round {0} of {1}", step.round, rounds);
        w.set_walk(!finished && step.speed.is_some() && self.belt.follows(s));
        w.set_lap_marks(view::marks().into());
        let speed = self.belt.speed_of(s, s.index).unwrap_or_default();
        w.set_speed(tr!("{0} km/h", decimal(speed)));
        // Without a connected treadmill, a person still walks in a step with a speed.
        let moves = self
            .belt
            .speed_of(s, s.index)
            .filter(|_| s.routine.treadmill);
        w.set_pose(view::pose(s, moves));
        w.set_slowest(speed <= *self.belt.speeds().start());
        w.set_fastest(speed >= *self.belt.speeds().end());
        w.set_note("".into());
        w.set_ends("".into());
        if !w.get_walk() {
            w.set_line1(match (finished, rounds > 1) {
                (true, _) => tr!("{0} of focus", view::span(s.focused())),
                _ if s.state == State::Waiting => tr!("Waiting for you"),
                (_, false) => ends,
                (_, true) => {
                    w.set_ends(ends);
                    round
                }
            });
        }
        let next = match s.state {
            State::Finished => match self.my_day().next(self.now()) {
                Some((next, at)) => tr!("{0} is at {1}.", name(next), view::clock(at)),
                None => "".into(),
            },
            State::Ready => tr!(
                "Starts with {0} for {1}",
                name(&step.name),
                view::short(step.secs)
            ),
            _ => view::next_of(s, &self.belt),
        };
        let next = if self.belt.holds(s) && self.belt.caution(s).is_none() {
            tr!("Waiting for the treadmill")
        } else {
            next
        };
        w.set_next(next);
        w.set_dots(if finished { 0 } else { view::dots(s) as i32 });
        w.set_round(step.round as i32);
        w.set_arcs(ModelRc::new(VecModel::from(view::ring(s).arcs)));
        self.show_today(&w);
        self.show_time(false);
        self.show_tray();
        self.show_scene();
        self.sound_scene();
        self.hold_awake();
    }

    /// The tray changes only when its words or its mark change, because each change builds it again.
    pub fn show_tray(&self) {
        let Some(tray) = &self.tray else { return };
        let s = &self.session;
        let live = s.is_live();
        tray.set_time(tray::time(s));
        let (step, left) = (name(&s.step().name), tray::left(s));
        let line1 = if s.state == State::Paused {
            tr!("Paused: {0}, {1}", step, left)
        } else {
            words::list([step, left])
        };
        let mut line2 = vec![name(&s.routine.name)];
        if s.routine.rounds > 1 {
            line2.push(tr!("round {0} of {1}", s.step().round, s.routine.rounds));
        }
        if s.state == State::Running {
            line2.push(tr!("ends {0}", view::clock(self.end())));
        }
        let line2 = words::list(line2);
        let news = [
            tray.get_line1() != line1.as_str(),
            tray.get_line2() != line2.as_str(),
            tray.get_live() != live,
        ];
        tray.set_line1(line1);
        tray.set_line2(line2);
        tray.set_live(live);
        tray.set_awake(self.settings.keep_awake);
        // The mark has 60 steps, one for each picture that a person can tell from the one before.
        if news.contains(&true) || (s.done() / s.total() * 60.0).fract() < 60.0 / s.total() {
            tray.set_white(tray::mark(s, true));
            tray.set_black(tray::mark(s, false));
        }
        let action = match s.state {
            State::Ready | State::Finished => tr!("Start {0}", name(&s.routine.name)),
            State::Running => tr!("Pause"),
            State::Paused => tr!("Resume"),
            State::Waiting => tr!("Start {0}", name(&s.step().name)),
        };
        tray.set_action(action);
        if !live {
            let names: Vec<SharedString> = self
                .others()
                .into_iter()
                .map(|k| name(&self.routines[k].name))
                .collect();
            tray.set_others(ModelRc::new(VecModel::from(names)));
        }
    }

    /// Shows only what the time changes.
    pub fn show_time(&mut self, roll: bool) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let s = &self.session;
        let digits = view::digits(if s.state == State::Finished {
            // A countdown rounds up. Time that passed does not, as in the line under it.
            s.ran().round()
        } else {
            s.left
        });
        let less = w.global::<Theme>().get_less_motion();
        let new_second = digits != self.digits;
        if new_second {
            self.rolling = (roll && self.speed < 10.0 && !less && !w.get_mini()).then(Instant::now);
            w.set_roll_count(w.get_roll_count() + 1);
            self.digits = digits.clone();
        }
        let rolled = self.rolling.map_or(1.0, |start| {
            // The first picture already shows one part of the way.
            let part = (start.elapsed().as_secs_f64() + 1.0 / ROLL) / ROLL_SECS;
            1.0 - (1.0 - part.min(1.0)).powi(3)
        });
        if rolled >= 1.0 {
            self.rolling = None;
        }
        w.set_rolled(rolled as f32);
        let [m1, m2, s1, s2] = digits;
        w.set_m1(m1.into());
        w.set_m2(m2.into());
        w.set_s1(s1.into());
        w.set_s2(s2.into());
        if w.get_scene() && w.get_home() {
            w.set_phase((s.done() / self.speed) as f32);
        }
        // The ring and its lines are kept as a picture, so they change only at their own rate.
        let since = (s.done() - self.ring_at) / self.speed;
        if !roll || new_second || since > 0.95 / self.ring_rate(&w) {
            self.show_ring(&w);
        }
    }

    /// Pictures a second for the ring: half a pixel of the dot, or the next picture of the lines.
    pub fn ring_rate(&self, w: &TimerWindow) -> f64 {
        if !self.shows(w) {
            return 1.0;
        }
        let s = &self.session;
        let ring = view::ring(s);
        let radius = f64::from(w.get_ring_size()) * 0.425;
        let pixels =
            (ring.dot_to - ring.dot_from).to_radians() * radius / s.step().secs * self.speed;
        let still = w.get_mini() || w.global::<Theme>().get_less_motion();
        (pixels * 2.0).max(if still { 1.0 } else { self.lines })
    }

    pub fn show_ring(&mut self, w: &TimerWindow) {
        let s = &self.session;
        self.ring_at = s.done();
        let ring = view::ring(s);
        w.set_dot(ring.dot as f32);
        w.set_dot_from(ring.dot_from as f32);
        let seconds = s.done() / self.speed;
        // The glow breathes in steps too small to see, at moments when the window redraws anyway.
        if !w.global::<Theme>().get_less_motion() {
            w.set_breath((0.875 + 0.125 * (seconds / 14.0 * std::f64::consts::TAU).cos()) as f32);
        }
        if !w.get_mini() {
            for (k, line) in view::waves(seconds / 2.6).into_iter().enumerate() {
                self.waves.set_row_data(k, line.into());
            }
        }
        if w.get_walk() {
            // Whole meters: the track is drawn again only when the lit part grows enough to see.
            let meters = s.meters().floor();
            let speed = self.belt.speed();
            let line = format!(
                "{}    {}",
                tr!("{0} km/h", decimal(speed)),
                tr!("Lap {0}", (meters / 400.0).floor() + 1.0)
            );
            if w.get_line1() != line.as_str() {
                w.set_line1(line.into());
            }
            let covered = tr!("{0} m", meters % 400.0);
            if w.get_lap_meters() != covered.as_str() {
                w.set_lap_meters(covered);
                let [focus, rest] = view::lap(s.steps.iter().map(|x| (x.kind, x.meters)));
                w.set_lap_focus(focus.into());
                w.set_lap_rest(rest.into());
            }
        }
        let start = if s.state == State::Ready {
            self.now()
        } else {
            self.start()
        };
        w.set_now(view::in_day(self.now().floor(), start) as f32);
    }

    /// Shows a short message. On the timer, it takes the place of the next step.
    pub fn say(&mut self, note: SharedString) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        self.undo = None;
        let home = w.get_home();
        w.set_note(if home { note.clone() } else { "".into() });
        w.set_toast(if home { "".into() } else { note });
        w.set_toast_word("".into());
        self.clear_later();
    }

    /// Shows a message with a button.
    pub fn offer(
        &mut self,
        text: SharedString,
        word: SharedString,
        action: impl FnOnce(&mut App) + 'static,
    ) {
        if let Some(w) = self.window.upgrade() {
            self.undo = Some(Box::new(action));
            w.set_toast(text);
            w.set_toast_word(word);
            self.clear_later();
        }
    }

    /// Runs the action of the message, and takes the message away.
    pub fn act(&mut self) {
        if let Some(w) = self.window.upgrade() {
            w.set_toast("".into());
        }
        if let Some(action) = self.undo.take() {
            action(self);
        }
    }

    /// Takes a message with a button away, because its action does not fit any more.
    pub fn drop_offer(&mut self) {
        if self.undo.take().is_some()
            && let Some(w) = self.window.upgrade()
        {
            w.set_toast("".into());
        }
    }

    fn clear_later(&self) {
        let weak = self.window.clone();
        self.note.start(TimerMode::SingleShot, NOTE, move || {
            if let Some(w) = weak.upgrade() {
                w.set_note("".into());
                w.set_toast("".into());
            }
        });
    }

    /// The routines in the menu of the window.
    pub fn show_menu(&self) {
        if let Some(w) = self.window.upgrade() {
            let names = self.routines.iter().map(|r| name(&r.name));
            w.set_routines(ModelRc::new(VecModel::from(names.collect::<Vec<_>>())));
        }
    }

    pub fn visit(&mut self, screen: i32) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let before = w.get_screen();
        if before != screen {
            // Each screen opens at its start, so nothing of the last visit is in the way.
            match before {
                1 => self.leave_day(),
                2 => self.leave_routines(),
                3 => self.leave_stats(),
                _ => {}
            }
        }
        w.set_screen(screen);
        match screen {
            0 => self.show_all(),
            1 => self.show_my_day(),
            2 => self.show_routines(),
            3 => self.show_stats(),
            _ => {}
        }
    }

    pub fn play_intro(&self) {
        if let Some(w) = self.window.upgrade() {
            w.set_intro_count(w.get_intro_count() + 1);
        }
    }

    /// The time until something changes: the picture, the belt, or the day.
    pub fn next_wake(&self) -> Option<Duration> {
        let wake = self.next_picture();
        // The rules of the belt look at the time more often than the screen.
        let s = &self.session;
        let belt = self.belt.is_busy() || self.belt.holds(s) || self.belt.caution(s).is_some();
        let belt = belt.then_some(LOOK);
        let parting = self.next_parting();
        let others = belt.into_iter().chain(parting).chain(self.next_in_day());
        wake.into_iter().chain(others).min()
    }

    fn next_picture(&self) -> Option<Duration> {
        let w = self.window.upgrade()?;
        if self.session.state != State::Running {
            let moves = self.shows(&w) && self.session.state != State::Finished;
            // Just after the next full minute, when the clock changes.
            let to_minute = 60.0 - self.now().fract() * 60.0;
            return (moves && self.fixed_now.is_none())
                .then(|| Duration::from_secs_f64(to_minute + 0.05));
        }
        let still = w.global::<Theme>().get_less_motion() || w.get_saves_battery();
        let moving = self.shows(&w) && w.get_home() && !still;
        let scene = if moving && w.get_scene() {
            self.scene
        } else {
            1.0
        };
        let per_second = (self.ring_rate(&w).max(scene) / self.speed)
            .ceil()
            .clamp(1.0, 30.0 / self.speed.min(30.0));
        let to_next = (self.session.left * per_second).fract() / per_second / self.speed;
        let mut gap = if to_next < 0.004 {
            1.0 / per_second / self.speed
        } else {
            to_next
        };
        if self.rolling.is_some() {
            gap = gap.min(1.0 / ROLL);
        }
        Some(Duration::from_secs_f64((gap + 0.002).max(1.0 / 30.0)))
    }
}
