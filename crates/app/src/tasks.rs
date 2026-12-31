//! The list of tasks beside the timeline, and the task of the session. Which task comes in which free
//! gap is in `core`.

use crate::clock::{next_with, short_date, weekday};
use crate::connect::on;
use crate::controller::{App, Purpose, Shared};
use crate::day::Chosen;
use crate::editor::CATEGORIES;
use crate::stats::model;
use crate::view_model::position;
use crate::words::{self, tr};
use crate::{MyDay, TaskNote, TaskRow, TimerWindow, view_model as view};
use midmari_adapters::storage::new_id;
use midmari_core::history::ForTask;
use midmari_core::routine::{Category, Routine};
use midmari_core::task::{Task, by_due};
use slint::{ComponentHandle, SharedString};

/// One step of the planned time, in minutes.
const STEP: i32 = 5;

impl App {
    pub fn find_task(&self, id: Option<&str>) -> Option<&Task> {
        self.tasks.iter().find(|t| Some(t.id.as_str()) == id)
    }

    /// The task of the session, as the history keeps it.
    pub fn for_task(&self) -> Option<ForTask> {
        let task = self.find_task(self.task.as_deref())?;
        Some(ForTask {
            id: task.id.clone(),
            name: task.name.clone(),
        })
    }

    /// The seconds in focus that a task got, with the session that runs.
    fn spent(&self, task: &Task) -> f64 {
        let runs = self.session.is_live() && self.task.as_ref() == Some(&task.id);
        let live = if runs { self.session.focused() } else { 0.0 };
        task.spent(&self.records) + live
    }

    fn save_task(&mut self, task: Task) {
        if let Some(storage) = &self.storage {
            storage.save_task(&task);
        }
        match self.tasks.iter_mut().find(|t| t.id == task.id) {
            Some(old) => *old = task,
            None => self.tasks.push(task),
        }
    }

    fn show_changed_tasks(&mut self) {
        self.show_all();
        self.show_kept();
        self.show_settings();
        self.show_my_day();
    }

    fn add_task(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() {
            self.save_task(Task {
                id: new_id(),
                name: name.into(),
                category: Category::Work,
                routine: None,
                minutes: 0,
                due: None,
                done: false,
            });
            self.show_changed_tasks();
        }
    }

    fn change_task(&mut self, id: &str, change: impl FnOnce(&mut Task)) {
        if let Some(mut task) = self.find_task(Some(id)).cloned() {
            change(&mut task);
            self.save_task(task);
            self.show_changed_tasks();
        }
    }

    /// Changes the task in the detail.
    fn edit_task(&mut self, change: impl FnOnce(&mut Task)) {
        if let Some(Chosen::Task(id)) = self.day.chosen.clone() {
            self.change_task(&id, change);
        }
    }

    /// Takes tasks out of the list. The sessions of the history keep their names.
    fn drop_tasks(&mut self, text: SharedString, goes: impl Fn(&Task) -> bool) {
        let before = self.tasks.clone();
        let gone: Vec<Task> = self.tasks.extract_if(.., |t| goes(t)).collect();
        if gone.is_empty() {
            return;
        }
        if let Some(storage) = &self.storage {
            for task in &gone {
                storage.delete_task(&task.id);
            }
        }
        self.show_changed_tasks();
        self.offer(text, tr!("Undo"), move |a| {
            for task in gone {
                a.save_task(task);
            }
            // Each one goes back to its place.
            let place = |t: &Task| before.iter().position(|b| b.id == t.id);
            a.tasks.sort_by_key(|t| place(t).unwrap_or(usize::MAX));
            a.show_changed_tasks();
        });
    }

    pub fn delete_task(&mut self, id: &str) {
        let name = self.find_task(Some(id)).map(|t| t.name.clone());
        if let Some(name) = name {
            self.drop_tasks(tr!("Deleted {0}", name), |t| t.id == id);
        }
    }

    fn clear_done_tasks(&mut self) {
        let done = self.tasks.iter().filter(|t| t.done).count();
        let text = words::deleted_tasks(done);
        self.drop_tasks(text, |t| t.done);
    }

    fn start_task(&mut self, id: &str) {
        let routine = self.find_task(Some(id)).and_then(|t| t.routine.as_deref());
        let routine: Option<&Routine> = routine.and_then(|id| self.saved_routine(id));
        if let Some(routine) = routine.cloned() {
            let purpose = Purpose {
                plan: None,
                task: Some(id.into()),
            };
            self.begin(routine, purpose);
        }
    }

    /// An empty text takes the date away. A number is the next day with it.
    fn enter_due(&mut self, text: &str) {
        let today = self.moment().day;
        let text = text.trim();
        let day = text.parse().ok().and_then(|n| next_with(n, today));
        if text.is_empty() || day.is_some() {
            self.edit_task(|t| t.due = day);
        } else {
            self.show_my_day();
        }
    }

    pub fn show_tasks(&self, g: &MyDay) {
        let today = self.moment().day;
        let row = |t: &Task| {
            let category = position(&CATEGORIES, &t.category);
            let spent = (self.spent(t) / 60.0).floor();
            let word = view::category_name(t.category);
            let time = match (t.minutes, spent) {
                (0, 0.0) => None,
                (0, spent) => Some(tr!("{0} min", spent)),
                (minutes, spent) => Some(tr!("{0} of {1} min", spent, minutes)),
            };
            // A narrow card cuts the end. The icon shows the category too, so with a day the word for it comes last.
            let due = t.due.filter(|_| !t.done).map(|d| due_words(d, today));
            let parts = match due {
                Some(due) => [Some(due), time, Some(word)],
                None => [Some(word), time, None],
            };
            let about = words::list(parts.into_iter().flatten());
            let has_routine = self
                .routines
                .iter()
                .any(|r| Some(&r.id) == t.routine.as_ref());
            let runs = self.session.is_live() && self.task.as_ref() == Some(&t.id);
            TaskRow {
                id: t.id.as_str().into(),
                name: t.name.as_str().into(),
                category,
                about,
                planned: t.minutes > 0 && !t.done,
                part: (spent / f64::from(t.minutes.max(1))).min(1.0) as f32,
                done: t.done,
                late: t.is_late(today),
                starts: has_routine && !t.done && !runs,
            }
        };
        let (open, done): (Vec<_>, Vec<_>) = self.tasks.iter().partition(|t| !t.done);
        g.set_has_done(!done.is_empty());
        let rows = by_due(open).into_iter().chain(done).map(row).collect();
        view::refresh(g.get_tasks(), rows, |rows| g.set_tasks(rows));
    }

    /// The detail of a task. It is false when the task is gone.
    pub fn show_task(&self, g: &MyDay, id: &str) -> bool {
        let Some(t) = self.find_task(Some(id)) else {
            return false;
        };
        g.set_name(t.name.as_str().into());
        g.set_task_category(position(&CATEGORIES, &t.category));
        let names = self.routines.iter().map(|r| words::name(&r.name));
        let names: Vec<SharedString> = std::iter::once(tr!("None")).chain(names).collect();
        g.set_task_routines(model(names));
        let place = self
            .routines
            .iter()
            .position(|r| Some(&r.id) == t.routine.as_ref());
        g.set_task_routine(place.map_or(0, |k| k as i32 + 1));
        let today = self.moment().day;
        g.set_due(match t.due {
            None => tr!("No date"),
            Some(day) if day == today => tr!("Today"),
            Some(day) => short_date(day),
        });
        g.set_due_note(match t.due {
            None => tr!("Tap + or enter the day of the month"),
            Some(_) if t.is_late(today) => tr!("Overdue"),
            Some(day) => weekday(day),
        });
        g.set_minutes(t.minutes.to_string().into());
        g.set_task_spent(tr!("{0} spent", view::span(self.spent(t))));
        true
    }

    /// The task of the session that ended, for the finish.
    pub fn show_kept_task(&self, w: &TimerWindow) {
        let kept = self
            .records
            .iter()
            .rfind(|r| Some(&r.id) == self.kept.as_ref());
        let id = kept.and_then(|r| r.task.as_ref()).map(|t| t.id.as_str());
        let note = self.find_task(id).map(|t| {
            let spent = (self.spent(t) / 60.0).floor();
            TaskNote {
                name: t.name.as_str().into(),
                about: match t.minutes {
                    0 => tr!("{0} min. Did you finish it?", spent),
                    minutes => tr!("{0} of {1} min. Did you finish it?", spent, minutes),
                },
                done: t.done,
            }
        });
        w.set_task(note.unwrap_or_default());
    }

    fn finish_task(&mut self, done: bool) {
        let kept = self
            .records
            .iter()
            .rfind(|r| Some(&r.id) == self.kept.as_ref());
        let id = kept.and_then(|r| r.task.as_ref()).map(|t| t.id.clone());
        if let Some(id) = id {
            self.change_task(&id, |t| t.done = done);
        }
    }
}

/// Such as "Due today" or "Due 4 Jan".
fn due_words(day: i32, today: i32) -> SharedString {
    match day - today {
        ..0 => tr!("Overdue"),
        0 => tr!("Due today"),
        1 => tr!("Due tomorrow"),
        _ => tr!("Due {0}", short_date(day)),
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let g = window.global::<MyDay>();
    on!(app, window, on_finish_task, |a, done| a.finish_task(done));
    on!(app, g, on_add_task, |a, name| a.add_task(&name));
    on!(app, g, on_tick_task, |a, id, done| a
        .change_task(&id, |t| t.done = done));
    on!(app, g, on_open_task, |a, id| a.open_task(&id));
    on!(app, g, on_run_task, |a, id| a.start_task(&id));
    on!(app, g, on_clear_done, |a| a.clear_done_tasks());
    on!(
        app,
        g,
        on_set_task_name,
        |a, name| if !name.trim().is_empty() {
            a.edit_task(|t| t.name = name.trim().into());
        }
    );
    on!(app, g, on_pick_task_category, |a, n| a
        .edit_task(|t| t.category = CATEGORIES[n as usize]));
    on!(app, g, on_pick_task_routine, |a, n| {
        let id = usize::try_from(n - 1).ok().and_then(|k| a.routines.get(k));
        let id = id.map(|r| r.id.clone());
        a.edit_task(|t| t.routine = id);
    });
    on!(app, g, on_step_task, |a, n| a.edit_task(|t| {
        t.plan_minutes(t.minutes.saturating_add_signed(n * STEP));
    }));
    on!(app, g, on_step_due, |a, n| {
        let today = a.moment().day;
        a.edit_task(|t| t.step_due(n, today));
    });
    on!(app, g, on_enter_due, |a, text| a.enter_due(&text));
    on!(app, g, on_enter_task, |a, text| {
        match text.trim().parse() {
            Ok(minutes) => a.edit_task(|t| t.plan_minutes(minutes)),
            Err(_) => a.show_my_day(),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::{Controller, Outside};
    use slint::Model;

    #[test]
    fn a_due_date_is_set_shown_and_taken_away() {
        i_slint_backend_testing::init_no_event_loop();
        // The day of this clock is 29 December.
        let c = Controller::new(Outside {
            now: Some(605.0),
            ..Outside::default()
        })
        .expect("a window");
        c.visit(1);
        let g = c.window.global::<MyDay>();
        g.invoke_add_task("First".into());
        g.invoke_add_task("Second".into());
        let row = |n| g.get_tasks().row_data(n).expect("a task");
        let second = row(1).id;
        g.invoke_open_task(second.clone());
        assert_eq!(g.get_due(), "No date");
        g.invoke_step_due(1);
        assert_eq!(g.get_due(), "Today");
        assert_eq!(
            (row(0).id, row(0).about),
            (second, "Due today, Work".into())
        );
        g.invoke_step_due(1);
        assert_eq!(row(0).about, "Due tomorrow, Work");
        g.invoke_enter_due("4".into());
        assert_eq!(
            (g.get_due(), g.get_due_note()),
            ("4 Jan".into(), "Monday".into())
        );
        assert_eq!(row(0).about, "Due 4 Jan, Work");
        g.invoke_enter_due("soon".into());
        assert_eq!(g.get_due(), "4 Jan", "a word changes nothing");
        c.app.borrow_mut().edit_task(|t| t.due = Some(20_810));
        assert!(row(0).late && row(0).about.starts_with("Overdue"));
        g.invoke_enter_due("".into());
        assert_eq!(
            (g.get_due(), row(0).name),
            ("No date".into(), "First".into())
        );
    }
}
