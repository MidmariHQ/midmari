//! One run of a routine, from start to finish or stop.

use crate::routine::{Kind, Routine, Scene, Step as Plan};
use std::ops::RangeInclusive;

/// The seconds that the wall clock may move further than the awake clock before it counts as sleep.
const SLEEP: f64 = 3.0;
/// A session that you stop earlier, in seconds, was only a try, and leaves no trace.
pub const SHORTEST: f64 = 60.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Ready,
    Running,
    Paused,
    /// The current step has not started, because it needs your start.
    Waiting,
    Finished,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    StepStarted,
    StepWaits,
    Finished,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    pub name: String,
    pub kind: Kind,
    pub secs: f64,
    pub speed: Option<f64>,
    pub scene: Scene,
    pub waits: bool,
    pub round: usize,
    /// The place of the step in its round. The prepare step and the final step have none.
    pub place: Option<usize>,
    /// The seconds that ran. The part of a step that you skip does not count.
    pub ran: f64,
    /// The meters that you walked in this step.
    pub meters: f64,
}

impl Step {
    fn new(routine: &Routine, plan: &Plan, round: usize, place: Option<usize>) -> Self {
        Self {
            name: plan.name.clone(),
            kind: plan.kind,
            secs: plan.secs,
            speed: routine.speed_of(plan),
            scene: routine.scene_of(plan),
            waits: plan.waits,
            round,
            place,
            ran: 0.0,
            meters: 0.0,
        }
    }
}

/// Every step of one run, in order.
fn expand(routine: &Routine) -> Vec<Step> {
    let rounds = routine.rounds.max(1);
    let mut steps = Vec::new();
    if routine.prepare > 0.0 {
        let plan = Plan {
            name: "Get ready".into(),
            kind: Kind::Prepare,
            secs: routine.prepare,
            speed: None,
            scene: Some(routine.scene_of(&routine.steps[0])),
            waits: false,
        };
        steps.push(Step::new(routine, &plan, 1, None));
    }
    for round in 1..=rounds {
        let round_steps = routine.steps.iter().enumerate();
        steps.extend(round_steps.map(|(place, plan)| Step::new(routine, plan, round, Some(place))));
    }
    if routine.skip_last_rest && steps.len() > 1 && steps[steps.len() - 1].kind == Kind::Rest {
        steps.pop();
    }
    if let Some(plan) = &routine.last {
        steps.push(Step::new(routine, plan, rounds, None));
    }
    steps
}

/// The seconds of these steps that ran, without the time to get ready.
pub fn worked(steps: &[Step]) -> f64 {
    let steps = steps.iter().filter(|s| s.kind != Kind::Prepare);
    steps.map(|s| s.ran).sum::<f64>() + 0.0
}

/// The seconds that the computer slept, from how far each clock moved. The awake clock stops during sleep.
pub fn slept(wall: f64, awake: f64) -> Option<f64> {
    (wall - awake > SLEEP).then_some(wall - awake)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Session {
    pub routine: Routine,
    pub steps: Vec<Step>,
    pub index: usize,
    pub left: f64,
    pub state: State,
}

impl Session {
    pub fn new(routine: Routine) -> Self {
        let steps = expand(&routine);
        let left = steps[0].secs;
        Self {
            routine,
            steps,
            index: 0,
            left,
            state: State::Ready,
        }
    }

    /// A session that did not reach its end, such as after a crash. It is paused, so no time passes before you come back.
    /// Without steps, or with a place that does not fit them, there is nothing to go on with.
    pub fn recover(routine: Routine, steps: Vec<Step>, index: usize, left: f64) -> Option<Self> {
        let step = steps.get(index)?;
        let left = left.clamp(0.0, step.secs);
        let state = if step.waits && step.ran == 0.0 && left == step.secs {
            State::Waiting
        } else {
            State::Paused
        };
        (left > 0.0).then_some(Self {
            routine,
            steps,
            index,
            left,
            state,
        })
    }

    pub fn step(&self) -> &Step {
        &self.steps[self.index]
    }

    pub fn total(&self) -> f64 {
        self.steps.iter().map(|s| s.secs).sum()
    }

    pub fn done(&self) -> f64 {
        self.steps[..self.index].iter().map(|s| s.secs).sum::<f64>() + self.step().secs - self.left
    }

    /// The seconds that ran. A skipped step counts only with the part of it that ran.
    pub fn ran(&self) -> f64 {
        self.steps.iter().map(|step| step.ran).sum()
    }

    /// The seconds that you spent in focus.
    pub fn focused(&self) -> f64 {
        let focus = self.steps.iter().filter(|s| s.kind == Kind::Focus);
        focus.map(|s| s.ran).sum::<f64>() + 0.0
    }

    /// The seconds that ran after the time to get ready.
    pub fn worked(&self) -> f64 {
        worked(&self.steps)
    }

    /// Whether the history keeps this session: it finished, or a minute of it ran.
    pub fn counts(&self) -> bool {
        let worked = self.worked();
        worked >= SHORTEST || (self.state == State::Finished && worked > 0.0)
    }

    pub fn is_live(&self) -> bool {
        matches!(self.state, State::Running | State::Paused | State::Waiting)
    }

    /// Start, pause, resume, or start again.
    pub fn toggle(&mut self) {
        match self.state {
            State::Ready | State::Paused | State::Waiting => self.state = State::Running,
            State::Running => self.state = State::Paused,
            State::Finished => {
                *self = Self::new(self.routine.clone());
                self.state = State::Running;
            }
        }
    }

    /// Pauses a running session, such as before the computer sleeps.
    pub fn pause(&mut self) -> bool {
        let runs = self.state == State::Running;
        if runs {
            self.state = State::Paused;
        }
        runs
    }

    /// Goes to the next step and starts it, also from a pause. A step that waits still waits for you.
    pub fn skip(&mut self) -> Option<Event> {
        self.is_live().then(|| {
            self.state = State::Running;
            self.go_to(self.index + 1)
        })
    }

    /// Restarts the step, or goes to the one before it during its first 3 seconds.
    pub fn back(&mut self) {
        if self.is_live() {
            let restart = self.step().secs - self.left > 3.0;
            self.go_to(if restart {
                self.index
            } else {
                self.index.saturating_sub(1)
            });
        }
    }

    pub fn add_minute(&mut self) {
        if self.is_live() {
            self.steps[self.index].secs += 60.0;
            self.left += 60.0;
        }
    }

    /// Changes the speed by tenths of a km/h, also for the same step in later rounds.
    /// The routine keeps its own speed. A step without a speed stays without one.
    pub fn change_speed(&mut self, tenths: i32, speeds: &RangeInclusive<f64>) -> bool {
        let Some(old) = self.step().speed.filter(|_| self.is_live()) else {
            return false;
        };
        // A belt never goes faster than its highest speed, so a change begins there.
        let old = old.clamp(*speeds.start(), *speeds.end());
        let new = ((old * 10.0).round() + f64::from(tenths)) / 10.0;
        let new = new.clamp(*speeds.start(), *speeds.end());
        if new != old {
            self.set_speed(new);
        }
        new != old
    }

    /// Takes a speed for this step, and for the same step in later rounds.
    pub fn set_speed(&mut self, speed: f64) {
        let place = self.step().place;
        for step in &mut self.steps[self.index..] {
            if step.place == place && step.speed.is_some() {
                step.speed = Some(speed);
            }
        }
    }

    /// Goes back to the moment before the start: a step that did not run waits for you, and one that ran is paused.
    pub fn hold(&mut self) {
        if self.state != State::Running {
            return;
        }
        self.state = if self.step().ran > 0.0 {
            State::Paused
        } else if self.steps.iter().all(|s| s.ran == 0.0) && self.index == 0 {
            State::Ready
        } else {
            State::Waiting
        };
    }

    /// The number of the 3-2-1 countdown before each change.
    pub fn countdown(&self) -> Option<u32> {
        let left = self.left.ceil();
        (self.state == State::Running && (1.0..=3.0).contains(&left)).then_some(left as u32)
    }

    pub fn advance(&mut self, mut secs: f64) -> Vec<Event> {
        let mut events = Vec::new();
        while self.state == State::Running && secs > 0.0 {
            let part = secs.min(self.left);
            self.steps[self.index].ran += part;
            if secs < self.left {
                self.left -= secs;
                break;
            }
            secs -= part;
            events.push(self.go_to(self.index + 1));
        }
        events
    }

    /// The changes that come without you, each with the seconds until then. `tell` sees the session as it is at that moment.
    pub fn ahead<T>(&self, mut tell: impl FnMut(&Self, Event) -> T) -> Vec<(f64, T)> {
        let (mut then, mut after) = (self.clone(), 0.0);
        let mut changes = Vec::new();
        while then.state == State::Running && then.left > 0.0 {
            after += then.left;
            for event in then.advance(then.left) {
                changes.push((after, tell(&then, event)));
            }
        }
        changes
    }

    pub fn meters(&self) -> f64 {
        // The sum of an empty list is -0.0, which would show as "-0 m".
        self.steps.iter().map(|s| s.meters).sum::<f64>() + 0.0
    }

    fn go_to(&mut self, index: usize) -> Event {
        if index >= self.steps.len() {
            self.index = self.steps.len() - 1;
            self.left = 0.0;
            self.state = State::Finished;
            return Event::Finished;
        }
        self.index = index;
        self.left = self.steps[index].secs;
        if self.steps[index].waits {
            self.state = State::Waiting;
            return Event::StepWaits;
        }
        if self.state == State::Waiting {
            self.state = State::Running;
        }
        Event::StepStarted
    }
}

#[cfg(test)]
mod tests {
    const SPEEDS: RangeInclusive<f64> = 1.0..=6.0;
    use super::*;
    use crate::routine::presets;
    use Kind::*;

    fn preset(name: &str) -> Routine {
        let mut all = presets().into_iter();
        all.find(|r| r.name == name).expect("the preset exists")
    }

    fn start(routine: Routine) -> Session {
        let mut s = Session::new(routine);
        s.toggle();
        s
    }

    fn running() -> Session {
        start(preset("Training"))
    }

    /// Interval walk with the fast step first, at this speed.
    fn walk(fast: f64, rounds: usize) -> Routine {
        let mut r = preset("Interval walk");
        r.steps.reverse();
        r.steps[0].speed = Some(fast);
        r.rounds = rounds;
        r
    }

    #[test]
    fn a_walk_starts_at_zero_meters() {
        assert_eq!(format!("{:.0}", running().meters()), "0");
    }

    #[test]
    fn training_lasts_16_minutes() {
        let mut s = running();
        assert_eq!(s.total(), 960.0);
        assert_eq!(s.advance(959.0).len(), 7);
        assert_eq!((s.index, s.left, s.state), (7, 1.0, State::Running));
        assert_eq!(s.advance(1.0), [Event::Finished]);
        assert_eq!(s.state, State::Finished);
        assert_eq!(s.focused(), 480.0);
    }

    #[test]
    fn a_paused_session_does_not_move() {
        let mut s = running();
        s.advance(10.0);
        s.toggle();
        assert!(s.advance(500.0).is_empty());
        assert_eq!(s.left, 110.0);
    }

    #[test]
    fn a_long_gap_crosses_several_steps() {
        let mut s = running();
        s.advance(250.0);
        assert_eq!((s.index, s.left, s.step().round), (2, 110.0, 2));
    }

    #[test]
    fn back_restarts_the_step_then_goes_to_the_one_before() {
        let mut s = running();
        s.advance(130.0);
        s.back();
        assert_eq!((s.index, s.left), (1, 120.0));
        s.back();
        assert_eq!(s.index, 0);
    }

    #[test]
    fn a_routine_can_get_ready_skip_its_last_rest_and_end_with_a_long_one() {
        let mut r = preset("Training");
        r.prepare = 10.0;
        r.skip_last_rest = true;
        r.last = Some(Plan {
            name: "Long rest".into(),
            secs: 900.0,
            ..r.steps[1].clone()
        });
        let s = Session::new(r);
        let kinds: Vec<Kind> = s.steps.iter().map(|x| x.kind).collect();
        assert_eq!(
            kinds,
            [Prepare, Focus, Rest, Focus, Rest, Focus, Rest, Focus, Rest]
        );
        assert_eq!(s.total(), 10.0 + 7.0 * 120.0 + 900.0);
        assert_eq!((s.steps[0].round, s.steps[8].round), (1, 4));
        assert_eq!(s.steps[8].name, "Long rest");
    }

    #[test]
    fn a_routine_with_one_rest_keeps_it() {
        let mut r = preset("Training");
        r.steps.remove(0);
        r.rounds = 1;
        r.skip_last_rest = true;
        assert_eq!(Session::new(r).steps.len(), 1);
    }

    #[test]
    fn a_step_can_wait_for_you() {
        let mut r = preset("Training");
        r.steps[1].waits = true;
        let mut s = start(r);
        assert_eq!(s.advance(500.0), [Event::StepWaits]);
        assert_eq!((s.index, s.left, s.state), (1, 120.0, State::Waiting));
        assert!(s.advance(500.0).is_empty(), "the time stands still");
        s.toggle();
        assert_eq!(s.advance(120.0), [Event::StepStarted]);
        assert_eq!((s.index, s.state), (2, State::Running));
    }

    #[test]
    fn a_skip_goes_on_from_a_step_that_waits() {
        let mut r = preset("Training");
        r.steps[1].waits = true;
        let mut s = start(r);
        assert_eq!(s.skip(), Some(Event::StepWaits));
        assert_eq!(s.skip(), Some(Event::StepStarted));
        assert_eq!((s.index, s.state), (2, State::Running));
    }

    #[test]
    fn a_skip_starts_the_next_step_of_a_paused_session() {
        let mut s = running();
        s.advance(10.0);
        s.toggle();
        assert_eq!(s.skip(), Some(Event::StepStarted));
        assert_eq!((s.index, s.left, s.state), (1, 120.0, State::Running));
    }

    #[test]
    fn only_time_that_ran_counts_as_focus() {
        let mut s = running();
        s.advance(30.0);
        s.skip();
        s.advance(60.0);
        assert_eq!(s.focused(), 30.0);
    }

    #[test]
    fn a_short_try_does_not_count() {
        let mut s = running();
        s.advance(59.0);
        assert!(!s.counts());
        s.advance(1.0);
        assert!(s.counts());
    }

    #[test]
    fn a_walk_counts_without_focus_and_the_time_to_get_ready_does_not() {
        let mut s = start(preset("Work and walk"));
        s.skip();
        s.advance(600.0);
        assert_eq!((s.focused(), s.counts()), (0.0, true));
        let mut routine = preset("Training");
        routine.prepare = 90.0;
        let mut s = start(routine);
        s.advance(120.0);
        assert!(!s.counts());
    }

    #[test]
    fn each_step_counts_down_from_three() {
        let mut s = running();
        s.advance(116.9);
        assert_eq!(s.countdown(), None);
        s.advance(0.2);
        assert_eq!(s.countdown(), Some(3));
        s.advance(2.0);
        assert_eq!(s.countdown(), Some(1));
        s.pause();
        assert_eq!(s.countdown(), None);
    }

    #[test]
    fn sleep_is_the_time_that_only_the_wall_clock_counts() {
        assert_eq!(slept(1.0, 1.0), None);
        assert_eq!(slept(3.0, 1.0), None);
        assert_eq!(slept(600.0, 1.0), Some(599.0));
        assert_eq!(slept(-3600.0, 1.0), None, "the clock went back");
    }

    #[test]
    fn a_pause_for_sleep_holds_only_a_running_session() {
        let mut s = running();
        assert!(s.pause());
        assert!(!s.pause());
        assert_eq!(s.state, State::Paused);
    }

    #[test]
    fn a_new_speed_holds_for_the_same_step_in_later_rounds() {
        let speeds = |s: &Session| s.steps.iter().filter_map(|x| x.speed).collect::<Vec<_>>();
        let mut s = Session::new(walk(5.9, 3));
        assert!(!s.change_speed(1, &SPEEDS), "the session has not started");
        s.toggle();
        s.advance(130.0);
        assert!(s.change_speed(1, &SPEEDS));
        assert_eq!(speeds(&s), [5.9, 3.1, 5.9, 3.1, 5.9, 3.1]);
        s.advance(110.0);
        assert!(s.change_speed(1, &SPEEDS));
        assert!(
            !s.change_speed(1, &SPEEDS),
            "the highest speed is the limit"
        );
        assert_eq!(speeds(&s), [5.9, 3.1, 6.0, 3.1, 6.0, 3.1]);
        s.change_speed(-100, &SPEEDS);
        assert_eq!(s.step().speed, Some(1.0));
        assert_eq!(s.routine.steps[0].speed, Some(5.9));
    }

    #[test]
    fn a_new_speed_leaves_another_step_with_the_same_name() {
        let mut r = walk(5.0, 2);
        r.steps[1].name = "Fast".into();
        let mut s = start(r);
        s.change_speed(1, &SPEEDS);
        assert_eq!((s.steps[1].speed, s.steps[2].speed), (Some(3.0), Some(5.1)));
    }

    #[test]
    fn a_new_speed_never_starts_a_still_belt() {
        let mut s = running();
        assert!(!s.change_speed(1, &SPEEDS));
        assert_eq!(s.step().speed, None);
    }

    #[test]
    fn a_routine_without_the_treadmill_has_no_speeds() {
        let mut r = walk(6.0, 1);
        r.treadmill = false;
        let s = Session::new(r);
        assert!(s.steps.iter().all(|x| x.speed.is_none()));
    }

    #[test]
    fn a_recovered_session_is_paused_where_it_was() {
        let mut s = running();
        s.add_minute();
        s.advance(200.0);
        let back = Session::recover(s.routine.clone(), s.steps.clone(), s.index, s.left);
        let mut back = back.expect("the session goes on");
        assert_eq!((back.state, back.left), (State::Paused, 100.0));
        assert_eq!((back.total(), back.focused()), (1020.0, 180.0));
        assert!(
            back.advance(60.0).is_empty(),
            "no time passed while the app was gone"
        );
        back.toggle();
        assert_eq!(back.advance(100.0), [Event::StepStarted]);
    }

    #[test]
    fn a_recovered_step_that_waited_still_waits() {
        let mut r = preset("Training");
        r.steps[1].waits = true;
        let mut s = start(r);
        s.advance(120.0);
        let back = Session::recover(s.routine, s.steps, s.index, s.left);
        assert_eq!(back.map(|b| b.state), Some(State::Waiting));
    }

    #[test]
    fn nothing_comes_back_from_a_broken_record() {
        let s = running();
        assert!(Session::recover(s.routine.clone(), vec![], 0, 5.0).is_none());
        assert!(Session::recover(s.routine.clone(), s.steps.clone(), 8, 5.0).is_none());
        assert!(Session::recover(s.routine, s.steps, 7, 0.0).is_none());
    }

    #[test]
    fn the_changes_ahead_have_their_times() {
        let mut s = running();
        s.advance(30.0);
        let ahead = s.ahead(|then, event| (then.index, event));
        let times: Vec<f64> = ahead.iter().map(|(after, _)| *after).collect();
        assert_eq!(
            times,
            [90.0, 210.0, 330.0, 450.0, 570.0, 690.0, 810.0, 930.0]
        );
        assert_eq!(ahead[0].1, (1, Event::StepStarted));
        assert_eq!(ahead[7].1, (7, Event::Finished));
        assert_eq!((s.index, s.left), (0, 90.0), "the session itself stays");
        let focused = s.ahead(|then, _| then.focused());
        assert_eq!(focused[7].1, 480.0);
    }

    #[test]
    fn nothing_is_ahead_of_a_step_that_waits_or_a_pause() {
        let mut r = preset("Training");
        r.steps[1].waits = true;
        let mut s = start(r);
        assert_eq!(s.ahead(|_, event| event), [(120.0, Event::StepWaits)]);
        s.pause();
        assert!(s.ahead(|_, event| event).is_empty());
    }

    #[test]
    fn an_added_minute_makes_the_session_longer() {
        let mut s = running();
        s.add_minute();
        assert_eq!((s.left, s.total()), (180.0, 1020.0));
    }
}
