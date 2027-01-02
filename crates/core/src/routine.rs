//! What a person can run: timed steps, repeated for a number of rounds.

use Category::{Study, Training, Work};
use Kind::{Focus, Rest};
use Scene::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Prepare,
    Focus,
    Rest,
}

/// The area that a routine or a task belongs to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Category {
    Training,
    Work,
    Study,
}

/// The voice of the alerts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound {
    Bell,
    Whistle,
    SoftChime,
    /// A file of a person. It can be deleted, and then it is the bell.
    Own(OwnId),
}

/// The number of something that a person added.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OwnId(pub u128);

/// The picture behind the ring.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scene {
    /// No picture, only the glow.
    Plain,
    RainyRoom,
    SnowyBlossoms,
    AutumnForest,
    LanternNight,
    DesertStars,
    NightTrain,
    UnderTheSea,
    QuietBeach,
    NorthernLights,
    EveningHills,
    RamadanNight,
    /// One that a person made. It can be deleted while a routine still names it.
    Own(OwnId),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    pub name: String,
    pub kind: Kind,
    pub secs: f64,
    /// The speed of the belt in km/h. Without one, you do not walk.
    pub speed: Option<f64>,
    /// Without one, the step has the scene of the routine.
    pub scene: Option<Scene>,
    /// The step starts only when you say so.
    pub waits: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Routine {
    /// It stays the same when the name changes.
    pub id: String,
    pub name: String,
    pub category: Category,
    /// The steps of one round. There is at least one.
    pub steps: Vec<Step>,
    pub rounds: usize,
    /// The seconds to get ready before the first round, or zero.
    pub prepare: f64,
    /// One step after the last round, such as a long rest.
    pub last: Option<Step>,
    pub skip_last_rest: bool,
    pub sound: Sound,
    pub scene: Scene,
    /// The belt follows the session. The steps keep their speeds while this is off.
    pub treadmill: bool,
    /// Slack shows that you focus.
    pub slack: bool,
    /// It is as it came with the app, so its scene and its sound follow the settings.
    pub preset: bool,
}

fn step(name: &str, kind: Kind, secs: f64) -> Step {
    Step {
        name: name.into(),
        kind,
        secs,
        speed: None,
        scene: None,
        waits: false,
    }
}

fn walk(name: &str, kind: Kind, secs: f64, speed: f64) -> Step {
    Step {
        speed: Some(speed),
        ..step(name, kind, secs)
    }
}

fn preset(
    name: &str,
    category: Category,
    rounds: usize,
    scene: Scene,
    steps: Vec<Step>,
) -> Routine {
    Routine {
        id: format!("preset-{}", name.to_lowercase().replace(' ', "-")),
        name: name.into(),
        category,
        treadmill: steps.iter().any(|s| s.speed.is_some()),
        slack: false,
        steps,
        rounds,
        prepare: 0.0,
        last: None,
        skip_last_rest: false,
        sound: Sound::Bell,
        scene,
        preset: true,
    }
}

impl Routine {
    /// The scene of a step: its own, or the one of the routine. A walk has a landscape.
    pub fn scene_of(&self, step: &Step) -> Scene {
        match step.scene {
            Some(scene) => scene,
            None if self.speed_of(step).is_some() => EveningHills,
            None => self.scene,
        }
    }

    /// The speed counts only while the routine uses the treadmill.
    /// The sound of this routine. A choice for all presets comes before the sound of a preset.
    pub fn sound_with(&self, choice: Option<Sound>) -> Sound {
        choice.filter(|_| self.preset).unwrap_or(self.sound)
    }

    /// The scene that shows for one of its scenes. A choice for all presets comes first there too.
    pub fn scene_with(&self, own: Scene, choice: Option<Scene>) -> Scene {
        choice.filter(|_| self.preset).unwrap_or(own)
    }

    pub fn speed_of(&self, step: &Step) -> Option<f64> {
        step.speed.filter(|_| self.treadmill)
    }
}

/// The routine as it came with the app, or none for one that a person made. A change keeps the ID.
pub fn original(id: &str) -> Option<Routine> {
    presets().into_iter().find(|r| r.id == id)
}

/// A rest on its own, after a session of this routine.
pub fn short_rest(after: &Routine) -> Routine {
    let mut rest = after.clone();
    rest.name = "Rest".into();
    rest.scene = after.scene_of(&after.steps[0]);
    rest.steps = vec![step("Rest", Rest, 300.0)];
    rest.treadmill = false;
    rest.slack = false;
    (rest.rounds, rest.prepare, rest.last) = (1, 0.0, None);
    rest
}

/// The routines that come with the app.
pub fn presets() -> Vec<Routine> {
    vec![
        preset(
            "Training",
            Training,
            4,
            RainyRoom,
            vec![step("Train", Focus, 120.0), step("Rest", Rest, 120.0)],
        ),
        preset(
            "Stretching",
            Training,
            10,
            QuietBeach,
            vec![step("Hold", Focus, 45.0), step("Switch", Rest, 15.0)],
        ),
        preset(
            "Wall sit",
            Training,
            4,
            DesertStars,
            vec![step("Train", Focus, 120.0), step("Rest", Rest, 120.0)],
        ),
        preset(
            "Lunges",
            Training,
            4,
            NorthernLights,
            vec![
                step("Left leg", Focus, 45.0),
                step("Right leg", Focus, 45.0),
                step("Rest", Rest, 30.0),
            ],
        ),
        preset(
            "Pomodoro",
            Work,
            4,
            RainyRoom,
            vec![
                step("Focus", Focus, 1500.0),
                Step {
                    scene: Some(LanternNight),
                    ..step("Rest", Rest, 300.0)
                },
            ],
        ),
        preset(
            "Study and recall",
            Study,
            3,
            SnowyBlossoms,
            vec![
                step("Read", Focus, 1200.0),
                step("Recall", Focus, 300.0),
                step("Rest", Rest, 300.0),
            ],
        ),
        preset(
            "Interval walk",
            Training,
            4,
            AutumnForest,
            vec![
                Step {
                    scene: Some(AutumnForest),
                    ..walk("Slow", Rest, 120.0, 3.0)
                },
                Step {
                    scene: Some(AutumnForest),
                    ..walk("Fast", Focus, 120.0, 6.0)
                },
            ],
        ),
        preset(
            "Work and walk",
            Work,
            3,
            NightTrain,
            vec![step("Work", Focus, 1500.0), walk("Walk", Rest, 600.0, 4.0)],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_warms_up_before_its_fast_step() {
        let walk = original("preset-interval-walk").expect("the preset exists");
        let steps: Vec<_> = walk.steps.iter().map(|s| (&*s.name, s.speed)).collect();
        assert_eq!(steps, [("Slow", Some(3.0)), ("Fast", Some(6.0))]);
    }

    #[test]
    fn every_scene_belongs_to_a_preset() {
        let all = [
            RainyRoom,
            SnowyBlossoms,
            AutumnForest,
            LanternNight,
            DesertStars,
            NightTrain,
            QuietBeach,
            NorthernLights,
            EveningHills,
        ];
        let used: Vec<Scene> = presets()
            .into_iter()
            .flat_map(|r| r.steps.iter().map(|s| r.scene_of(s)).collect::<Vec<_>>())
            .collect();
        assert!(all.iter().all(|s| used.contains(s)));
        assert!(used.iter().all(|s| all.contains(s)));
    }

    #[test]
    fn each_preset_lasts_as_long_as_the_docs_say() {
        let minutes: Vec<f64> = presets()
            .into_iter()
            .map(|r| crate::session::Session::new(r).total() / 60.0)
            .collect();
        assert_eq!(minutes, [16.0, 10.0, 16.0, 8.0, 120.0, 90.0, 16.0, 105.0]);
    }
}
