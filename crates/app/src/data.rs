//! The files of the app: an export of everything or of one routine, and the import on another device.

use crate::controller::{App, Handle, News, Shared, command};
use crate::keeper::Data;
use crate::view_model as view;
use crate::words::{self, tr};
use midmari_adapters::import::{Added, Folders};
use midmari_adapters::storage::{new_id, write_routine};
use midmari_adapters::{files, platform, table};
use midmari_core::history::Record;
use midmari_core::routine::Routine;
use slint::{ComponentHandle, SharedString};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What came of an export or an import.
pub(crate) enum DataNews {
    Exported(Result<PathBuf, String>),
    /// A file with one routine, or the table of the history.
    Saved(Result<PathBuf, String>),
    Imported(Result<Box<Added>, String>),
}

/// A number, and the function that gives it its word.
type Count = (usize, fn(usize) -> SharedString);

/// The counts that are not zero, with their words.
pub(crate) fn counted(all: &[Count]) -> Vec<SharedString> {
    let some = all.iter().filter(|(n, _)| *n > 0);
    some.map(|(n, count)| count(*n)).collect()
}

/// The path means nothing on a phone, because a person finds the file by its name.
fn saved_as(path: &Path) -> SharedString {
    let name = path.file_name().filter(|_| !platform::HAS_DESKTOP);
    tr!("Saved as {0}", name.map_or(path, Path::new).display())
}

/// The names of the columns, then each session, the oldest one first. A number is whole, so it reads the same in each country.
fn history_rows(records: &[Record]) -> Vec<Vec<String>> {
    let names = [
        tr!("Date"),
        tr!("Starts"),
        tr!("Routine"),
        tr!("Category"),
        tr!("Task"),
        tr!("Focus time (min)"),
        tr!("Total time (min)"),
        tr!("Distance (m)"),
        tr!("Stopped early"),
        tr!("Added manually"),
        tr!("Note"),
    ];
    let mut over: Vec<&Record> = records.iter().filter(|r| r.over).collect();
    over.sort_by_key(|r| (r.day, r.minute, r.started));
    let whole = |n: f64| format!("{}", n.round());
    let yes = |on: bool| if on { tr!("Yes").into() } else { String::new() };
    let row = |r: &Record| {
        vec![
            crate::clock::file_date(r.day),
            view::clock(f64::from(r.minute)),
            words::name(&r.name).into(),
            view::category_name(r.category).into(),
            r.task.as_ref().map_or_else(String::new, |t| t.name.clone()),
            whole(r.focus() / 60.0),
            whole(r.ran() / 60.0),
            whole(r.meters()),
            yes(r.stopped_early()),
            yes(r.by_hand),
            r.note.clone(),
        ]
    };
    let names = names.into_iter().map(Into::into).collect();
    std::iter::once(names)
        .chain(over.into_iter().map(row))
        .collect()
}

/// What an import says at its end.
fn story(added: &Added) -> SharedString {
    let all = &added.all;
    let new = counted(&[
        (all.records.len(), words::sessions),
        (all.routines.len(), words::routines),
        (all.scenes.len(), words::scenes),
        (all.sounds.len(), words::sounds),
        (all.goals.len(), words::goals),
        (all.tasks.len(), words::tasks),
        (all.plans.len(), words::planned_routines),
        (all.meetings.len(), words::meetings),
    ]);
    let left = counted(&[
        (added.scenes_left, words::scenes),
        (added.sounds_left, words::sounds),
    ]);
    let first = if new.is_empty() {
        tr!("Nothing new in this file")
    } else {
        tr!("Added {0}", words::list(new))
    };
    if left.is_empty() {
        return first;
    }
    let left = words::list(left);
    tr!(
        "{0}. Not added: {1}. Exported files don't include pictures and sounds.",
        first,
        left
    )
}

impl App {
    /// Writes all data to a file in the folder of downloads.
    pub fn export(&mut self) {
        if self.data == Data::Failed {
            return self.tell_export(tr!("Couldn't save the file"));
        }
        let (Some(folder), Some(storage)) = (platform::downloads_folder(), &self.storage) else {
            return self.tell_export(tr!("Couldn't find a folder to save the file in"));
        };
        let path = folder.join(format!(
            "midmari-{}.json",
            crate::clock::file_date(self.moment().day)
        ));
        let app = Handle::of(self);
        storage.export(path.clone(), move |result| {
            let given = result.and_then(|()| platform::give(&path).map_err(|e| e.to_string()));
            app.tell(News::Data(DataNews::Exported(given.map(|()| path))));
        });
    }

    /// Writes a routine to a file for another person. A new ID keeps it apart from what they have.
    pub fn send_routine(&mut self, routine: &Routine) {
        let Some(folder) = platform::downloads_folder() else {
            return self.say(tr!("Couldn't find a folder to save the file in"));
        };
        let routine = routine.to_send(new_id());
        let name = files::file_name(&routine.name);
        let name = if name.is_empty() { "routine" } else { &name };
        let path = folder.join(format!("midmari-{name}.json"));
        self.save(path, move |path| {
            write_routine(&routine, path).map_err(|e| e.to_string())
        });
    }

    /// Writes the history to a table, with one row for each session.
    pub fn export_history(&mut self) {
        let Some(folder) = platform::downloads_folder() else {
            return self.say(tr!("Couldn't find a folder to save the file in"));
        };
        let day = crate::clock::file_date(self.moment().day);
        let rows = history_rows(&self.records);
        self.save(folder.join(format!("midmari-{day}.csv")), move |path| {
            table::write(&rows, path).map_err(|e| e.to_string())
        });
    }

    /// Writes a file away from the screen, and gives it to the person.
    fn save(
        &self,
        path: PathBuf,
        write: impl FnOnce(&Path) -> Result<(), String> + Send + 'static,
    ) {
        let app = Handle::of(self);
        std::thread::spawn(move || {
            let given =
                write(&path).and_then(|()| platform::give(&path).map_err(|e| e.to_string()));
            app.tell(News::Data(DataNews::Saved(given.map(|()| path))));
        });
    }

    /// Shows it on the timer and in the settings, because each has a button for the export.
    fn tell_export(&mut self, text: SharedString) {
        if let Some(w) = self.window.upgrade() {
            w.global::<crate::SettingsPanel>()
                .set_data_note(text.clone());
        }
        self.say(text);
    }

    fn tell_import(&self, text: SharedString) {
        if let Some(w) = self.window.upgrade() {
            w.global::<crate::SettingsPanel>().set_import_note(text);
        }
    }

    /// Adds what the file has and this device does not.
    fn import(&mut self, path: PathBuf) {
        let (Data::Ready, Some(storage)) = (self.data, &self.storage) else {
            return self.tell_import(tr!("Couldn't load your history. The timer still works."));
        };
        let folders = Folders {
            pictures: self.pictures.folder().map(Into::into),
            sounds: self.sound_folder.clone(),
        };
        let app = Handle::of(self);
        storage.import(path, self.moment().day, folders, move |result| {
            app.tell(News::Data(DataNews::Imported(result.map(Box::new))));
        });
    }

    pub fn hear_data(&mut self, news: DataNews) {
        match news {
            DataNews::Exported(Ok(path)) => {
                self.tell_export(saved_as(&path));
            }
            DataNews::Exported(Err(e)) => {
                eprintln!("The export failed: {e}");
                self.tell_export(tr!("Couldn't save the file"));
            }
            DataNews::Saved(Ok(path)) => self.say(saved_as(&path)),
            DataNews::Saved(Err(e)) => {
                eprintln!("A file is not saved: {e}");
                self.say(tr!("Couldn't save the file"));
            }
            DataNews::Imported(Ok(added)) => {
                let text = story(&added);
                self.take_import(*added);
                self.tell_import(text);
            }
            DataNews::Imported(Err(e)) => {
                eprintln!("The import failed: {e}");
                self.tell_import(tr!(
                    "This file can't be opened. Choose a file exported from Midmari."
                ));
            }
        }
    }

    /// The database has it already. A session that runs goes on as it is.
    fn take_import(&mut self, added: Added) {
        let new = added.all;
        for look in new.scenes {
            self.scenes.put(look);
        }
        for sound in new.sounds {
            self.sounds.add(sound);
        }
        self.take_routines(new.routines);
        self.goals.extend(new.goals);
        self.tasks.extend(new.tasks);
        self.records.extend(new.records);
        self.records.sort_by_key(|r| r.started);
        self.load_day(new.plans, new.meetings, new.repeats);
        self.show_menu();
        self.show_sound_names();
        self.use_scenes();
        self.show_stats();
    }
}

/// Asks for a file, and gives it to the app.
fn pick(app: &Shared) {
    let weak = Rc::downgrade(app);
    let picked = files::pick(
        &tr!("Choose an exported file"),
        &tr!("Midmari files"),
        files::EXPORTS,
    );
    let done = slint::spawn_local(async move {
        if let (Some(path), Some(app)) = (picked.await, weak.upgrade()) {
            command(&app, |a| a.import(path));
        }
    });
    if let Err(e) = done {
        eprintln!("The window for files does not open: {e}");
    }
}

pub(crate) fn connect(window: &crate::TimerWindow, app: &Shared) {
    let weak = Rc::downgrade(app);
    window.global::<crate::SettingsPanel>().on_import(move || {
        if let Some(app) = weak.upgrade() {
            pick(&app);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::{Controller, Outside};
    use crate::{SettingsPanel, Stats};
    use midmari_core::history::{ForTask, Past};
    use slint::Model;
    use std::time::{Duration, Instant};

    const FILE: &str = r#"{"app": "Midmari", "format": 1,
        "routines": [{"id": "r1", "name": "Rowing", "category": "training", "rounds": 3, "prepare_seconds": 0,
            "skip_last_rest": false, "treadmill": false, "slack": false, "sound": "bell", "scene": "none", "steps": [
            {"name": "Row", "kind": "focus", "seconds": 60, "speed_kmh": null, "scene": null, "waits": false, "ends_routine": false}]}],
        "sounds": [{"id": "sound-8", "name": "Gong", "file": "gong.mp3"}],
        "sessions": [{"id": "s1", "routine_id": "r1", "routine": "Rowing", "category": "training",
            "started_at": "2026-12-28T10:00:00Z", "local_date": "2026-12-28", "local_time": "10:00:00",
            "step": 0, "seconds_left": 0, "note": "", "by_hand": false, "task_id": null, "task": null, "steps": [
            {"name": "Row", "kind": "focus", "round": 1, "place": 0, "seconds": 60, "seconds_done": 60, "speed_kmh": null,
            "meters": 0, "scene": "none", "waits": false}]}]}"#;

    /// Imports the file, and returns what the settings say then.
    fn import(app: &Controller, file: &Path) -> SharedString {
        let panel = app.window.global::<SettingsPanel>();
        panel.set_import_note("".into());
        command(&app.app, |a| a.import(file.into()));
        until(app, || panel.get_import_note() != "");
        panel.get_import_note()
    }

    /// Lets the thread of the database work until something is true.
    fn until(app: &Controller, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(20), "no answer came");
            std::thread::sleep(Duration::from_millis(5));
            command(&app.app, App::hear);
        }
    }

    #[test]
    fn the_history_is_a_table_with_the_oldest_session_first() {
        let _window = crate::words::tests::english();
        let routine = &midmari_core::routine::presets()[0];
        let session = |day, minutes| {
            let mut past = Past::new(routine, 20_815, 900);
            (past.day, past.minutes) = (day, minutes);
            past.record(new_id(), 0)
        };
        let mut open = session(20_815, 5);
        open.over = false;
        let mut walk = session(20_814, 45);
        (walk.steps[0].meters, walk.left, walk.by_hand) = (1234.6, 60.0, false);
        walk.note = "Slow".into();
        walk.task = Some(ForTask {
            id: "t".into(),
            name: "Report".into(),
        });
        let rows = history_rows(&[session(20_815, 30), open, walk]);
        assert_eq!(rows.len(), 3, "the session that runs is not in it");
        assert!(rows.iter().all(|row| row.len() == rows[0].len()));
        assert_eq!(
            rows[1].join("|"),
            "2026-12-27|14:30|Training|Training|Report|45|45|1235|Yes||Slow"
        );
        assert_eq!(
            rows[2].join("|"),
            "2026-12-28|14:30|Training|Training||30|30|0||Yes|"
        );
    }

    #[test]
    fn an_import_shows_at_once_and_a_second_one_changes_nothing() {
        i_slint_backend_testing::init_no_event_loop();
        let folder = std::env::temp_dir().join(new_id());
        std::fs::create_dir_all(&folder).unwrap();
        let app = Controller::new(Outside {
            data: Some(folder.join("data")),
            sounds: Some(folder.join("sounds")),
            ..Outside::default()
        })
        .unwrap();
        app.open_data();
        until(&app, || app.app.borrow().data == Data::Ready);
        app.visit(3);
        let count = || app.app.borrow().routines.len();
        let (before, file) = (count(), folder.join("all.json"));

        std::fs::write(&file, "a letter").unwrap();
        assert!(import(&app, &file).starts_with("This file can't be opened"));
        assert_eq!(count(), before);

        std::fs::write(&file, FILE).unwrap();
        assert_eq!(
            import(&app, &file),
            "Added 1 session, 1 routine. Not added: 1 sound. Exported files don't include pictures and sounds."
        );
        assert_eq!(count(), before + 1);
        let history = app.window.global::<Stats>().get_days();
        let rows: Vec<_> = history
            .iter()
            .flat_map(|day| day.rows.iter().collect::<Vec<_>>())
            .collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "Rowing");
        assert!(import(&app, &file).starts_with("Nothing new in this file. Not added: 1 sound"));
        assert_eq!(count(), before + 1);
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
