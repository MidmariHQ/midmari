//! The Routines screen: the list, and the editor, which works on a draft.

use crate::connect::on;
use crate::controller::{App, Purpose, Shared};
use crate::view_model::{self as view, position, sync};
use crate::words::{self, tr};
use crate::{RingPaths, RoutineGroup, RoutineRow, Routines, StepRow, TimerWindow};
use midmari_adapters::storage::new_id;
use midmari_core::edit::{LENGTHS, PREPARE, limit_length, limit_speed, next_length};
use midmari_core::routine::{Category, Kind, Routine, Scene, Sound, original};
use midmari_core::session::{SHORTEST, Session};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;

pub(crate) const CATEGORIES: [Category; 3] = [Category::Training, Category::Work, Category::Study];

pub(crate) struct Editor {
    draft: Routine,
    pub message: SharedString,
    steps: Rc<VecModel<StepRow>>,
}

impl Editor {
    pub fn new(routine: Routine) -> Self {
        Self {
            draft: routine,
            message: SharedString::new(),
            steps: Rc::default(),
        }
    }
}

fn comes_with_app(r: &Routine) -> bool {
    original(&r.id).is_some()
}

/// The length and the rounds, in one line.
pub(crate) fn about(r: &Routine) -> SharedString {
    let mut parts = vec![view::exact(r.total())];
    if r.rounds > 1 {
        parts.push(words::rounds(r.rounds));
    }
    if r.treadmill {
        parts.push(tr!("treadmill"));
    }
    words::list(parts)
}

pub(crate) fn ring(r: &Routine) -> RingPaths {
    let one = Routine {
        rounds: 1,
        ..r.clone()
    };
    view::paths(&Session::new(one).steps, f64::INFINITY)
}

fn step_row(app: &App, r: &Routine, place: usize) -> StepRow {
    let step = &r.steps[place];
    let scene = words::name(&app.scenes.look(r.scene_of(step)).name);
    let start = if step.waits {
        tr!("starts manually")
    } else {
        tr!("starts automatically")
    };
    StepRow {
        name: words::name(&step.name),
        kind: i32::from(step.kind == Kind::Rest),
        length: view::short(step.secs).into(),
        moves: step.speed.is_some(),
        walks: r.speed_of(step).is_some(),
        speed: step.speed.unwrap_or_default() as f32,
        scene: step.scene.map_or(0, |s| app.scene_number(s) + 1),
        waits: step.waits,
        about: words::list([scene, start]),
    }
}

impl App {
    pub fn saved_routine(&self, id: &str) -> Option<&Routine> {
        self.routines.iter().find(|r| r.id == id)
    }

    /// Whether the draft is different from the saved routine.
    fn is_changed(&self) -> bool {
        self.saved_routine(&self.editor.draft.id) != Some(&self.editor.draft)
    }

    pub fn show_routines(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let g = w.global::<Routines>();
        let row = |r: &Routine| RoutineRow {
            id: r.id.as_str().into(),
            name: words::name(&r.name),
            about: about(r),
            ring: ring(r),
            current: r.id == self.editor.draft.id,
        };
        let group = |title: SharedString, category: i32, rows: Vec<RoutineRow>| RoutineGroup {
            title,
            category,
            rows: ModelRc::new(VecModel::from(rows)),
        };
        let mut groups = Vec::new();
        let yours = self.routines.iter().filter(|r| !comes_with_app(r));
        let yours: Vec<_> = yours.map(row).collect();
        if !yours.is_empty() {
            groups.push(group(tr!("Custom routines"), -1, yours));
        }
        for (k, category) in CATEGORIES.iter().enumerate() {
            let presets = self
                .routines
                .iter()
                .filter(|r| comes_with_app(r) && r.category == *category);
            let title = match category {
                Category::Training => tr!("Training presets"),
                Category::Work => tr!("Work presets"),
                Category::Study => tr!("Study presets"),
            };
            groups.push(group(title, k as i32, presets.map(row).collect()));
        }
        g.set_groups(ModelRc::new(VecModel::from(groups)));
        self.show_draft();
    }

    fn show_draft(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let g = w.global::<Routines>();
        let r = &self.editor.draft;
        let s = Session::new(r.clone());
        g.set_ring(ring(r));
        g.set_total(view::exact(s.total()));
        let focus: f64 = s
            .steps
            .iter()
            .filter(|x| x.kind == Kind::Focus)
            .map(|x| x.secs)
            .sum();
        let mut facts: Vec<SharedString> = vec![
            words::rounds(r.rounds),
            tr!("{0} of focus", view::span(focus)),
        ];
        let meters: f64 = s
            .steps
            .iter()
            .map(|x| x.speed.unwrap_or(0.0) / 3.6 * x.secs)
            .sum();
        if meters > 0.0 {
            facts.push(tr!("{0} on the treadmill", view::distance(meters)));
        }
        g.set_facts(ModelRc::new(VecModel::from(facts)));
        g.set_name(words::name(&r.name));
        g.set_comes_with_app(comes_with_app(r));
        g.set_differs(!r.preset);
        g.set_category(position(&CATEGORIES, &r.category));
        g.set_treadmill(r.treadmill);
        g.set_can_slack(self.accounts);
        g.set_slack(r.slack);
        g.set_slack_note(match (&self.settings.slack, self.settings.slack_quiet) {
            (None, _) => tr!("Connect Slack in Settings first"),
            (_, true) => tr!("Shows that you're focusing and pauses Slack notifications"),
            (_, false) => tr!("Shows that you're focusing"),
        });
        sync(
            &self.editor.steps,
            (0..r.steps.len()).map(|k| step_row(self, r, k)).collect(),
        );
        g.set_steps(self.editor.steps.clone().into());
        g.set_rounds(r.rounds.to_string().into());
        g.set_total_time(view::short(s.total()).into());
        g.set_message(self.editor.message.clone());
        g.set_prepare(r.prepare > 0.0);
        g.set_skips_rest(r.skip_last_rest);
        g.set_can_skip(r.steps.last().is_some_and(|x| x.kind == Kind::Rest));
        g.set_long_rest(r.last.is_some());
        let (sound, scene) = self.look_of(r);
        g.set_sound(self.sound_number(sound));
        g.set_scene(self.scene_number(scene));
        g.set_changed_by_you(self.is_changed());
        g.set_can_save(!r.name.trim().is_empty());
    }

    /// The sound and the scene that a routine starts with. Those of a preset follow the settings.
    fn look_of(&self, r: &Routine) -> (Sound, Scene) {
        let scene = r.scene_with(r.scene, self.settings.scene);
        (r.sound_with(self.settings.sound), scene)
    }

    /// Opens a routine in the editor. An open draft is saved first.
    fn edit_routine(&mut self, id: &str) {
        if let Some(r) = self.saved_routine(id).cloned() {
            self.editor.draft = r;
            self.editor.message = SharedString::new();
            self.show_routines();
        }
    }

    fn set_editing(&self, on: bool) {
        if let Some(w) = self.window.upgrade() {
            w.global::<Routines>().set_editing(on);
        }
    }

    fn save_draft(&mut self) {
        self.editor.draft.tidy();
        let draft = self.editor.draft.clone();
        self.put_routine(draft);
    }

    /// Saves a routine, in its place or as a new one. One that is as it came needs no place in the database.
    fn put_routine(&mut self, routine: Routine) {
        if let Some(storage) = &self.storage {
            if routine.preset {
                storage.delete_routine(&routine.id);
            } else {
                storage.save_routine(&routine);
            }
        }
        self.place_routine(routine);
        self.show_menu();
        self.show_routines();
    }

    /// Takes over routines that the database has.
    pub fn take_routines(&mut self, saved: Vec<Routine>) {
        let is_draft = self.is_changed();
        for routine in saved {
            self.place_routine(routine);
        }
        // The editor holds a routine from before the database was open.
        if !is_draft && let Some(now) = self.saved_routine(&self.editor.draft.id) {
            self.editor.draft = now.clone();
        }
    }

    fn place_routine(&mut self, routine: Routine) {
        match self.routines.iter_mut().find(|r| r.id == routine.id) {
            Some(old) => *old = routine.clone(),
            None => self.routines.push(routine.clone()),
        }
        // The timer shows the change at once, as long as no session holds the old one.
        if self.session.routine.id == routine.id && !self.session.is_live() {
            self.load(routine);
        }
    }

    fn remove_routine(&mut self, id: &str) {
        self.routines.retain(|r| r.id != id);
        if let Some(storage) = &self.storage {
            storage.delete_routine(id);
        }
        if self.session.routine.id == id && !self.session.is_live() {
            self.load(self.routines[0].clone());
        }
        self.show_menu();
    }

    /// Leaving a draft saves it, so no change is lost. Undo brings the old routine back.
    pub fn leave_draft(&mut self) {
        let draft = &self.editor.draft;
        if draft.name.trim().is_empty() || !self.is_changed() {
            return;
        }
        let old = self.saved_routine(&draft.id).cloned();
        self.save_draft();
        let name = words::name(&self.editor.draft.name);
        self.offer(tr!("Saved {0}", name), tr!("Undo"), move |a| {
            if let Some(old) = old {
                a.editor.draft = old.clone();
                a.put_routine(old);
            }
        });
    }

    /// Goes back to the list, and keeps the changes.
    pub fn leave_routines(&mut self) {
        self.leave_draft();
        self.set_editing(false);
    }

    fn create_routine(&mut self) {
        self.leave_draft();
        let scene = self.settings.scene.unwrap_or(Scene::Plain);
        let sound = self.settings.sound.unwrap_or(Sound::Bell);
        self.open_new(Routine::fresh(new_id(), sound, scene));
    }

    fn copy_routine(&mut self) {
        let old = &self.editor.draft;
        let name = tr!("My {0}", words::name(&old.name));
        let mut copy = old.copy(new_id(), name.into());
        (copy.sound, copy.scene) = self.look_of(&self.editor.draft);
        self.open_new(copy);
        self.say(tr!("You can edit this copy"));
    }

    /// The file has the routine as the editor shows it.
    fn export_routine(&mut self) {
        let mut routine = self.editor.draft.clone();
        (routine.sound, routine.scene) = self.look_of(&routine);
        self.send_routine(&routine);
    }

    /// Brings a routine back as it came with the app.
    fn restore_routine(&mut self) {
        let old = self.editor.draft.clone();
        let Some(original) = original(&old.id) else {
            return;
        };
        self.editor.draft = original.clone();
        self.editor.message = SharedString::new();
        self.put_routine(original);
        self.offer(
            tr!("Restored {0}", words::name(&self.editor.draft.name)),
            tr!("Undo"),
            move |a| {
                a.editor.draft = old;
                if a.editor.draft.name.trim().is_empty() {
                    a.show_draft();
                } else {
                    a.save_draft();
                }
            },
        );
    }

    fn open_new(&mut self, routine: Routine) {
        self.editor.draft = routine.clone();
        self.editor.message = SharedString::new();
        self.put_routine(routine);
        self.set_editing(true);
    }

    fn delete_routine(&mut self) {
        let old = self.editor.draft.clone();
        let Some(place) = self.routines.iter().position(|r| r.id == old.id) else {
            return;
        };
        self.remove_routine(&old.id);
        self.set_editing(false);
        self.edit_routine(&self.routines[0].id.clone());
        self.offer(
            tr!("Deleted {0}", words::name(&old.name)),
            tr!("Undo"),
            move |a| {
                a.routines.insert(place, old.clone());
                a.editor.draft = old.clone();
                a.put_routine(old);
            },
        );
    }

    /// Starts a routine. A session that runs ends first.
    pub fn start_routine(&mut self, id: &str) {
        if let Some(routine) = self.saved_routine(id).cloned() {
            self.begin(routine, Purpose::default());
        }
    }

    /// Starts a routine. A session that runs ends first, and stays in the history.
    pub fn begin(&mut self, routine: Routine, purpose: Purpose) {
        let Some((routine, purpose)) = self.ask_for_treadmill(routine, Some(purpose)) else {
            return;
        };
        let ended = self.take_routine(routine, purpose.unwrap_or_default());
        self.visit(0);
        self.toggle();
        self.tell_end(ended);
    }

    /// Puts a routine on the timer. A session that runs ends first, and stays in the history.
    pub fn pick_routine(&mut self, routine: Routine) {
        if let Some((routine, _)) = self.ask_for_treadmill(routine, None) {
            let ended = self.take_routine(routine, Purpose::default());
            self.tell_end(ended);
        }
    }

    /// Ends the session of now, and loads a routine. It gives the words about the one that ended.
    pub fn take_routine(&mut self, routine: Routine, purpose: Purpose) -> Option<SharedString> {
        let ended = self.ended();
        self.leave_welcome();
        self.load(routine);
        self.day.starting = purpose.plan;
        self.task = purpose.task;
        ended
    }

    /// What to say about the session that ends now, when the history keeps it.
    fn ended(&self) -> Option<SharedString> {
        let s = &self.session;
        let kept = s.is_live() && s.counts() && self.before.is_none();
        let name = words::name(&s.routine.name);
        kept.then(|| match s.focused() {
            focused if focused >= SHORTEST => {
                tr!("{0} stopped after {1} of focus", name, view::span(focused))
            }
            _ => tr!("{0} stopped after {1}", name, view::span(s.worked())),
        })
    }

    pub fn tell_end(&mut self, ended: Option<SharedString>) {
        if let Some(text) = ended {
            self.say(text);
        }
    }

    /// Changes the draft, and shows it.
    fn draft(&mut self, change: impl FnOnce(&mut Routine)) {
        self.editor.message = SharedString::new();
        let mut draft = self.editor.draft.clone();
        // From its first change on, the routine has a sound and a scene of its own.
        (draft.sound, draft.scene) = self.look_of(&draft);
        let before = draft.clone();
        change(&mut draft);
        if draft != before {
            draft.preset = false;
            self.editor.draft = draft;
        }
        self.show_draft();
    }

    fn enter_length(&mut self, place: usize, text: &str) {
        let secs = view::parse_length(text).filter(|secs| LENGTHS.contains(secs));
        self.draft(|r| r.steps[place].secs = secs.unwrap_or(r.steps[place].secs));
        if secs.is_none() {
            self.refuse(tr!(
                "Enter minutes and seconds, such as 2:00. A step can be 5 seconds to 180 minutes long."
            ));
        }
    }

    fn enter_total(&mut self, text: &str) {
        let Some(secs) = view::parse_length(text).filter(|secs| *secs > 0.0) else {
            return self.refuse(tr!("Use minutes and seconds, such as 16:00."));
        };
        self.draft(|r| r.set_total(secs));
        let r = &self.editor.draft;
        let got = r.total();
        if got != secs {
            let (rounds, got) = (words::rounds(r.rounds), view::short(got));
            let asked = view::short(secs);
            self.refuse(tr!(
                "{0} doesn't fit a whole number of rounds. The closest is {1}, {2}.",
                asked,
                rounds,
                got
            ));
        }
    }

    fn refuse(&mut self, why: SharedString) {
        self.editor.message = why;
        self.show_draft();
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let g = window.global::<Routines>();
    on!(app, g, on_create, |a| a.create_routine());
    on!(app, g, on_open, |a, id| {
        a.leave_draft();
        a.edit_routine(&id);
        a.set_editing(true);
    });
    on!(app, g, on_list, |a| a.leave_routines());
    on!(app, g, on_run, |a, id| {
        a.leave_draft();
        a.start_routine(&id);
    });
    on!(app, g, on_save, |a| {
        a.save_draft();
        a.say(tr!("Saved"));
    });
    on!(app, g, on_start, |a| {
        if a.is_changed() {
            a.save_draft();
        }
        let id = a.editor.draft.id.clone();
        a.start_routine(&id);
    });
    on!(app, g, on_copy, |a| a.copy_routine());
    on!(app, g, on_export, |a| a.export_routine());
    on!(app, g, on_restore, |a| a.restore_routine());
    on!(app, g, on_delete, |a| a.delete_routine());
    on!(app, g, on_set_name, |a, name| a
        .draft(|r| r.name = name.into()));
    on!(app, g, on_set_category, |a, n| a
        .draft(|r| r.category = CATEGORIES[n as usize]));
    on!(app, g, on_set_treadmill, |a, on| a
        .draft(|r| r.use_treadmill(on)));
    on!(app, g, on_set_slack, |a, on| {
        a.draft(|r| r.slack = on);
        if on {
            a.miss_slack();
        }
    });
    on!(app, g, on_set_prepare, |a, on| a
        .draft(|r| r.prepare = if on { PREPARE } else { 0.0 }));
    on!(app, g, on_set_skip, |a, on| a
        .draft(|r| r.skip_last_rest = on));
    on!(app, g, on_set_long_rest, |a, on| a
        .draft(|r| r.end_with_long_rest(on)));
    on!(app, g, on_set_sound, |a, n| {
        let sound = a.choice_of_sound(a.look_of(&a.editor.draft).0, n);
        a.draft(|r| r.sound = sound);
    });
    on!(app, g, on_set_scene, |a, n| {
        let scene = a.scene_choices()[n as usize];
        a.draft(|r| r.scene = scene);
    });
    on!(app, g, on_step_rounds, |a, n| a.draft(
        |r| r.set_rounds(r.rounds.saturating_add_signed(n as isize))
    ));
    on!(app, g, on_step_total, |a, n| a.draft(
        |r| r.set_rounds(r.rounds.saturating_add_signed(n as isize))
    ));
    on!(app, g, on_enter_rounds, |a, text| {
        match text.trim().parse() {
            Ok(rounds) if rounds > 0 => a.draft(|r| r.set_rounds(rounds)),
            _ => a.refuse(tr!("Choose 1 to 99 rounds.")),
        }
    });
    on!(app, g, on_enter_total, |a, text| a.enter_total(&text));
    on!(app, g, on_add_step, |a| a.draft(Routine::add_step));
    on!(app, g, on_delete_step, |a, k| {
        let old = a.editor.draft.clone();
        a.draft(|r| r.remove_step(k as usize));
        let name = words::name(&old.steps[k as usize].name);
        a.offer(tr!("Deleted {0}", name), tr!("Undo"), move |a| {
            if a.editor.draft.id == old.id {
                a.draft(|r| *r = old);
            }
        });
    });
    on!(app, g, on_move_step, |a, k, down| a
        .draft(|r| r.move_step(k as usize, down)));
    on!(app, g, on_name_step, |a, k, name| a.draft(|r| {
        r.steps[k as usize].name = name.into();
        r.tidy();
    }));
    on!(app, g, on_set_kind, |a, k, kind| {
        let kind = if kind == 0 { Kind::Focus } else { Kind::Rest };
        a.draft(|r| r.set_kind(k as usize, kind));
    });
    on!(app, g, on_step_length, |a, k, n| a.draft(|r| {
        let step = &mut r.steps[k as usize];
        step.secs = limit_length(next_length(step.secs, n > 0));
    }));
    on!(app, g, on_enter_length, |a, k, text| a
        .enter_length(k as usize, &text));
    on!(app, g, on_set_moves, |a, k, on| a
        .draft(|r| r.move_belt(k as usize, on)));
    on!(app, g, on_step_speed, |a, k, n| {
        let speeds = a.belt.speeds();
        a.draft(|r| {
            let step = &mut r.steps[k as usize];
            step.speed = step
                .speed
                .map(|v| limit_speed(v + f64::from(n) / 10.0, &speeds));
        })
    });
    on!(app, g, on_set_step_scene, |a, k, n| {
        let scene = (n > 0).then(|| a.scene_choices()[n as usize - 1]);
        a.draft(|r| r.steps[k as usize].scene = scene);
    });
    on!(app, g, on_set_waits, |a, k, on| a
        .draft(|r| r.steps[k as usize].waits = on));
}
