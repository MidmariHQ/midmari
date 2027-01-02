//! The screens for the pictures in the App Store, with the data of a person who uses the app each day.
//! It is not part of the app that ships. scripts/store-pictures.mjs runs it:
//!
//!     store screen language words folder [width height]
//!
//! The words are a file with one `key=value` in each line, and the folder is a new one for the data.
//! The size is for a window on a computer.

use midmari::{Controller, Outside, Routines, SceneBook};
use midmari_adapters::settings::Appearance;
use midmari_adapters::storage::{Storage, new_id};
use midmari_core::history::{Goal, Measure, Period, Record};
use midmari_core::language::Language;
use midmari_core::planner::{Meeting, Planned};
use midmari_core::routine::{Category, Kind, Routine, Scene, Step, presets};
use midmari_core::session::{Session, State};
use midmari_core::task::Task;
use slint::{ComponentHandle, LogicalSize, Timer};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// The day that the app takes for today when its time is fixed.
const TODAY: i32 = 20_816;
/// 10:05, in minutes after midnight.
const NOW: f64 = 605.0;

struct Words(HashMap<String, String>);

impl Words {
    fn read(file: &str) -> Self {
        let text = std::fs::read_to_string(file).expect("the file with the words");
        let pair = |line: &str| line.split_once('=').map(|(k, v)| (k.into(), v.into()));
        Self(text.lines().filter_map(pair).collect())
    }

    fn get(&self, key: &str) -> String {
        self.0.get(key).expect(key).clone()
    }

    /// A routine with this key as its ID. Each step has a key, a kind, minutes, and a speed.
    fn routine(
        &self,
        key: &str,
        category: Category,
        scene: Scene,
        rounds: usize,
        steps: &[(&str, Kind, f64, Option<f64>)],
    ) -> Routine {
        let step = |(name, kind, minutes, speed): &(&str, Kind, f64, Option<f64>)| Step {
            name: self.get(name),
            kind: *kind,
            secs: minutes * 60.0,
            speed: *speed,
            scene: Some(scene),
            waits: false,
        };
        Routine {
            id: key.into(),
            name: self.get(key),
            category,
            treadmill: steps.iter().any(|s| s.3.is_some()),
            steps: steps.iter().map(step).collect(),
            rounds,
            scene,
            preset: false,
            ..presets().remove(0)
        }
    }

    fn routines(&self) -> [Routine; 4] {
        use Category::{Study, Training, Work};
        use Kind::{Focus, Rest};
        [
            self.routine(
                "deep-work",
                Work,
                Scene::LanternNight,
                2,
                &[("focus", Focus, 25.0, None), ("rest", Rest, 5.0, None)],
            ),
            self.routine(
                "chapter",
                Study,
                Scene::SnowyBlossoms,
                2,
                &[
                    ("read", Focus, 20.0, None),
                    ("recall", Focus, 5.0, None),
                    ("rest", Rest, 5.0, None),
                ],
            ),
            self.routine(
                "run",
                Training,
                Scene::AutumnForest,
                4,
                &[
                    ("slow", Rest, 2.0, Some(3.5)),
                    ("fast", Focus, 2.0, Some(6.0)),
                ],
            ),
            self.routine(
                "training",
                Training,
                Scene::NorthernLights,
                8,
                &[("squats", Focus, 0.75, None), ("rest", Rest, 0.25, None)],
            ),
        ]
    }

    fn tasks(&self) -> [Task; 2] {
        let task = |id: &str, category, routine: &str, minutes, due| Task {
            id: id.into(),
            name: self.get(id),
            category,
            routine: Some(routine.into()),
            minutes,
            due: Some(TODAY + due),
            done: false,
        };
        [
            task("report", Category::Work, "deep-work", 120, 1),
            task("physics", Category::Study, "chapter", 60, 2),
        ]
    }

    fn meetings(&self) -> Vec<Meeting> {
        [
            ("standup", 570.0, 600.0),
            ("review", 690.0, 735.0),
            ("call", 840.0, 870.0),
        ]
        .map(|(key, from, to)| Meeting {
            id: format!("/{key}"),
            by_hand: true,
            from,
            to,
            name: self.get(key),
        })
        .into()
    }
}

fn plan(routine: &str, at: f64, rounds: usize) -> Planned {
    Planned {
        id: routine.into(),
        routine: routine.into(),
        task: None,
        repeat: None,
        day: TODAY,
        at,
        rounds,
        keeps: false,
    }
}

/// A finished session with these minutes of focus.
fn record(routine: &Routine, day: i32, minute: u32, minutes: f64) -> Record {
    let mut routine = routine.clone();
    routine.rounds = 1;
    let mut session = Session::new(routine.clone());
    (session.index, session.left) = (session.steps.len() - 1, 0.0);
    let step = session
        .steps
        .iter_mut()
        .find(|step| step.kind == Kind::Focus)
        .expect("a step of focus");
    step.ran = minutes * 60.0;
    step.meters = step.speed.map_or(0.0, |v| v / 3.6 * step.ran);
    let mut record = Record {
        id: new_id(),
        routine: routine.id,
        name: routine.name,
        category: routine.category,
        task: None,
        started: 0,
        day,
        minute,
        steps: Vec::new(),
        index: session.index,
        left: 0.0,
        over: true,
        note: String::new(),
        by_hand: false,
    };
    record.follow(&session);
    record.over = true;
    record
}

/// A month of sessions. Each weekday reaches the goal of two hours.
fn fill(folder: &Path, words: &Words) {
    std::fs::create_dir_all(folder).expect("the folder of the data");
    let storage = Storage::open(folder.join("midmari.db"), |_| {}, |e| eprintln!("{e}"));
    let routines = words.routines();
    for routine in &routines {
        storage.save_routine(routine);
    }
    for task in words.tasks() {
        storage.save_task(&task);
    }
    let [work, chapter, run, training] = &routines;
    for back in 1..35 {
        let day = TODAY - back;
        // The first day of 1970 was a Thursday.
        let weekend = (day + 3).rem_euclid(7) > 4;
        let more = f64::from(back * 17 % 7) * 5.0 + if back < 7 { 12.0 } else { 0.0 };
        if weekend {
            storage.save_record(&record(run, day, 600, 20.0 + more));
            storage.save_record(&record(chapter, day, 960, 25.0 + more));
        } else {
            storage.save_record(&record(work, day, 540, 75.0 + more));
            storage.save_record(&record(chapter, day, 1_020, 50.0));
            if back % 2 == 0 {
                storage.save_record(&record(training, day, 1_110, 15.0));
            }
        }
    }
    storage.save_record(&record(run, TODAY, 420, 20.0));
    storage.save_record(&record(work, TODAY, 480, 50.0));
    let goal = |amount, measure, period, category, weekdays| Goal {
        id: new_id(),
        measure,
        amount,
        period,
        category,
        weekdays,
    };
    storage.save_goal(&goal(120, Measure::Focus, Period::Day, None, true));
    let training = Some(Category::Training);
    storage.save_goal(&goal(3, Measure::Sessions, Period::Week, training, false));
}

/// Puts the loaded routine at this step, with this many seconds left.
fn place(app: &Controller, index: usize, left: f64) {
    app.set(|s| {
        for step in &mut s.steps[..index] {
            step.ran = step.secs;
            step.meters = step.speed.map_or(0.0, |v| v / 3.6 * step.secs);
        }
        (s.index, s.left) = (index, left);
    });
}

fn run(app: &Controller, index: usize, left: f64) {
    place(app, index, left);
    app.set(|s| s.state = State::Running);
}

fn open(app: &Controller, screen: &str, words: &Words) {
    let window = &app.window;
    match screen {
        "work" => {
            app.load(&words.get("deep-work"));
            run(app, 0, 1_122.0);
        }
        "study" => {
            app.load(&words.get("chapter"));
            run(app, 0, 754.0);
        }
        "training" => {
            app.load(&words.get("training"));
            run(app, 4, 28.0);
        }
        "treadmill" => {
            app.load(&words.get("run"));
            app.use_sample(0.0, false);
            place(app, 3, 86.0);
            // Only a session that runs holds the treadmill, so this one starts as a person starts it.
            app.dial_belt();
        }
        "day" => app.visit(1),
        "routine" => {
            app.visit(2);
            window.global::<Routines>().invoke_open("chapter".into());
        }
        "stats" => app.visit(3),
        "scenes" => {
            window.invoke_open_settings();
            window.global::<SceneBook>().invoke_turn(1);
        }
        _ => panic!("no screen has the name {screen}"),
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [screen, language, file, folder, size @ ..] = &args[..] else {
        panic!("Usage: store screen language words folder [width height]");
    };
    let words = Words::read(file);
    let folder = PathBuf::from(folder);
    fill(&folder, &words);
    let app = Rc::new(Controller::new(Outside {
        now: Some(NOW),
        meetings: words.meetings(),
        plans: vec![plan("deep-work", 885.0, 2), plan("run", 950.0, 4)],
        data: Some(folder),
        ..Outside::default()
    })?);
    app.set_settings(|s| {
        s.theme = Appearance::Dark;
        s.language = Language::ALL.into_iter().find(|l| l.code() == language);
    });
    if let [width, height] = size {
        let side = |text: &String| text.parse().expect("a number");
        let size = LogicalSize::new(side(width), side(height));
        app.window.window().set_size(size);
    }
    // The database answers on its own thread, and its message needs the event loop.
    let (shown, screen) = (app.clone(), screen.clone());
    Timer::single_shot(Duration::from_millis(700), move || {
        open(&shown, &screen, &words)
    });
    app.run()
}
