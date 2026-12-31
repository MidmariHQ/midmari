//! What a person may change in a routine, and the limits.

use crate::routine::{Category, Kind, Routine, Scene, Sound, Step};
use crate::session::Session;
use std::ops::RangeInclusive;

/// The seconds that a step may last.
pub const LENGTHS: std::ops::RangeInclusive<f64> = 5.0..=10_800.0;
pub const MOST_ROUNDS: usize = 99;
/// More than any routine of a person has, so a file from outside cannot fill the screen.
const MOST_STEPS: usize = 200;
/// Every speed that a treadmill can have. The limits of the connected one come after it.
const SPEEDS: RangeInclusive<f64> = 0.1..=30.0;
pub const PREPARE: f64 = 10.0;
const LONG_REST: f64 = 900.0;

/// The next length for one press of plus or minus. A short step changes by less than a long one.
pub fn next_length(secs: f64, up: bool) -> f64 {
    let step = |border: f64| secs < border || (secs == border && !up);
    let change = if step(60.0) {
        5.0
    } else if step(300.0) {
        15.0
    } else {
        60.0
    };
    limit_length(if up { secs + change } else { secs - change })
}

pub fn limit_length(secs: f64) -> f64 {
    secs.clamp(*LENGTHS.start(), *LENGTHS.end())
}

pub fn limit_speed(speed: f64, speeds: &RangeInclusive<f64>) -> f64 {
    ((speed * 10.0).round() / 10.0).clamp(*speeds.start(), *speeds.end())
}

fn fresh(kind: Kind) -> Step {
    let (name, secs) = match kind {
        Kind::Focus => ("Focus", 120.0),
        _ => ("Rest", 60.0),
    };
    Step {
        name: name.into(),
        kind,
        secs,
        speed: None,
        scene: None,
        waits: false,
    }
}

impl Routine {
    pub fn fresh(id: String, sound: Sound, scene: Scene) -> Self {
        Self {
            id,
            name: "New routine".into(),
            category: Category::Training,
            steps: vec![fresh(Kind::Focus), fresh(Kind::Rest)],
            rounds: 4,
            prepare: 0.0,
            last: None,
            skip_last_rest: false,
            sound,
            scene,
            treadmill: false,
            slack: false,
            preset: false,
        }
    }

    /// A copy under another name, so the first one stays as it is.
    pub fn copy(&self, id: String, name: String) -> Self {
        Self {
            id,
            name,
            preset: false,
            ..self.clone()
        }
    }

    /// For another person. A picture or a sound of this one is not on their device, and Slack is their own choice.
    pub fn to_send(&self, id: String) -> Self {
        let own = |scene: Scene| matches!(scene, Scene::Own(_));
        let mut sent = self.copy(id, self.name.clone());
        sent.slack = false;
        if own(sent.scene) {
            sent.scene = Scene::Plain;
        }
        if matches!(sent.sound, Sound::Own(_)) {
            sent.sound = Sound::Bell;
        }
        for step in sent.steps.iter_mut().chain(&mut sent.last) {
            step.scene = step.scene.filter(|scene| !own(*scene));
        }
        sent.tidy();
        sent
    }

    pub fn total(&self) -> f64 {
        Session::new(self.clone()).total()
    }

    pub fn set_rounds(&mut self, rounds: usize) {
        self.rounds = rounds.clamp(1, MOST_ROUNDS);
    }

    /// Takes the number of rounds that comes nearest to this time.
    pub fn set_total(&mut self, secs: f64) {
        let one: f64 = self.steps.iter().map(|s| s.secs).sum();
        let around = self.total() - one * self.rounds as f64;
        self.set_rounds(((secs - around) / one).round().max(1.0) as usize);
    }

    /// Focus and rest take turns.
    pub fn add_step(&mut self) {
        let after = self.steps.last().map(|s| s.kind);
        self.steps.push(fresh(if after == Some(Kind::Focus) {
            Kind::Rest
        } else {
            Kind::Focus
        }));
    }

    /// A routine keeps at least one step.
    pub fn remove_step(&mut self, place: usize) {
        if self.steps.len() > 1 && place < self.steps.len() {
            self.steps.remove(place);
        }
    }

    pub fn move_step(&mut self, place: usize, down: bool) {
        let other = if down {
            place + 1
        } else {
            place.wrapping_sub(1)
        };
        if place < self.steps.len() && other < self.steps.len() {
            self.steps.swap(place, other);
        }
    }

    /// Changes the kind of a step. A name that only says the old kind changes with it.
    pub fn set_kind(&mut self, place: usize, kind: Kind) {
        let step = &mut self.steps[place];
        if step.name == fresh(step.kind).name {
            step.name = fresh(kind).name;
        }
        step.kind = kind;
    }

    /// Uses the treadmill or not. The first time, the steps get speeds that suit the category.
    pub fn use_treadmill(&mut self, on: bool) {
        self.treadmill = on;
        if !on || self.steps.iter().any(|s| s.speed.is_some()) {
            return;
        }
        for step in &mut self.steps {
            step.speed = match (self.category, step.kind) {
                (Category::Training, Kind::Focus) => Some(6.0),
                (Category::Training, _) => Some(3.0),
                (_, Kind::Rest) => Some(4.5),
                _ => None,
            };
        }
    }

    /// Lets the belt move in a step, or not.
    pub fn move_belt(&mut self, place: usize, on: bool) {
        let step = &mut self.steps[place];
        let speed = if step.kind == Kind::Focus { 6.0 } else { 4.5 };
        step.speed = on.then_some(speed);
    }

    pub fn end_with_long_rest(&mut self, on: bool) {
        self.last = on.then(|| Step {
            name: "Long rest".into(),
            secs: LONG_REST,
            ..fresh(Kind::Rest)
        });
    }

    /// Brings a routine from outside of the app into its limits.
    pub fn limit(&mut self) {
        self.set_rounds(self.rounds);
        self.prepare = self.prepare.clamp(0.0, *LENGTHS.end());
        self.steps.truncate(MOST_STEPS);
        for step in self.steps.iter_mut().chain(&mut self.last) {
            step.secs = limit_length(step.secs);
            step.speed = step.speed.map(|speed| limit_speed(speed, &SPEEDS));
        }
        self.tidy();
    }

    /// Ready to save: no spaces around a name, and no step without one.
    pub fn tidy(&mut self) {
        self.name = self.name.trim().into();
        for step in &mut self.steps {
            step.name = step.name.trim().into();
            if step.name.is_empty() {
                step.name = fresh(step.kind).name;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routine::presets;

    fn new() -> Routine {
        Routine::fresh("1".into(), Sound::Bell, Scene::Plain)
    }

    #[test]
    fn a_short_step_changes_by_less() {
        assert_eq!(next_length(30.0, true), 35.0);
        assert_eq!(next_length(60.0, false), 55.0);
        assert_eq!(next_length(60.0, true), 75.0);
        assert_eq!(next_length(300.0, true), 360.0);
        assert_eq!(next_length(5.0, false), 5.0);
        assert_eq!(next_length(10_800.0, true), 10_800.0);
    }

    #[test]
    fn a_total_time_gives_the_nearest_number_of_rounds() {
        let mut r = new();
        r.set_total(960.0);
        assert_eq!((r.rounds, r.total()), (5, 900.0));
        r.prepare = PREPARE;
        r.set_total(550.0);
        assert_eq!((r.rounds, r.total()), (3, 550.0));
        r.set_total(1.0);
        assert_eq!(r.rounds, 1);
        r.set_total(1e9);
        assert_eq!(r.rounds, MOST_ROUNDS);
    }

    #[test]
    fn steps_take_turns_and_one_always_stays() {
        let mut r = new();
        r.add_step();
        assert_eq!(r.steps[2].kind, Kind::Focus);
        r.move_step(0, false);
        r.move_step(2, true);
        r.move_step(0, true);
        assert_eq!(r.steps[0].kind, Kind::Rest);
        for _ in 0..5 {
            r.remove_step(0);
        }
        assert_eq!(r.steps.len(), 1);
    }

    #[test]
    fn a_name_that_a_person_chose_stays() {
        let mut r = new();
        r.set_kind(0, Kind::Rest);
        assert_eq!(r.steps[0].name, "Rest");
        r.steps[1].name = "Breathe".into();
        r.set_kind(1, Kind::Focus);
        assert_eq!(r.steps[1].name, "Breathe");
        r.steps[1].name = "  ".into();
        r.tidy();
        assert_eq!(r.steps[1].name, "Focus");
    }

    #[test]
    fn the_treadmill_brings_speeds_and_keeps_them() {
        let mut r = new();
        r.category = Category::Work;
        r.use_treadmill(true);
        assert_eq!((r.steps[0].speed, r.steps[1].speed), (None, Some(4.5)));
        r.steps[1].speed = Some(3.2);
        r.use_treadmill(false);
        r.use_treadmill(true);
        assert_eq!(r.steps[1].speed, Some(3.2));
    }

    #[test]
    fn a_copy_of_a_preset_is_yours() {
        let copy = presets()[0].copy("7".into(), "My training".into());
        assert_eq!((copy.name.as_str(), copy.preset), ("My training", false));
        assert_eq!(copy.steps, presets()[0].steps);
    }
}
