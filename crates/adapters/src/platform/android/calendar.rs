//! The calendars that the apps of a phone share. The class `Meetings` reads and writes them.

use super::question::Question;
use super::{Permission, activity, java};
use crate::calendar::ours::{Block, Plan, Shelf, block_of, notes};
use crate::calendar::{Entry, Listed, Problem, Source};
use jni::objects::{JClass, JObject, JString};
use jni::{Env, jni_sig, jni_str};
use serde::Deserialize;
use std::time::Duration;

/// Whether the app can read a calendar of the system.
pub const HAS_CALENDAR: bool = true;

/// Android asks for both with one question.
const PERMISSIONS: &[&str] = &[
    "android.permission.READ_CALENDAR",
    "android.permission.WRITE_CALENDAR",
];

static QUESTION: Question = Question::new();

/// The app is in front again, so the person answered a question that was open.
pub fn back_in_front() {
    QUESTION.back_in_front();
}

#[derive(Default)]
pub struct SystemCalendar {
    hidden: Vec<String>,
}

#[derive(Deserialize)]
struct Calendar {
    id: String,
    name: String,
    writable: bool,
}

/// One day of an event.
#[derive(Deserialize)]
struct Event {
    /// The ID for a change.
    event: String,
    calendar: String,
    /// It stays the same when the meeting moves.
    id: String,
    name: String,
    from: i64,
    to: i64,
    notes: String,
    takes_time: bool,
}

/// Runs a call with the class. The log says that it failed, and nothing of an event.
fn with_meetings<T>(
    call: impl FnOnce(&mut Env, &JClass, &JObject) -> java::Result<T>,
) -> Result<T, Problem> {
    let app = activity().ok_or(Problem::Offline)?;
    let class = jni_str!("com.midmari.app.Meetings");
    java::with_class(&app, class, call).map_err(|e| {
        eprintln!("The calendars of the phone do not answer: {e}");
        Problem::Offline
    })
}

fn read<T: for<'a> Deserialize<'a>>(text: Option<String>) -> Result<T, Problem> {
    serde_json::from_str(&text.unwrap_or_default()).map_err(|_| Problem::Offline)
}

fn events(from: i64, to: i64) -> Result<Vec<Event>, Problem> {
    read(with_meetings(|env, meetings, activity| {
        let found = env.call_static_method(
            meetings,
            jni_str!("events"),
            jni_sig!("(Landroid/content/Context;JJ)Ljava/lang/String;"),
            &[activity.into(), from.into(), to.into()],
        )?;
        java::text(env, found.l()?)
    })?)
}

impl SystemCalendar {
    pub fn permission() -> Permission {
        QUESTION.permission(PERMISSIONS)
    }

    /// Asks the person, and waits for the answer.
    pub fn ask(&self) {
        QUESTION.ask(PERMISSIONS);
        while QUESTION.is_open() && activity().is_some() {
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// The names of the calendars, for the settings.
    pub fn calendars(&self) -> Vec<Listed> {
        let found = with_meetings(|env, meetings, activity| {
            let found = env.call_static_method(
                meetings,
                jni_str!("calendars"),
                jni_sig!("(Landroid/content/Context;)Ljava/lang/String;"),
                &[activity.into()],
            )?;
            java::text(env, found.l()?)
        });
        let all: Vec<Calendar> = found.and_then(read).unwrap_or_default();
        let mut all: Vec<_> = all
            .into_iter()
            .map(|c| Listed {
                id: c.id,
                name: c.name,
                writable: c.writable,
            })
            .collect();
        all.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        all
    }

    /// Leaves these calendars out.
    pub fn hide(&mut self, hidden: &[String]) {
        self.hidden = hidden.to_vec();
    }
}

impl Source for SystemCalendar {
    fn read(&mut self, from: i64, to: i64, mark: &str) -> Result<Vec<Entry>, Problem> {
        let mut found = events(from, to)?;
        found.retain(|e| {
            e.takes_time && !self.hidden.contains(&e.calendar) && block_of(&e.notes, mark).is_none()
        });
        let entries = found.into_iter().map(|e| Entry {
            id: e.id,
            name: e.name,
            from: e.from,
            to: e.to,
        });
        Ok(entries.collect())
    }
}

impl Shelf for SystemCalendar {
    fn marked(&mut self, plan: &Plan) -> Result<Vec<(String, Block)>, Problem> {
        let all = self.calendars();
        if !all.iter().any(|c| c.id == plan.calendar && c.writable) {
            return Err(Problem::ReadOnly);
        }
        let ours = events(plan.from, plan.to)?.into_iter().filter_map(|e| {
            let block = Block {
                id: block_of(&e.notes, &plan.mark)?.into(),
                name: e.name,
                from: e.from,
                to: e.to,
            };
            (e.calendar == plan.calendar).then_some((e.event, block))
        });
        Ok(ours.collect())
    }

    fn put(&mut self, plan: &Plan, event: Option<&str>, block: &Block) -> Result<(), Problem> {
        let taken = with_meetings(|env, meetings, activity| {
            let calendar = JString::from_str(env, &plan.calendar)?;
            let event = JString::from_str(env, event.unwrap_or_default())?;
            let name = JString::from_str(env, &block.name)?;
            let notes = JString::from_str(env, notes(&plan.mark, &block.id))?;
            env.call_static_method(
                meetings,
                jni_str!("put"),
                jni_sig!(
                    "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JJLjava/lang/String;)Z"
                ),
                &[
                    activity.into(),
                    (&calendar).into(),
                    (&event).into(),
                    (&name).into(),
                    block.from.into(),
                    block.to.into(),
                    (&notes).into(),
                ],
            )?
            .z()
        })?;
        taken.then_some(()).ok_or(Problem::ReadOnly)
    }

    fn remove(&mut self, event: &str) -> Result<(), Problem> {
        let gone = with_meetings(|env, meetings, activity| {
            let event = JString::from_str(env, event)?;
            env.call_static_method(
                meetings,
                jni_str!("remove"),
                jni_sig!("(Landroid/content/Context;Ljava/lang/String;)Z"),
                &[activity.into(), (&event).into()],
            )?
            .z()
        })?;
        gone.then_some(()).ok_or(Problem::ReadOnly)
    }
}
