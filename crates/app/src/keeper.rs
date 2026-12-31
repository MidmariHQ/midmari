//! Keeps the session on the disk while it runs, and brings it back after a crash.

use crate::controller::{App, Question};
use crate::view_model as view;
use crate::words::{self, tr};
use midmari_adapters::settings::Walk;
use midmari_adapters::storage::{Saved, new_id};
use midmari_core::history::{Record, keeps};
use midmari_core::routine::{Routine, Step};
use midmari_core::scene::Scenes;
use midmari_core::session::{SHORTEST, Session, State, worked};
use midmari_core::sound::Sounds;
use std::time::{Duration, Instant};

/// The longest time that a crash can take from a running session.
const EVERY: Duration = Duration::from_secs(10);

/// What the app knows about its database.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Data {
    /// The app keeps nothing, such as in a check.
    #[default]
    None,
    Loading,
    Ready,
    Failed,
}

/// The session at its last save.
#[derive(PartialEq)]
pub(crate) struct Mark {
    state: State,
    index: usize,
    total: f64,
    speed: Option<f64>,
}

impl Mark {
    fn of(s: &Session) -> Self {
        Self {
            state: s.state,
            index: s.index,
            total: s.total(),
            speed: s.step().speed,
        }
    }
}

impl App {
    /// Saves the session when it changed, and every 10 seconds while it runs.
    pub fn keep(&mut self) {
        // A rest on its own is not a session of the history.
        if self.data != Data::Ready || self.before.is_some() {
            return;
        }
        if !self.session.is_live() {
            return self.close_record();
        }
        self.keep_walk();
        let task = self.for_task();
        let record = self.open.get_or_insert_with(|| {
            let (routine, began) = (&self.session.routine, self.began);
            Record {
                id: new_id(),
                routine: routine.id.clone(),
                name: routine.name.clone(),
                category: routine.category,
                task,
                started: began.unix,
                day: began.day,
                minute: began.minute as u32,
                steps: Vec::new(),
                index: 0,
                left: 0.0,
                over: false,
                note: String::new(),
                by_hand: false,
            }
        });
        let mark = Mark::of(&self.session);
        let same = self.saved.as_ref().is_some_and(|(last, at)| {
            *last == mark && (at.elapsed() < EVERY || mark.state != State::Running)
        });
        if !same {
            record.follow(&self.session);
            if let Some(storage) = &self.storage {
                storage.save_record(record);
            }
            self.saved = Some((mark, Instant::now()));
        }
    }

    /// The session is over: it goes to the history, or away when it was only a short try.
    pub fn close_record(&mut self) {
        self.saved = None;
        let Some(mut record) = self.open.take() else {
            return;
        };
        record.follow(&self.session);
        self.settle(record, keeps(&self.session));
    }

    fn settle(&mut self, mut record: Record, keep: bool) {
        record.over = true;
        if let Some(storage) = &self.storage {
            if keep {
                storage.save_record(&record);
            } else {
                storage.delete_record(&record.id);
            }
        }
        if keep {
            self.kept = Some(record.id.clone());
            self.records.push(record);
        }
        self.show_kept();
        self.show_settings();
    }

    /// Saves the session as it is now, before the app ends.
    pub fn keep_for_next_time(&mut self) {
        self.saved = None;
        self.keep();
    }

    pub fn loaded(&mut self, saved: Result<Saved, String>) {
        let saved = match saved {
            Ok(saved) => saved,
            Err(e) => {
                eprintln!("The database does not open: {e}");
                self.data = Data::Failed;
                self.show_all();
                self.show_screen();
                return self.say(tr!("Couldn't load your history. The timer still works."));
            }
        };
        self.data = Data::Ready;
        self.scenes = Scenes::new(saved.scenes);
        self.pictures
            .clean(self.scenes.files().map(Into::into).collect());
        self.sounds = Sounds::new(saved.sounds);
        self.clean_sounds();
        self.show_scene_names();
        self.show_sound_names();
        self.take_routines(saved.routines);
        self.goals = saved.goals;
        self.tasks = saved.tasks;
        self.recover_slack(saved.slack);
        self.load_day(saved.plans, saved.meetings, saved.repeats);
        let (over, open): (Vec<_>, Vec<_>) = saved.records.into_iter().partition(|r| r.over);
        self.records = over;
        for record in open {
            self.recover(record);
        }
        self.show_menu();
        self.show_routines();
        self.show_all();
        self.show_settings();
        self.show_screen();
    }

    /// Shows the open screen again. A person can open one before the history is there.
    fn show_screen(&mut self) {
        if let Some(w) = self.window.upgrade() {
            self.visit(w.get_screen());
        }
    }

    /// Remembers how this session walks. Nobody wants a belt to start after they chose to walk without it.
    fn keep_walk(&mut self) {
        let walk = self.session.routine.treadmill.then(|| Walk {
            treadmill: self.mills.chosen.clone(),
            alone: self.belt.is_alone(),
        });
        if walk != self.settings.walk {
            self.settings.walk = walk;
            self.save_settings();
        }
    }

    fn recover_walk(&mut self) {
        let Some(walk) = self.settings.walk.clone() else {
            return;
        };
        if walk.alone {
            self.mills.without = true;
            self.belt.run_without();
        }
        // The belt that the last run left moving comes first.
        if self.belt.is_still() {
            self.mills.chosen = walk.treadmill;
            self.set_belt();
        }
    }

    /// Offers to go on with a session that did not end.
    fn recover(&mut self, record: Record) {
        let routine = self.routines.iter().find(|r| r.id == record.routine);
        let routine = routine.cloned().unwrap_or_else(|| routine_of(&record));
        let (steps, index, left) = (record.steps.clone(), record.index, record.left);
        let session = Session::recover(routine, steps, index, left);
        let (false, Some(session)) = (self.session.is_live(), session) else {
            let keep = worked(&record.steps) >= SHORTEST;
            return self.settle(record, keep);
        };
        self.began.unix = record.started;
        self.began.day = record.day;
        self.began.minute = f64::from(record.minute);
        self.session = session;
        self.task = record.task.as_ref().map(|t| t.id.clone());
        self.open = Some(record);
        if self.session.routine.treadmill {
            self.recover_walk();
        }
        self.show_all();
        let mut text = tr!("Paused: {0}.", view::place_of(&self.session));
        if self.session.counts() {
            text += &format!(
                " {}",
                tr!(
                    "If you stop now, {0} will be saved.",
                    view::span(self.session.worked())
                )
            );
        }
        self.ask(
            Question::Recovered,
            tr!(
                "{0} was interrupted",
                words::name(&self.session.routine.name)
            ),
            text,
        );
    }
}

/// The routine as a session remembers it, for one that is deleted.
fn routine_of(record: &Record) -> Routine {
    let mut routine = Routine::fresh(
        record.routine.clone(),
        midmari_core::routine::Sound::Bell,
        midmari_core::routine::Scene::Plain,
    );
    routine.name.clone_from(&record.name);
    routine.category = record.category;
    routine.rounds = record.rounds();
    let round = record
        .steps
        .iter()
        .filter(|s| s.round == 1 && s.place.is_some());
    let steps: Vec<Step> = round
        .map(|s| Step {
            name: s.name.clone(),
            kind: s.kind,
            secs: s.secs,
            speed: s.speed,
            scene: Some(s.scene),
            waits: s.waits,
        })
        .collect();
    routine.treadmill = steps.iter().any(|s| s.speed.is_some());
    if !steps.is_empty() {
        routine.steps = steps;
    }
    routine
}
