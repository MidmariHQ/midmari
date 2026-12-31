//! The routines, the goals, and the sessions, in one SQLite database. All SQL of the app is here.
//!
//! One thread owns the connection, so the screen never waits for the disk.

use crate::import::{Added, Folders, import};
use crate::names::Named;
use midmari_core::history::{ForTask, Goal, Record};
use midmari_core::planner::{Meeting, Planned};
use midmari_core::repeat::Repeat;
use midmari_core::routine::{OwnId, Routine, Scene, Sound, Step};
use midmari_core::scene::Look;
use midmari_core::session::Step as Ran;
use midmari_core::sound::OwnSound;
use midmari_core::status::{Kept, Status};
use midmari_core::task::Task;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{Connection, Result, Row, ToSql, Transaction, params};
use rusqlite_migration::{M, Migrations};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

const STEPS: &[M] = &[M::up(include_str!("../migrations/01-tables.sql")).foreign_key_check()];
const MIGRATIONS: Migrations = Migrations::from_slice(STEPS);

/// Everything in the database.
#[derive(Default, Debug, PartialEq)]
pub struct Saved {
    pub routines: Vec<Routine>,
    /// The scenes that a person made or changed.
    pub scenes: Vec<Look>,
    /// The sounds that a person added.
    pub sounds: Vec<OwnSound>,
    pub goals: Vec<Goal>,
    pub records: Vec<Record>,
    pub plans: Vec<Planned>,
    pub repeats: Vec<Repeat>,
    pub tasks: Vec<Task>,
    /// The meetings that a person added, each with its day.
    pub meetings: Vec<(i32, Meeting)>,
    /// The Slack status that did not come back yet.
    pub slack: Option<Kept>,
}

type Job = Box<dyn FnOnce(&mut Connection) -> Result<()> + Send>;

pub struct Storage {
    /// Nothing ends the thread.
    jobs: Sender<Option<Job>>,
    worker: Option<JoinHandle<()>>,
}

/// A new ID, different from every other.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The same for a scene or a sound of a person.
pub fn new_own_id() -> OwnId {
    OwnId(uuid::Uuid::new_v4().as_u128())
}

impl Storage {
    /// Opens the database and reads all of it. `loaded` and `failed` run on the thread of the database.
    /// When it does not open, `loaded` gets the reason, and nothing is saved.
    pub fn open(
        path: PathBuf,
        loaded: impl FnOnce(std::result::Result<Saved, String>) + Send + 'static,
        failed: impl Fn(String) + Send + 'static,
    ) -> Self {
        let (jobs, inbox) = channel::<Option<Job>>();
        let worker = std::thread::spawn(move || {
            let mut db = match open(&path).and_then(|db| Ok((read(&db)?, db))) {
                Ok((saved, db)) => {
                    loaded(Ok(saved));
                    db
                }
                Err(e) => return loaded(Err(e.to_string())),
            };
            while let Ok(Some(job)) = inbox.recv() {
                if let Err(e) = job(&mut db) {
                    failed(e.to_string());
                }
            }
        });
        Self {
            jobs,
            worker: Some(worker),
        }
    }

    fn run(&self, job: impl FnOnce(&mut Connection) -> Result<()> + Send + 'static) {
        // The channel is closed when the database did not open. The app knows that already.
        let _ = self.jobs.send(Some(Box::new(job)));
    }

    fn write(&self, job: impl FnOnce(&Transaction) -> Result<()> + Send + 'static) {
        self.run(|db| {
            let change = db.transaction()?;
            job(&change)?;
            change.commit()
        });
    }

    pub fn save_routine(&self, routine: &Routine) {
        let routine = routine.clone();
        self.write(move |db| save_routine(db, &routine));
    }

    pub fn delete_routine(&self, id: &str) {
        self.delete("DELETE FROM routines WHERE id = ?1", id);
    }

    pub fn save_scene(&self, look: &Look) {
        let look = look.clone();
        self.write(move |db| save_scene(db, &look));
    }

    pub fn delete_scene(&self, scene: Scene) {
        self.delete("DELETE FROM scenes WHERE id = ?1", &scene.word());
    }

    pub fn save_sound(&self, sound: &OwnSound) {
        let sound = sound.clone();
        self.write(move |db| save_sound(db, &sound));
    }

    pub fn delete_sound(&self, id: OwnId) {
        self.delete("DELETE FROM sounds WHERE id = ?1", &Sound::Own(id).word());
    }

    pub fn save_goal(&self, goal: &Goal) {
        let goal = goal.clone();
        self.write(move |db| save_goal(db, &goal));
    }

    pub fn delete_goal(&self, id: &str) {
        self.delete("DELETE FROM goals WHERE id = ?1", id);
    }

    pub fn save_record(&self, record: &Record) {
        let record = record.clone();
        self.write(move |db| save_record(db, &record));
    }

    pub fn delete_record(&self, id: &str) {
        self.delete("DELETE FROM sessions WHERE id = ?1", id);
    }

    pub fn save_plan(&self, plan: &Planned) {
        let plan = plan.clone();
        self.write(move |db| save_plan(db, &plan));
    }

    pub fn delete_plan(&self, id: &str) {
        self.delete("DELETE FROM planned_routines WHERE id = ?1", id);
    }

    pub fn save_repeat(&self, repeat: &Repeat) {
        let repeat = repeat.clone();
        self.write(move |db| save_repeat(db, &repeat));
    }

    pub fn delete_repeat(&self, id: &str) {
        self.delete("DELETE FROM repeats WHERE id = ?1", id);
    }

    pub fn save_task(&self, task: &Task) {
        let task = task.clone();
        self.write(move |db| save_task(db, &task));
    }

    pub fn delete_task(&self, id: &str) {
        self.delete("DELETE FROM tasks WHERE id = ?1", id);
    }

    pub fn save_meeting(&self, day: i32, meeting: &Meeting) {
        let meeting = meeting.clone();
        self.write(move |db| save_meeting(db, day, &meeting));
    }

    pub fn delete_meeting(&self, id: &str) {
        self.delete("DELETE FROM meetings WHERE id = ?1", id);
    }

    /// Forgets the plans and the meetings of the days before this one.
    pub fn forget_days_before(&self, day: i32) {
        self.write(move |db| {
            db.execute("DELETE FROM planned_routines WHERE day < ?1", [day])?;
            db.execute("DELETE FROM meetings WHERE day < ?1", [day])
                .map(drop)
        });
    }

    fn delete(&self, sql: &'static str, id: &str) {
        let id = id.to_owned();
        self.write(move |db| db.execute(sql, [id]).map(drop));
    }

    /// Saves the earlier Slack status, or forgets it, from another thread. It answers after the write.
    pub fn slack_keeper(&self) -> impl Fn(Option<&Kept>) -> bool + Send + 'static {
        let jobs = self.jobs.clone();
        move |kept| {
            let kept = kept.cloned();
            let (done, wait) = channel();
            let job: Job = Box::new(move |db| {
                save_slack(db, kept.as_ref())?;
                let _ = done.send(());
                Ok(())
            });
            jobs.send(Some(job)).is_ok() && wait.recv().is_ok()
        }
    }

    /// Deletes every record, also from the free pages of the file.
    pub fn delete_all(&self) {
        self.run(|db| {
            db.execute_batch(
                "BEGIN; DELETE FROM routines; DELETE FROM scenes; DELETE FROM sounds; DELETE FROM goals; DELETE FROM sessions; DELETE FROM planned_routines; DELETE FROM repeats; DELETE FROM tasks; DELETE FROM meetings; COMMIT; VACUUM;",
            )
        });
    }

    /// Writes every record to a JSON file that other programs can read.
    pub fn export(
        &self,
        path: PathBuf,
        done: impl FnOnce(std::result::Result<(), String>) + Send + 'static,
    ) {
        self.run(move |db| {
            done(write_export(db, &path).map_err(|e| e.to_string()));
            Ok(())
        });
    }
}

impl Storage {
    /// Adds what an exported file has and this device does not.
    pub fn import(
        &self,
        path: PathBuf,
        today: i32,
        folders: Folders,
        done: impl FnOnce(std::result::Result<Added, String>) + Send + 'static,
    ) {
        self.run(move |db| {
            done(import(db, &path, today, &folders).map_err(|e| e.to_string()));
            Ok(())
        });
    }
}

impl Drop for Storage {
    /// Waits until the last change is on the disk.
    fn drop(&mut self) {
        let _ = self.jobs.send(None);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn open(path: &std::path::Path) -> std::result::Result<Connection, Box<dyn std::error::Error>> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    prepare(Connection::open(path)?)
}

type Failure = Box<dyn std::error::Error>;

fn write_export(db: &Connection, path: &Path) -> std::result::Result<(), Failure> {
    let text: String = db.query_row(include_str!("export.sql"), [], |row| row.get(0))?;
    Ok(std::fs::write(path, text)?)
}

/// Writes an export that holds one routine. A database in memory makes it, so every file has the same form.
pub fn write_routine(routine: &Routine, path: &Path) -> std::result::Result<(), Failure> {
    let mut db = prepare(Connection::open_in_memory()?)?;
    let change = db.transaction()?;
    save_routine(&change, routine)?;
    change.commit()?;
    write_export(&db, path)
}

fn prepare(mut db: Connection) -> std::result::Result<Connection, Box<dyn std::error::Error>> {
    // A crash in the middle of a write loses that write at most, and never the file.
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", true)?;
    MIGRATIONS.to_latest(&mut db)?;
    Ok(db)
}

/// A value that the database holds as its word.
struct Word<T>(T);

impl<T: Named> ToSql for Word<T> {
    fn to_sql(&self) -> Result<ToSqlOutput<'_>> {
        Ok(match self.0.word() {
            Cow::Borrowed(word) => word.into(),
            Cow::Owned(word) => word.into(),
        })
    }
}

impl<T: Named> FromSql for Word<T> {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let word = value.as_str()?;
        T::from_word(word)
            .map(Word)
            .ok_or_else(|| FromSqlError::Other(format!("unknown word: {word}").into()))
    }
}

fn word<T: Named>(row: &Row, name: &str) -> Result<T> {
    row.get::<_, Word<T>>(name).map(|w| w.0)
}

fn word_or_none<T: Named>(row: &Row, name: &str) -> Result<Option<T>> {
    row.get::<_, Option<Word<T>>>(name).map(|w| w.map(|w| w.0))
}

fn all<T>(db: &Connection, sql: &str, of: impl FnMut(&Row) -> Result<T>) -> Result<Vec<T>> {
    db.prepare(sql)?.query_map([], of)?.collect()
}

fn read(db: &Connection) -> std::result::Result<Saved, Box<dyn std::error::Error>> {
    let mut routines = all(
        db,
        "SELECT * FROM routines ORDER BY created_at, rowid",
        |r| {
            Ok(Routine {
                id: r.get("id")?,
                name: r.get("name")?,
                category: word(r, "category")?,
                steps: Vec::new(),
                rounds: r.get("rounds")?,
                prepare: r.get("prepare_seconds")?,
                last: None,
                skip_last_rest: r.get("skip_last_rest")?,
                sound: word(r, "sound")?,
                scene: word(r, "scene")?,
                treadmill: r.get("treadmill")?,
                slack: r.get("slack")?,
                preset: false,
            })
        },
    )?;
    let mut steps = db.prepare("SELECT * FROM steps WHERE routine_id = ?1 ORDER BY position")?;
    for routine in &mut routines {
        let found = steps.query_map([&routine.id], |r| {
            let step = Step {
                name: r.get("name")?,
                kind: word(r, "kind")?,
                secs: r.get("seconds")?,
                speed: r.get("speed")?,
                scene: word_or_none(r, "scene")?,
                waits: r.get("waits")?,
            };
            Ok((r.get::<_, bool>("ends_routine")?, step))
        })?;
        for step in found {
            match step? {
                (true, step) => routine.last = Some(step),
                (false, step) => routine.steps.push(step),
            }
        }
    }
    // The app counts on at least one step.
    routines.retain(|r| !r.steps.is_empty());
    let scenes = all(db, "SELECT * FROM scenes ORDER BY created_at, rowid", |r| {
        Ok(Look {
            scene: word(r, "id")?,
            name: r.get("name")?,
            picture: r.get("picture")?,
            picture_light: r.get("picture_light")?,
            shows: word(r, "shows")?,
            movement: word(r, "movement")?,
            noise: word(r, "sound")?,
            volume: r.get("volume")?,
        })
    })?;
    let mut sounds = Vec::new();
    let rows = "SELECT * FROM sounds ORDER BY created_at, rowid";
    for (sound, name, file) in all(db, rows, |r| {
        Ok((word(r, "id")?, r.get("name")?, r.get("file")?))
    })? {
        if let Sound::Own(id) = sound {
            sounds.push(OwnSound { id, name, file });
        }
    }
    let goals = all(db, "SELECT * FROM goals ORDER BY created_at, rowid", |r| {
        Ok(Goal {
            id: r.get("id")?,
            measure: word(r, "measure")?,
            amount: r.get("amount")?,
            period: word(r, "period")?,
            category: word_or_none(r, "category")?,
            weekdays: r.get("weekdays")?,
        })
    })?;
    let mut records = all(db, "SELECT * FROM sessions ORDER BY id", |r| {
        Ok(Record {
            id: r.get("id")?,
            routine: r.get("routine_id")?,
            name: r.get("routine_name")?,
            category: word(r, "category")?,
            task: match (r.get("task_id")?, r.get("task_name")?) {
                (Some(id), Some(name)) => Some(ForTask { id, name }),
                _ => None,
            },
            started: r.get("started_at")?,
            day: r.get("day")?,
            minute: r.get("minute")?,
            steps: Vec::new(),
            index: r.get("step")?,
            left: r.get("seconds_left")?,
            over: r.get("is_over")?,
            note: r.get("note")?,
            by_hand: r.get("by_hand")?,
        })
    })?;
    // Both lists have the same order, so one pass puts each step into its session.
    let mut k = 0;
    let sql = "SELECT * FROM session_steps ORDER BY session_id, position";
    let mut steps = db.prepare(sql)?;
    let mut rows = steps.query([])?;
    while let Some(r) = rows.next()? {
        let session: String = r.get("session_id")?;
        while records[k].id != session {
            k += 1;
        }
        records[k].steps.push(Ran {
            name: r.get("name")?,
            kind: word(r, "kind")?,
            secs: r.get("seconds")?,
            speed: r.get("speed")?,
            scene: word(r, "scene")?,
            waits: r.get("waits")?,
            round: r.get("round")?,
            place: r.get("place")?,
            ran: r.get("seconds_done")?,
            meters: r.get("meters")?,
        });
    }
    let plans = all(
        db,
        "SELECT * FROM planned_routines ORDER BY created_at, rowid",
        |r| {
            Ok(Planned {
                id: r.get("id")?,
                routine: r.get("routine_id")?,
                day: r.get("day")?,
                at: r.get("minute")?,
                rounds: r.get("rounds")?,
                keeps: r.get("keeps_place")?,
                task: r.get("task_id")?,
                repeat: r.get("repeat_id")?,
            })
        },
    )?;
    let repeats = all(
        db,
        "SELECT * FROM repeats ORDER BY created_at, rowid",
        |r| {
            Ok(Repeat {
                id: r.get("id")?,
                routine: r.get("routine_id")?,
                task: r.get("task_id")?,
                at: r.get("minute")?,
                rounds: r.get("rounds")?,
                days: word(r, "days")?,
                made: r.get("made_day")?,
            })
        },
    )?;
    let tasks = all(db, "SELECT * FROM tasks ORDER BY created_at, rowid", |r| {
        Ok(Task {
            id: r.get("id")?,
            name: r.get("name")?,
            category: word(r, "category")?,
            routine: r.get("routine_id")?,
            minutes: r.get("minutes")?,
            due: r.get("due_day")?,
            done: r.get("is_done")?,
        })
    })?;
    let meetings = all(db, "SELECT * FROM meetings ORDER BY day, minute", |r| {
        let from: f64 = r.get("minute")?;
        let meeting = Meeting {
            id: r.get("id")?,
            name: r.get("name")?,
            from,
            to: from + r.get::<_, f64>("minutes")?,
            by_hand: true,
        };
        Ok((r.get("day")?, meeting))
    })?;
    let slack = all(db, "SELECT * FROM slack_before", |r| {
        Ok(Kept {
            before: Status {
                text: r.get("text")?,
                emoji: r.get("emoji")?,
                until: r.get("ends_at")?,
            },
            ours: Status {
                text: r.get("our_text")?,
                emoji: r.get("our_emoji")?,
                until: r.get("our_ends_at")?,
            },
            quiet_until: r.get("quiet_until")?,
        })
    })?;
    Ok(Saved {
        routines,
        scenes,
        sounds,
        goals,
        records,
        plans,
        repeats,
        tasks,
        meetings,
        slack: slack.into_iter().next(),
    })
}

pub(crate) fn save_routine(db: &Transaction, r: &Routine) -> Result<()> {
    db.execute(
        "INSERT INTO routines (id, name, category, rounds, prepare_seconds, skip_last_rest,
             treadmill, sound, scene, slack, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, unixepoch())
         ON CONFLICT (id) DO UPDATE SET name = ?2, category = ?3, rounds = ?4, prepare_seconds = ?5,
             skip_last_rest = ?6, treadmill = ?7, sound = ?8, scene = ?9, slack = ?10, changed_at = unixepoch()",
        params![
            r.id,
            r.name,
            Word(r.category),
            r.rounds,
            r.prepare,
            r.skip_last_rest,
            r.treadmill,
            Word(r.sound),
            Word(r.scene),
            r.slack
        ],
    )?;
    db.execute("DELETE FROM steps WHERE routine_id = ?1", [&r.id])?;
    let steps = r.steps.iter().map(|s| (s, false));
    let last = r.last.iter().map(|s| (s, true));
    for (position, (s, ends)) in steps.chain(last).enumerate() {
        db.execute(
            "INSERT INTO steps (routine_id, position, ends_routine, name, kind, seconds, speed, scene, waits)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                r.id,
                position,
                ends,
                s.name,
                Word(s.kind),
                s.secs,
                s.speed,
                s.scene.map(Word),
                s.waits
            ],
        )?;
    }
    Ok(())
}

pub(crate) fn save_scene(db: &Transaction, l: &Look) -> Result<()> {
    db.execute(
        "INSERT INTO scenes (id, name, picture, picture_light, movement, sound, volume, shows, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, unixepoch())
         ON CONFLICT (id) DO UPDATE SET name = ?2, picture = ?3, picture_light = ?4, movement = ?5,
             sound = ?6, volume = ?7, shows = ?8, changed_at = unixepoch()",
        params![
            Word(l.scene),
            l.name,
            l.picture,
            l.picture_light,
            Word(l.movement),
            Word(l.noise),
            l.volume,
            Word(l.shows)
        ],
    )
    .map(drop)
}

pub(crate) fn save_sound(db: &Transaction, s: &OwnSound) -> Result<()> {
    db.execute(
        "INSERT INTO sounds (id, name, file, changed_at) VALUES (?1, ?2, ?3, unixepoch())
         ON CONFLICT (id) DO UPDATE SET name = ?2, file = ?3, changed_at = unixepoch()",
        params![Word(Sound::Own(s.id)), s.name, s.file],
    )
    .map(drop)
}

fn save_slack(db: &Connection, kept: Option<&Kept>) -> Result<()> {
    let Some(k) = kept else {
        return db.execute("DELETE FROM slack_before", []).map(drop);
    };
    db.execute(
        "INSERT OR REPLACE INTO slack_before (id, text, emoji, ends_at, our_text, our_emoji,
             our_ends_at, quiet_until, changed_at)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, unixepoch())",
        params![
            k.before.text,
            k.before.emoji,
            k.before.until,
            k.ours.text,
            k.ours.emoji,
            k.ours.until,
            k.quiet_until
        ],
    )
    .map(drop)
}

pub(crate) fn save_goal(db: &Transaction, g: &Goal) -> Result<()> {
    db.execute(
        "INSERT INTO goals (id, measure, amount, period, category, weekdays, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, unixepoch())
         ON CONFLICT (id) DO UPDATE SET measure = ?2, amount = ?3, period = ?4, category = ?5,
             weekdays = ?6, changed_at = unixepoch()",
        params![
            g.id,
            Word(g.measure),
            g.amount,
            Word(g.period),
            g.category.map(Word),
            g.weekdays
        ],
    )
    .map(drop)
}

pub(crate) fn save_plan(db: &Transaction, p: &Planned) -> Result<()> {
    db.execute(
        "INSERT INTO planned_routines (id, routine_id, day, minute, rounds, keeps_place, task_id,
             repeat_id, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, unixepoch())
         ON CONFLICT (id) DO UPDATE SET routine_id = ?2, day = ?3, minute = ?4, rounds = ?5,
             keeps_place = ?6, task_id = ?7, repeat_id = ?8, changed_at = unixepoch()",
        params![
            p.id,
            p.routine,
            p.day,
            p.at as i64,
            p.rounds,
            p.keeps,
            p.task,
            p.repeat
        ],
    )
    .map(drop)
}

pub(crate) fn save_repeat(db: &Transaction, r: &Repeat) -> Result<()> {
    db.execute(
        "INSERT INTO repeats (id, routine_id, task_id, minute, rounds, days, made_day, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, unixepoch())
         ON CONFLICT (id) DO UPDATE SET routine_id = ?2, task_id = ?3, minute = ?4, rounds = ?5,
             days = ?6, made_day = ?7, changed_at = unixepoch()",
        params![
            r.id,
            r.routine,
            r.task,
            r.at as i64,
            r.rounds,
            Word(r.days),
            r.made
        ],
    )
    .map(drop)
}

pub(crate) fn save_task(db: &Transaction, t: &Task) -> Result<()> {
    db.execute(
        "INSERT INTO tasks (id, name, category, routine_id, minutes, is_done, due_day, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, unixepoch())
         ON CONFLICT (id) DO UPDATE SET name = ?2, category = ?3, routine_id = ?4, minutes = ?5,
             is_done = ?6, due_day = ?7, changed_at = unixepoch()",
        params![
            t.id,
            t.name,
            Word(t.category),
            t.routine,
            t.minutes,
            t.done,
            t.due
        ],
    )
    .map(drop)
}

pub(crate) fn save_meeting(db: &Transaction, day: i32, m: &Meeting) -> Result<()> {
    db.execute(
        "INSERT INTO meetings (id, name, day, minute, minutes, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, unixepoch())
         ON CONFLICT (id) DO UPDATE SET name = ?2, day = ?3, minute = ?4, minutes = ?5,
             changed_at = unixepoch()",
        params![m.id, m.name, day, m.from as i64, (m.to - m.from) as i64],
    )
    .map(drop)
}

pub(crate) fn save_record(db: &Transaction, r: &Record) -> Result<()> {
    db.execute(
        "INSERT INTO sessions (id, routine_id, routine_name, category, started_at, day, minute,
             step, seconds_left, is_over, note, task_id, task_name, by_hand, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, unixepoch())
         ON CONFLICT (id) DO UPDATE SET step = ?8, seconds_left = ?9, is_over = ?10, note = ?11,
             changed_at = unixepoch()",
        params![
            r.id,
            r.routine,
            r.name,
            Word(r.category),
            r.started,
            r.day,
            r.minute,
            r.index,
            r.left,
            r.over,
            r.note,
            r.task.as_ref().map(|t| &t.id),
            r.task.as_ref().map(|t| &t.name),
            r.by_hand
        ],
    )?;
    db.execute("DELETE FROM session_steps WHERE session_id = ?1", [&r.id])?;
    for (position, s) in r.steps.iter().enumerate() {
        db.execute(
            "INSERT INTO session_steps (session_id, position, round, place, name, kind, seconds,
                 seconds_done, speed, meters, scene, waits)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                r.id,
                position,
                s.round,
                s.place,
                s.name,
                Word(s.kind),
                s.secs,
                s.ran,
                s.speed,
                s.meters,
                Word(s.scene),
                s.waits
            ],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use midmari_core::history::{Measure, Period};
    use midmari_core::repeat::Days;
    use midmari_core::routine::{Category, Kind, presets};
    use midmari_core::scene::{MOVEMENTS, Movement, Noise, Shown};
    use midmari_core::session::Session;

    fn memory() -> Connection {
        prepare(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn change(db: &mut Connection, f: impl FnOnce(&Transaction) -> Result<()>) -> Result<()> {
        let t = db.transaction()?;
        f(&t)?;
        t.commit()
    }

    fn record(s: &Session, id: &str) -> Record {
        let mut r = Record {
            id: id.into(),
            routine: s.routine.id.clone(),
            name: s.routine.name.clone(),
            category: s.routine.category,
            task: None,
            started: 1_798_500_000,
            day: 20_816,
            minute: 600,
            steps: vec![],
            index: 0,
            left: 0.0,
            over: false,
            note: String::new(),
            by_hand: false,
        };
        r.follow(s);
        r
    }

    fn walk() -> Session {
        let mut s = Session::new(presets().pop().expect("a preset"));
        s.toggle();
        s.advance(1600.0);
        s
    }

    #[test]
    fn every_migration_applies() {
        MIGRATIONS.validate().unwrap();
    }

    #[test]
    fn everything_comes_back_as_it_was() {
        let mut db = memory();
        let mut r = Routine::fresh("r1".into(), Sound::Whistle, Scene::NightTrain);
        r.use_treadmill(true);
        r.slack = true;
        r.end_with_long_rest(true);
        r.steps[0].scene = Some(Scene::RainyRoom);
        r.steps[1].waits = true;
        let g = Goal {
            id: "g1".into(),
            measure: Measure::Sessions,
            amount: 3,
            period: Period::Week,
            category: Some(Category::Training),
            weekdays: false,
        };
        let open = record(&walk(), "s1");
        change(&mut db, |t| {
            save_routine(t, &r)?;
            save_goal(t, &g)?;
            save_record(t, &open)
        })
        .unwrap();
        let saved = read(&db).unwrap();
        assert_eq!(saved.routines, [r.clone()]);
        assert_eq!(saved.goals, [g]);
        assert_eq!(saved.records, [open]);

        r.steps.pop();
        r.last = None;
        r.name = "Shorter".into();
        change(&mut db, |t| save_routine(t, &r)).unwrap();
        assert_eq!(read(&db).unwrap().routines, [r]);
    }

    #[test]
    fn a_scene_comes_back_and_a_deleted_one_harms_no_routine() {
        let mut db = memory();
        let id = new_own_id();
        let mut mine = Look::new(id);
        mine.take_picture("a.jpg".into(), "Our garden");
        mine.set_light_picture(Some("b.png".into()));
        mine.movement = Some(Movement::Petals);
        mine.noise = Noise::Of(Scene::RainyRoom);
        mine.volume = 0.5;
        let mut train = Look::original(Scene::NightTrain);
        train.noise = Noise::Silent;
        train.shows = Shown::Scene(Scene::LanternNight);
        let mut r = Routine::fresh("r1".into(), Sound::Bell, mine.scene);
        r.steps[0].scene = Some(mine.scene);
        let mut s = Session::new(r.clone());
        s.toggle();
        let open = record(&s, "s1");
        change(&mut db, |t| {
            save_scene(t, &mine)?;
            save_scene(t, &train)?;
            save_routine(t, &r)?;
            save_record(t, &open)
        })
        .unwrap();
        assert_eq!(read(&db).unwrap().scenes, [mine, train]);
        db.execute("DELETE FROM scenes", []).unwrap();
        let saved = read(&db).unwrap();
        assert_eq!((saved.routines, saved.records), (vec![r], vec![open]));
    }

    #[test]
    fn every_movement_has_a_word() {
        for movement in MOVEMENTS.map(Some).into_iter().chain([None]) {
            assert_eq!(Named::from_word(&movement.word()), Some(movement));
        }
    }

    #[test]
    fn a_sound_comes_back_and_a_deleted_one_harms_nothing() {
        let mut db = memory();
        let gong = OwnSound::new(new_own_id(), "Gong", "a.mp3".into());
        let r = Routine::fresh("r1".into(), Sound::Own(gong.id), Scene::Plain);
        let mut train = Look::original(Scene::NightTrain);
        train.noise = Noise::File(gong.id);
        change(&mut db, |t| {
            save_sound(t, &gong)?;
            save_scene(t, &train)?;
            save_routine(t, &r)
        })
        .unwrap();
        assert_eq!(read(&db).unwrap().sounds, [gong]);
        db.execute("DELETE FROM sounds", []).unwrap();
        let saved = read(&db).unwrap();
        assert_eq!((saved.routines, saved.scenes), (vec![r], vec![train]));
    }

    #[test]
    fn steps_find_their_session_in_any_order() {
        let mut db = memory();
        let s = walk();
        let mut all: Vec<_> = ["b", "c", "a"].map(|id| record(&s, id)).into();
        for (k, r) in all.iter_mut().enumerate() {
            r.over = true;
            r.steps.truncate(k);
            change(&mut db, |t| save_record(t, r)).unwrap();
        }
        let saved = read(&db).unwrap().records;
        let steps: Vec<_> = saved
            .iter()
            .map(|r| (r.id.as_str(), r.steps.len()))
            .collect();
        assert_eq!(steps, [("a", 2), ("b", 0), ("c", 1)]);
    }

    #[test]
    fn a_day_comes_back_and_the_days_before_it_go() {
        let folder = std::env::temp_dir().join(new_id());
        let load = || {
            let (to, from) = channel();
            let path = folder.join("midmari.db");
            let storage = Storage::open(path, move |s| to.send(s).unwrap(), |e| panic!("{e}"));
            (storage, from.recv().unwrap().unwrap())
        };
        let plan = |day| Planned {
            id: format!("p{day}"),
            routine: "preset-pomodoro".into(),
            day,
            at: 885.0,
            rounds: 4,
            keeps: day == 2,
            task: (day == 2).then(|| "t1".into()),
            repeat: (day == 2).then(|| "r1".into()),
        };
        let meeting = |day| Meeting {
            id: format!("m{day}"),
            name: "Dentist".into(),
            from: 900.0,
            to: 930.0,
            by_hand: true,
        };
        let (storage, _) = load();
        for day in [1, 2] {
            storage.save_plan(&plan(day));
            storage.save_meeting(day, &meeting(day));
        }
        let repeat = Repeat::of(&plan(2), "r1".into(), Days::Weekly(3));
        storage.save_repeat(&repeat);
        let mut task = Task {
            id: "t1".into(),
            name: "Report".into(),
            category: Category::Work,
            routine: Some("preset-pomodoro".into()),
            minutes: 90,
            due: Some(20_816),
            done: false,
        };
        storage.save_task(&task);
        task.done = true;
        storage.save_task(&task);
        drop(storage);
        let (storage, saved) = load();
        assert_eq!(saved.plans, [plan(1), plan(2)]);
        assert_eq!(saved.meetings, [(1, meeting(1)), (2, meeting(2))]);
        storage.forget_days_before(2);
        drop(storage);
        let (storage, saved) = load();
        assert_eq!(saved.plans, [plan(2)]);
        assert_eq!(saved.meetings, [(2, meeting(2))]);
        assert_eq!((saved.repeats, saved.tasks), (vec![repeat], vec![task]));
        storage.delete_repeat("r1");
        storage.delete_task("t1");
        storage.delete_plan("p2");
        storage.delete_meeting("m2");
        drop(storage);
        assert_eq!(load().1, Saved::default());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_one_session_is_open() {
        let mut db = memory();
        let s = walk();
        change(&mut db, |t| save_record(t, &record(&s, "s1"))).unwrap();
        assert!(change(&mut db, |t| save_record(t, &record(&s, "s2"))).is_err());
        assert_eq!(read(&db).unwrap().records.len(), 1);
    }

    #[test]
    fn a_change_of_a_preset_keeps_its_sessions_and_plans() {
        let mut db = memory();
        let mut r = presets().pop().expect("a preset");
        (r.rounds, r.preset) = (7, false);
        let plan = Planned {
            id: "p1".into(),
            routine: r.id.clone(),
            day: 1,
            at: 600.0,
            rounds: 4,
            keeps: false,
            task: None,
            repeat: None,
        };
        change(&mut db, |t| {
            save_record(t, &record(&walk(), "s1"))?;
            save_plan(t, &plan)?;
            save_routine(t, &r)
        })
        .unwrap();
        assert_eq!(read(&db).unwrap().routines, [r.clone()]);
        db.execute("DELETE FROM routines WHERE id = ?1", [&r.id])
            .unwrap();
        let saved = read(&db).unwrap();
        assert_eq!((saved.routines.len(), saved.records.len()), (0, 1));
        assert_eq!(saved.plans, [plan]);
    }

    #[test]
    fn a_session_outlives_its_routine() {
        let mut db = memory();
        let r = Routine::fresh("r1".into(), Sound::Bell, Scene::Plain);
        let mut s = Session::new(r.clone());
        s.toggle();
        change(&mut db, |t| {
            save_routine(t, &r)?;
            save_record(t, &record(&s, "s1"))
        })
        .unwrap();
        db.execute("DELETE FROM routines", []).unwrap();
        let saved = read(&db).unwrap();
        assert_eq!((saved.routines.len(), saved.records.len()), (0, 1));
        let left: i32 = db
            .query_row("SELECT count(*) FROM steps", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn the_file_keeps_what_was_saved_and_can_be_exported() {
        let folder = std::env::temp_dir().join(new_id());
        let path = folder.join("midmari.db");
        let load = |path: &PathBuf| {
            let (to, from) = channel();
            let storage = Storage::open(
                path.clone(),
                move |saved| to.send(saved).unwrap(),
                |e| panic!("{e}"),
            );
            (storage, from.recv().unwrap().unwrap())
        };
        let (storage, saved) = load(&path);
        assert_eq!(saved, Saved::default());
        let mut done = record(&walk(), "s1");
        done.over = true;
        done.note = "It said \"yes\"".into();
        done.task = Some(ForTask {
            id: "t1".into(),
            name: "Report".into(),
        });
        storage.save_record(&done);
        storage.save_task(&Task {
            id: "t1".into(),
            name: "Report".into(),
            category: Category::Work,
            routine: None,
            minutes: 0,
            due: Some(20_816),
            done: false,
        });
        drop(storage);
        let (storage, saved) = load(&path);
        assert_eq!(saved.records, [done]);
        let file = folder.join("all.json");
        storage.export(file.clone(), |result| result.unwrap());
        storage.delete_all();
        drop(storage);
        let text = std::fs::read_to_string(file).unwrap();
        assert!(text.contains(r#""note":"It said \"yes\"""#), "{text}");
        assert!(text.contains(r#""steps":[{"name":"Work""#), "{text}");
        assert!(text.contains(r#""task":"Report""#), "{text}");
        assert!(text.contains(r#""due_date":"2026-12-29""#), "{text}");
        assert_eq!(load(&path).1, Saved::default());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_earlier_slack_status_survives_a_crash() {
        let folder = std::env::temp_dir().join(new_id());
        let load = || {
            let (to, from) = channel();
            let path = folder.join("midmari.db");
            let storage = Storage::open(path, move |s| to.send(s).unwrap(), |e| panic!("{e}"));
            (storage, from.recv().unwrap().unwrap().slack)
        };
        let kept = Kept {
            before: Status {
                text: "At home".into(),
                emoji: ":house:".into(),
                until: None,
            },
            ours: Status::focus("Focusing", |w| format!("{w} until 10:50"), 1_000_000),
            quiet_until: Some(1_000_000),
        };
        let (storage, none) = load();
        assert_eq!(none, None);
        let keep = storage.slack_keeper();
        assert!(keep(Some(&kept)));
        drop(storage);
        assert!(!keep(Some(&kept)), "nobody writes any more");
        let (storage, back) = load();
        assert_eq!(back, Some(kept));
        assert!(storage.slack_keeper()(None));
        drop(storage);
        assert_eq!(load().1, None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_is_no_database_is_reported_and_kept() {
        let path = std::env::temp_dir().join(new_id());
        std::fs::write(&path, "This is a letter, and not a database at all.").unwrap();
        let (to, from) = channel();
        let storage = Storage::open(path.clone(), move |s| to.send(s.is_err()).unwrap(), |_| ());
        assert!(from.recv().unwrap());
        storage.save_record(&record(&walk(), "s1"));
        drop(storage);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .starts_with("This is")
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_kind_has_the_same_word_in_every_version() {
        assert_eq!(Kind::Prepare.word(), "prepare");
        assert_eq!(Measure::from_word("focus"), Some(Measure::Focus));
    }
}
