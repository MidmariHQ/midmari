//! Reads a file that the app exported, and adds what this device does not have.
//!
//! The file can come from anywhere, so each value goes through the limits of the app before it is saved.

use crate::names::Named;
use crate::storage::{self, Saved};
use jiff::Timestamp;
use jiff::civil::{Date, Time};
use midmari_core::history::{ForTask, Goal, Measure, Period, Record};
use midmari_core::planner::{Meeting, Planned};
use midmari_core::repeat::{Days, Repeat};
use midmari_core::routine::{Category, Kind, Routine, Scene, Sound, Step};
use midmari_core::scene::{Look, Movement, Noise, Shown};
use midmari_core::session::Step as Ran;
use midmari_core::sound::OwnSound;
use midmari_core::task::Task;
use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Deserializer, de::Error as _};
use std::path::{Path, PathBuf};

/// The form of the file. Another number means that this app cannot read it.
const FORMAT: u32 = 1;
/// Years of sessions are a few megabytes.
const LARGEST: u64 = 64 << 20;

type Failure = Box<dyn std::error::Error>;

/// What an import added to the database.
#[derive(Default, Debug, PartialEq)]
pub struct Added {
    pub all: Saved,
    /// The scenes and the sounds that need a file which is not on this device.
    pub scenes_left: usize,
    pub sounds_left: usize,
}

/// The folders with the copies of the pictures and the sounds. An export names these files, and does not hold them.
#[derive(Default, Clone)]
pub struct Folders {
    pub pictures: Option<PathBuf>,
    pub sounds: Option<PathBuf>,
}

/// A value that the file holds as its word.
struct Word<T>(T);

impl<'de, T: Named> Deserialize<'de> for Word<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let word = String::deserialize(from)?;
        let value = T::from_word(&word).map(Word);
        value.ok_or_else(|| D::Error::custom(format!("unknown word: {word}")))
    }
}

#[derive(Deserialize)]
struct File {
    app: String,
    format: u32,
    #[serde(default)]
    routines: Vec<RoutineRow>,
    #[serde(default)]
    scenes: Vec<SceneRow>,
    #[serde(default)]
    sounds: Vec<SoundRow>,
    #[serde(default)]
    goals: Vec<GoalRow>,
    #[serde(default)]
    planned_routines: Vec<PlanRow>,
    #[serde(default)]
    repeats: Vec<RepeatRow>,
    #[serde(default)]
    tasks: Vec<TaskRow>,
    #[serde(default)]
    meetings: Vec<MeetingRow>,
    #[serde(default)]
    sessions: Vec<SessionRow>,
}

#[derive(Deserialize)]
struct RoutineRow {
    id: String,
    name: String,
    category: Word<Category>,
    rounds: usize,
    prepare_seconds: f64,
    skip_last_rest: bool,
    treadmill: bool,
    slack: bool,
    sound: Word<Sound>,
    scene: Word<Scene>,
    steps: Vec<StepRow>,
}

#[derive(Deserialize)]
struct StepRow {
    name: String,
    kind: Word<Kind>,
    seconds: f64,
    speed_kmh: Option<f64>,
    scene: Option<Word<Scene>>,
    waits: bool,
    ends_routine: bool,
}

#[derive(Deserialize)]
struct SceneRow {
    id: Word<Scene>,
    name: String,
    picture: Option<String>,
    picture_light: Option<String>,
    shows: Word<Shown>,
    movement: Word<Option<Movement>>,
    sound: Word<Noise>,
    volume: f32,
}

#[derive(Deserialize)]
struct SoundRow {
    id: Word<Sound>,
    name: String,
    file: String,
}

#[derive(Deserialize)]
struct GoalRow {
    id: String,
    measure: Word<Measure>,
    amount: u32,
    period: Word<Period>,
    category: Option<Word<Category>>,
    weekdays: bool,
}

#[derive(Deserialize)]
struct PlanRow {
    id: String,
    routine_id: String,
    local_date: String,
    local_time: String,
    rounds: usize,
    keeps_place: bool,
    task_id: Option<String>,
    repeat_id: Option<String>,
}

#[derive(Deserialize)]
struct RepeatRow {
    id: String,
    routine_id: String,
    task_id: Option<String>,
    days: Word<Days>,
    local_time: String,
    rounds: usize,
    made_date: String,
}

#[derive(Deserialize)]
struct TaskRow {
    id: String,
    name: String,
    category: Word<Category>,
    routine_id: Option<String>,
    minutes: u32,
    due_date: Option<String>,
    is_done: bool,
}

#[derive(Deserialize)]
struct MeetingRow {
    id: String,
    name: String,
    local_date: String,
    local_time: String,
    minutes: f64,
}

#[derive(Deserialize)]
struct SessionRow {
    id: String,
    routine_id: String,
    routine: String,
    category: Word<Category>,
    started_at: String,
    local_date: String,
    local_time: String,
    step: usize,
    seconds_left: f64,
    note: String,
    by_hand: bool,
    task_id: Option<String>,
    task: Option<String>,
    steps: Vec<RanRow>,
}

#[derive(Deserialize)]
struct RanRow {
    name: String,
    kind: Word<Kind>,
    round: usize,
    place: Option<usize>,
    seconds: f64,
    seconds_done: f64,
    speed_kmh: Option<f64>,
    meters: f64,
    scene: Word<Scene>,
    waits: bool,
}

/// The days since 1970-01-01.
fn day_of(date: &str) -> Result<i32, Failure> {
    let date: Date = date.parse()?;
    Ok((date - Date::constant(1970, 1, 1)).get_days())
}

fn minute_of(time: &str) -> Result<u32, Failure> {
    let time: Time = time.parse()?;
    Ok(time.hour() as u32 * 60 + time.minute() as u32)
}

impl RoutineRow {
    fn routine(self) -> Result<Routine, Failure> {
        let mut routine = Routine {
            id: self.id,
            name: self.name,
            category: self.category.0,
            steps: Vec::new(),
            rounds: self.rounds,
            prepare: self.prepare_seconds,
            last: None,
            skip_last_rest: self.skip_last_rest,
            sound: self.sound.0,
            scene: self.scene.0,
            treadmill: self.treadmill,
            slack: self.slack,
            preset: false,
        };
        for row in self.steps {
            let step = Step {
                name: row.name,
                kind: row.kind.0,
                secs: row.seconds,
                speed: row.speed_kmh,
                scene: row.scene.map(|s| s.0),
                waits: row.waits,
            };
            if row.ends_routine {
                routine.last = Some(step);
            } else {
                routine.steps.push(step);
            }
        }
        if routine.steps.is_empty() {
            return Err("a routine without a step".into());
        }
        routine.limit();
        Ok(routine)
    }
}

impl SceneRow {
    fn look(self) -> Look {
        Look {
            scene: self.id.0,
            name: self.name,
            picture: self.picture,
            picture_light: self.picture_light,
            shows: self.shows.0,
            movement: self.movement.0,
            noise: self.sound.0,
            volume: self.volume.clamp(0.0, 1.0),
        }
    }
}

impl GoalRow {
    fn goal(self) -> Goal {
        let mut goal = Goal {
            id: self.id,
            measure: self.measure.0,
            amount: self.amount,
            period: self.period.0,
            category: self.category.map(|c| c.0),
            weekdays: self.weekdays,
        };
        goal.limit();
        goal
    }
}

impl PlanRow {
    fn plan(self) -> Result<Planned, Failure> {
        Ok(Planned {
            id: self.id,
            routine: self.routine_id,
            day: day_of(&self.local_date)?,
            at: minute_of(&self.local_time)?.into(),
            rounds: self.rounds.clamp(1, midmari_core::edit::MOST_ROUNDS),
            keeps: self.keeps_place,
            task: self.task_id,
            repeat: self.repeat_id,
        })
    }
}

impl RepeatRow {
    fn repeat(self) -> Result<Repeat, Failure> {
        Ok(Repeat {
            id: self.id,
            routine: self.routine_id,
            task: self.task_id,
            at: minute_of(&self.local_time)?.into(),
            rounds: self.rounds.clamp(1, midmari_core::edit::MOST_ROUNDS),
            days: self.days.0,
            made: day_of(&self.made_date)?,
        })
    }
}

impl TaskRow {
    fn task(self) -> Result<Task, Failure> {
        let mut task = Task {
            id: self.id,
            name: self.name,
            category: self.category.0,
            routine: self.routine_id,
            minutes: 0,
            due: self.due_date.as_deref().map(day_of).transpose()?,
            done: self.is_done,
        };
        task.plan_minutes(self.minutes);
        Ok(task)
    }
}

impl MeetingRow {
    fn meeting(self) -> Result<(i32, Meeting), Failure> {
        let mut meeting = Meeting {
            id: self.id,
            name: self.name,
            from: 0.0,
            to: 0.0,
            by_hand: true,
        };
        meeting.place(minute_of(&self.local_time)?.into(), self.minutes);
        Ok((day_of(&self.local_date)?, meeting))
    }
}

impl SessionRow {
    fn record(self) -> Result<Record, Failure> {
        let steps = self.steps.into_iter().map(|s| Ran {
            name: s.name,
            kind: s.kind.0,
            secs: s.seconds,
            speed: s.speed_kmh,
            scene: s.scene.0,
            waits: s.waits,
            round: s.round,
            place: s.place,
            ran: s.seconds_done,
            meters: s.meters,
        });
        let mut record = Record {
            id: self.id,
            routine: self.routine_id,
            name: self.routine,
            category: self.category.0,
            task: match (self.task_id, self.task) {
                (Some(id), Some(name)) => Some(ForTask { id, name }),
                _ => None,
            },
            started: self.started_at.parse::<Timestamp>()?.as_second(),
            day: day_of(&self.local_date)?,
            minute: minute_of(&self.local_time)?,
            steps: steps.collect(),
            index: self.step,
            left: self.seconds_left,
            over: true,
            note: self.note,
            by_hand: self.by_hand,
        };
        record.limit();
        Ok(record)
    }
}

/// Reads all of the file before anything is saved, so a bad one changes nothing.
fn parse(text: &str) -> Result<Saved, Failure> {
    let file: File = serde_json::from_str(text)?;
    if file.app != "Midmari" || file.format != FORMAT {
        return Err(format!("{} with format {}", file.app, file.format).into());
    }
    fn all<A, B>(rows: Vec<A>, of: impl Fn(A) -> Result<B, Failure>) -> Result<Vec<B>, Failure> {
        rows.into_iter().map(of).collect()
    }
    let sounds = file.sounds.into_iter().filter_map(|s| match s.id.0 {
        Sound::Own(id) => Some(OwnSound::new(id, &s.name, s.file)),
        _ => None,
    });
    Ok(Saved {
        routines: all(file.routines, RoutineRow::routine)?,
        scenes: file.scenes.into_iter().map(SceneRow::look).collect(),
        sounds: sounds.collect(),
        goals: file.goals.into_iter().map(GoalRow::goal).collect(),
        records: all(file.sessions, SessionRow::record)?,
        plans: all(file.planned_routines, PlanRow::plan)?,
        repeats: all(file.repeats, RepeatRow::repeat)?,
        tasks: all(file.tasks, TaskRow::task)?,
        meetings: all(file.meetings, MeetingRow::meeting)?,
        slack: None,
    })
}

/// Whether the folder has this file. A name with a path in it is none of ours.
fn has(folder: Option<&PathBuf>, name: &str) -> bool {
    let plain = Path::new(name).file_name().is_some_and(|f| f == name);
    plain && folder.is_some_and(|folder| folder.join(name).is_file())
}

/// Keeps the rows that the table does not have, and saves them.
fn add<T>(
    db: &Transaction,
    table: &str,
    rows: &mut Vec<T>,
    id: impl Fn(&T) -> String,
    save: impl Fn(&Transaction, &T) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    let mut known = db.prepare(&format!("SELECT 1 FROM {table} WHERE id = ?1"))?;
    let mut new = Vec::new();
    for row in rows.drain(..) {
        let found = known.query_row([id(&row)], |_| Ok(())).optional()?;
        if found.is_none() {
            save(db, &row)?;
            new.push(row);
        }
    }
    *rows = new;
    Ok(())
}

/// Adds what is new. What this device has stays as it is, so the same file can come twice.
fn merge(
    db: &mut Connection,
    mut all: Saved,
    today: i32,
    folders: &Folders,
) -> rusqlite::Result<Added> {
    let sounds = all.sounds.len();
    all.sounds.retain(|s| has(folders.sounds.as_ref(), &s.file));
    let sounds_left = sounds - all.sounds.len();
    let here = |file: &Option<String>| {
        let file = file.as_ref();
        file.is_none_or(|file| has(folders.pictures.as_ref(), file))
    };
    let scenes = all.scenes.len();
    all.scenes.retain(|l| here(&l.picture));
    let scenes_left = scenes - all.scenes.len();
    for look in &mut all.scenes {
        if !here(&look.picture_light) {
            look.picture_light = None;
        }
    }
    // The app forgets the days that are over.
    all.plans.retain(|p| p.day >= today);
    all.meetings.retain(|(day, _)| *day >= today);

    let change = db.transaction()?;
    let t = &change;
    add(
        t,
        "sounds",
        &mut all.sounds,
        |s| Sound::Own(s.id).word().into(),
        storage::save_sound,
    )?;
    add(
        t,
        "scenes",
        &mut all.scenes,
        |l| l.scene.word().into(),
        storage::save_scene,
    )?;
    add(
        t,
        "routines",
        &mut all.routines,
        |r| r.id.clone(),
        storage::save_routine,
    )?;
    add(
        t,
        "goals",
        &mut all.goals,
        |g| g.id.clone(),
        storage::save_goal,
    )?;
    add(
        t,
        "tasks",
        &mut all.tasks,
        |x| x.id.clone(),
        storage::save_task,
    )?;
    add(
        t,
        "repeats",
        &mut all.repeats,
        |r| r.id.clone(),
        storage::save_repeat,
    )?;
    add(
        t,
        "planned_routines",
        &mut all.plans,
        |p| p.id.clone(),
        storage::save_plan,
    )?;
    let save_meeting =
        |t: &Transaction, (day, m): &(i32, Meeting)| storage::save_meeting(t, *day, m);
    add(
        t,
        "meetings",
        &mut all.meetings,
        |(_, m)| m.id.clone(),
        save_meeting,
    )?;
    add(
        t,
        "sessions",
        &mut all.records,
        |r| r.id.clone(),
        storage::save_record,
    )?;
    change.commit()?;
    Ok(Added {
        all,
        scenes_left,
        sounds_left,
    })
}

pub(crate) fn import(
    db: &mut Connection,
    path: &Path,
    today: i32,
    folders: &Folders,
) -> Result<Added, Failure> {
    if std::fs::metadata(path)?.len() > LARGEST {
        return Err("the file is too large".into());
    }
    let all = parse(&std::fs::read_to_string(path)?)?;
    Ok(merge(db, all, today, folders)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Storage, new_id, write_routine};
    use midmari_core::routine::{OwnId, presets};
    use midmari_core::session::Session;
    use std::sync::mpsc::channel;

    const TODAY: i32 = 20_816;

    /// One device: a database, and the folders of the files.
    struct Device {
        folder: PathBuf,
        storage: Storage,
        folders: Folders,
    }

    impl Device {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(new_id());
            let folders = Folders {
                pictures: Some(folder.join("pictures")),
                sounds: Some(folder.join("sounds")),
            };
            for each in [&folders.pictures, &folders.sounds].into_iter().flatten() {
                std::fs::create_dir_all(each).unwrap();
            }
            let storage = Self::open(&folder).0;
            Self {
                folder,
                storage,
                folders,
            }
        }

        fn open(folder: &Path) -> (Storage, Saved) {
            let (to, from) = channel();
            let storage = Storage::open(
                folder.join("midmari.db"),
                move |saved| to.send(saved).unwrap(),
                |e| panic!("{e}"),
            );
            (storage, from.recv().unwrap().unwrap())
        }

        fn has(&self) -> Saved {
            Self::open(&self.folder).1
        }

        fn export(&self) -> PathBuf {
            let path = self.folder.join("all.json");
            let (to, from) = channel();
            self.storage
                .export(path.clone(), move |done| to.send(done).unwrap());
            from.recv().unwrap().unwrap();
            path
        }

        fn import(&self, path: &Path) -> Result<Added, String> {
            let (to, from) = channel();
            self.storage
                .import(path.into(), TODAY, self.folders.clone(), move |done| {
                    to.send(done).unwrap();
                });
            from.recv().unwrap()
        }

        fn gets(&self, folder: Option<&PathBuf>, name: &str) {
            std::fs::write(folder.unwrap().join(name), "x").unwrap();
            assert!(folder.unwrap().starts_with(&self.folder));
        }
    }

    impl Drop for Device {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    /// One of each thing that a person can have, with values that are not the usual ones.
    fn fill(device: &Device) {
        let storage = &device.storage;
        let mut routine = presets().pop().expect("a preset");
        (routine.rounds, routine.preset, routine.slack) = (7, false, true);
        routine.scene = Scene::Own(OwnId(7));
        routine.sound = Sound::Own(OwnId(8));
        routine.steps[0].waits = true;
        routine.last = Some(routine.steps[1].clone());
        storage.save_routine(&routine);
        let mut look = Look::new(OwnId(7));
        look.take_picture("garden.jpg".into(), "Our garden");
        look.picture_light = Some("light.jpg".into());
        look.volume = 0.5;
        storage.save_scene(&look);
        storage.save_sound(&OwnSound::new(OwnId(8), "Gong", "gong.mp3".into()));
        storage.save_goal(&Goal {
            id: "g1".into(),
            measure: Measure::Sessions,
            amount: 3,
            period: Period::Week,
            category: Some(Category::Training),
            weekdays: false,
        });
        storage.save_task(&Task {
            id: "t1".into(),
            name: "Report".into(),
            category: Category::Work,
            routine: Some(routine.id.clone()),
            minutes: 90,
            due: Some(TODAY + 2),
            done: true,
        });
        storage.save_repeat(&Repeat {
            id: "r1".into(),
            routine: routine.id.clone(),
            task: Some("t1".into()),
            at: 1_080.0,
            rounds: 2,
            days: Days::Weekdays,
            made: TODAY,
        });
        storage.save_plan(&Planned {
            id: "p1".into(),
            routine: routine.id.clone(),
            day: TODAY,
            at: 615.0,
            rounds: 3,
            keeps: true,
            task: Some("t1".into()),
            repeat: Some("r1".into()),
        });
        let mut meeting = Meeting {
            id: "m1".into(),
            name: "Planning".into(),
            from: 0.0,
            to: 0.0,
            by_hand: true,
        };
        meeting.place(840.0, 45.0);
        storage.save_meeting(TODAY, &meeting);
        storage.save_record(&record("s1", &routine));
    }

    fn record(id: &str, routine: &Routine) -> Record {
        let mut session = Session::new(routine.clone());
        session.toggle();
        session.advance(700.0);
        let mut record = Record {
            id: id.into(),
            routine: routine.id.clone(),
            name: routine.name.clone(),
            category: routine.category,
            task: Some(ForTask {
                id: "t1".into(),
                name: "Report".into(),
            }),
            started: 1_798_500_000,
            day: TODAY - 3,
            minute: 600,
            steps: Vec::new(),
            index: 0,
            left: 0.0,
            over: false,
            note: "It said \"yes\"\nand left".into(),
            by_hand: false,
        };
        record.follow(&session);
        (record.over, record.by_hand) = (true, true);
        record
    }

    #[test]
    fn an_export_opens_on_another_device_and_a_second_time_changes_nothing() {
        let (one, two) = (Device::new(), Device::new());
        fill(&one);
        two.gets(two.folders.pictures.as_ref(), "garden.jpg");
        two.gets(two.folders.pictures.as_ref(), "light.jpg");
        two.gets(two.folders.sounds.as_ref(), "gong.mp3");
        let file = one.export();
        let added = two.import(&file).unwrap();
        assert_eq!((added.scenes_left, added.sounds_left), (0, 0));
        assert_eq!(two.has(), one.has());
        assert_eq!(added.all, one.has());

        let before = std::fs::read(two.export()).unwrap();
        assert_eq!(two.import(&file).unwrap(), Added::default());
        assert_eq!(std::fs::read(two.export()).unwrap(), before);
    }

    #[test]
    fn what_this_device_has_stays_as_it_is() {
        let (one, two) = (Device::new(), Device::new());
        fill(&one);
        let mut mine = presets().pop().expect("a preset");
        (mine.rounds, mine.preset) = (2, false);
        two.storage.save_routine(&mine);
        let added = two.import(&one.export()).unwrap();
        assert!(added.all.routines.is_empty());
        assert_eq!(two.has().routines, [mine]);
    }

    #[test]
    fn a_scene_and_a_sound_without_their_files_stay_out() {
        let (one, two) = (Device::new(), Device::new());
        fill(&one);
        let added = two.import(&one.export()).unwrap();
        assert_eq!((added.scenes_left, added.sounds_left), (1, 1));
        let has = two.has();
        assert!(has.scenes.is_empty() && has.sounds.is_empty());
        assert_eq!(has.records.len(), 1);
    }

    #[test]
    fn the_session_that_runs_now_is_not_in_the_file() {
        let (one, two) = (Device::new(), Device::new());
        let mut open = record("s1", &presets()[0]);
        open.over = false;
        one.storage.save_record(&open);
        assert_eq!(two.import(&one.export()).unwrap(), Added::default());
    }

    #[test]
    fn a_day_that_is_over_brings_no_plans() {
        let (one, two) = (Device::new(), Device::new());
        fill(&one);
        let text = std::fs::read_to_string(one.export()).unwrap();
        let old = one.folder.join("old.json");
        std::fs::write(&old, text.replace("2026-12-29", "2026-12-28")).unwrap();
        let added = two.import(&old).unwrap();
        assert!(added.all.plans.is_empty() && added.all.meetings.is_empty());
        assert_eq!(added.all.tasks.len(), 1);
    }

    #[test]
    fn a_file_that_is_not_right_changes_nothing() {
        let (one, two) = (Device::new(), Device::new());
        fill(&one);
        let text = std::fs::read_to_string(one.export()).unwrap();
        for (what, bad) in [
            ("an empty file", String::new()),
            ("half a file", text[..text.len() / 2].into()),
            ("another app", text.replace("Midmari", "Other")),
            (
                "a later format",
                text.replace(r#""format":1"#, r#""format":2"#),
            ),
            (
                "a word that no app knows",
                text.replace("weekdays\"", "x\""),
            ),
            ("a wrong day", text.replace("2026-12-26", "2026-13-26")),
        ] {
            assert_ne!(bad, text, "{what}");
            let path = one.folder.join("bad.json");
            std::fs::write(&path, bad).unwrap();
            assert!(two.import(&path).is_err(), "{what}");
            assert_eq!(two.has(), Saved::default(), "{what}");
        }
        assert!(two.import(&one.folder).is_err(), "a folder");
    }

    #[test]
    fn a_file_cannot_bring_values_over_the_limits() {
        let (one, two) = (Device::new(), Device::new());
        fill(&one);
        let text = std::fs::read_to_string(one.export()).unwrap();
        let wild = text
            .replace(r#""rounds":7"#, r#""rounds":4000000"#)
            .replace("gong.mp3", "../../gong.mp3")
            .replace(r#""seconds_done":"#, r#""seconds_done":1e30,"old":"#);
        let path = one.folder.join("wild.json");
        std::fs::write(&path, wild).unwrap();
        let added = two.import(&path).unwrap();
        assert_eq!(added.sounds_left, 1);
        let most = midmari_core::edit::MOST_ROUNDS;
        assert_eq!(added.all.routines[0].rounds, most);
        assert!(added.all.records[0].steps.iter().all(|s| s.ran <= 86_400.0));
    }

    #[test]
    fn a_person_gets_a_routine_without_the_files_of_the_sender() {
        let (one, two) = (Device::new(), Device::new());
        let mut routine = presets().pop().expect("a preset");
        (routine.slack, routine.rounds) = (true, 6);
        routine.scene = Scene::Own(OwnId(7));
        routine.sound = Sound::Own(OwnId(8));
        routine.steps[0].scene = Some(Scene::Own(OwnId(7)));
        routine.steps[1].scene = Some(Scene::NightTrain);
        let sent = routine.to_send("new".into());
        let path = one.folder.join("routine.json");
        write_routine(&sent, &path).unwrap();
        let added = two.import(&path).unwrap();
        let only = Saved {
            routines: vec![sent],
            ..Saved::default()
        };
        assert_eq!((&added.all, &two.has()), (&only, &only));
        let got = &added.all.routines[0];
        assert_eq!((&got.name, got.rounds), (&routine.name, 6));
        assert_eq!((got.slack, got.preset), (false, false));
        assert_eq!((got.scene, got.sound), (Scene::Plain, Sound::Bell));
        let scenes: Vec<_> = got.steps.iter().map(|s| s.scene).collect();
        assert_eq!(scenes, [None, Some(Scene::NightTrain)]);
        assert_eq!(got.steps[0].speed, routine.steps[0].speed);
    }
}
