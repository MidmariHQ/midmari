//! My day: the timeline, its messages, the detail of one entry, and the reminders. What fits and what
//! runs into what is in `core`.

use crate::calendars::Trouble;
use crate::connect::on;
use crate::controller::{App, Purpose, Shared};
use crate::editor::ring;
use crate::stats::{model, part, time};
use crate::view_model::position;
use crate::words::{self, tr};
use crate::{DayItem, MyDay, Rows, StripPart, TimerWindow, clock, view_model as view};
use midmari_adapters::audio::Cue;
use midmari_adapters::storage::new_id;
use midmari_core::history::{Measure, Period, weekday};
use midmari_core::planner::{
    Answers, Day, GRID, Hours, MIDNIGHT, Meeting, Message, Offer, Planned, Reminders, Suggestion,
    length, next_reminder, next_start,
};
use midmari_core::repeat::{Days, Repeat};
use midmari_core::routine::Routine;
use midmari_core::session::{Session, State};
use midmari_core::task::Task;
use slint::{ComponentHandle, Model, SharedString};
use std::time::Duration;

/// How far the pointer moves an entry for each minute, in pixels.
const DRAG: f64 = 2.0;
/// The room between two rows of the list.
const BETWEEN: f64 = 10.0;
/// The least height of a suggestion: its name, and its buttons under it in a narrow window.
const OFFER: f32 = 80.0;
/// A strip with more steps than this shows fewer rounds.
const MOST_PARTS: usize = 24;
/// The length of a new meeting, in minutes.
const MEETING: f64 = 30.0;

/// The entry in the detail.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Chosen {
    Plan(Planned),
    Meeting(Meeting),
    /// The ID of a task.
    Task(String),
}

#[derive(Default)]
pub(crate) struct DayState {
    /// The day that all of this belongs to.
    today: Option<i32>,
    pub plans: Vec<Planned>,
    /// The meetings that you added.
    pub by_hand: Vec<Meeting>,
    answers: Answers,
    pub chosen: Option<Chosen>,
    /// The entry of the detail is not in the day yet.
    is_new: bool,
    /// The days on which that new entry comes again.
    new_days: Option<Days>,
    /// The app proposes a whole day, and waits for your answer.
    proposes: bool,
    /// The row that moves with the pointer: its planned routine, and whether the day has it already.
    dragged: Option<(Planned, bool, String)>,
    /// The planned routine that the timer holds now. It leaves the list when the session starts.
    pub starting: Option<String>,
    reminders: Reminders,
    /// The minute and the state of the session on the screen.
    seen: Option<(f64, State)>,
}

/// What an answer to a message does.
#[derive(Clone, PartialEq, Debug)]
enum Act {
    Rounds(String, usize),
    Move(String, f64),
    Remove(String),
    Keep(String),
    Seen,
    Connect,
    Leave,
    Again,
    Settings,
}

type MessageWords = (SharedString, SharedString, Vec<(SharedString, Act)>);

fn from_to(from: f64, to: f64) -> SharedString {
    tr!("{0} to {1}", view::clock(from), view::clock(to))
}

fn minutes(n: f64) -> SharedString {
    view::span(n * 60.0)
}

/// The routine as a planned one runs it.
fn planned_routine(routine: &Routine, rounds: usize) -> Routine {
    let mut routine = routine.clone();
    routine.rounds = rounds;
    routine
}

fn strip(routine: &Routine, rounds: usize) -> Vec<StripPart> {
    let mut steps = Session::new(planned_routine(routine, rounds)).steps;
    if steps.len() > MOST_PARTS && rounds > 1 {
        let fewer = (MOST_PARTS / routine.steps.len().max(1)).max(1);
        steps = Session::new(planned_routine(routine, fewer)).steps;
    }
    let total: f64 = steps.iter().map(|s| s.secs).sum();
    let mut start = 0.0;
    let mut parts = Vec::new();
    for step in &steps {
        parts.push(StripPart {
            start: (start / total) as f32,
            size: (step.secs / total) as f32,
            role: view::role(step.kind),
        });
        start += step.secs;
    }
    parts
}

impl App {
    /// The start of the session, in minutes after the midnight of today.
    pub fn start(&self) -> f64 {
        let days = self.moment().day - self.began.day;
        self.began.minute - f64::from(days) * MIDNIGHT
    }

    fn day_with(&self, live: bool) -> Day<'_> {
        let s = &self.settings;
        Day {
            routines: &self.routines,
            meetings: &self.meetings,
            plans: &self.day.plans,
            tasks: &self.tasks,
            live_task: (live && self.session.is_live())
                .then_some(self.task.as_deref())
                .flatten(),
            live: (live && self.session.is_live())
                .then(|| (self.start(), self.end(), &self.session.routine)),
            now: self.now(),
            hours: Hours {
                from: f64::from(s.work_starts),
                to: f64::from(s.work_ends),
                around: f64::from(s.free_around),
            },
        }
    }

    pub fn my_day(&self) -> Day<'_> {
        self.day_with(true)
    }

    /// The parts of the day beside the timer, where the session shows although it did not start yet.
    pub fn show_today(&self, w: &TimerWindow) {
        let ready = self.session.state == midmari_core::session::State::Ready;
        let start = if ready { self.now() } else { self.start() };
        let end = self.end().max(start + 1.0);
        let mut day = self.day_with(false);
        let others = day.taken("");
        day.live = Some((start, end, &self.session.routine));
        let offers = day.offers(&self.day.answers);
        let free = offers.iter().find_map(|o| {
            let name = offered(&o.suggestion?);
            (o.gap.from >= end && o.gap.to - o.gap.from >= 60.0).then_some((o.gap, name))
        });
        let today = view::today(
            &words::name(&self.session.routine.name),
            start,
            end,
            &others,
            free.as_ref().map(|(gap, name)| (*gap, name.as_str())),
        );
        w.set_day(model(today.blocks));
        w.set_hours(model(today.hours));
        let is_over = self.session.state == midmari_core::session::State::Finished;
        let warning = if is_over { "" } else { &today.warning };
        w.set_warning(warning.into());
        w.set_now(view::in_day(self.now(), start) as f32);
    }

    /// Follows the clock: a new day, the reminders, and the calendars.
    pub fn follow_day(&mut self) {
        let now = self.moment();
        if self.day.today != Some(now.day) {
            let first = self.day.today.replace(now.day).is_none();
            if !first {
                self.begin_day(now.day);
            }
        }
        self.read_calendars_when_old();
        self.remind(now.minute);
        // The day shows the running routine too, so it also follows a pause and a stop.
        let seen = (now.minute.floor(), self.session.state);
        if self.day.seen != Some(seen) {
            self.day.seen = Some(seen);
            self.show_notice();
            self.show_my_day();
        }
    }

    fn begin_day(&mut self, day: i32) {
        self.day = DayState {
            today: Some(day),
            ..DayState::default()
        };
        if let Some(storage) = &self.storage {
            storage.forget_days_before(day);
        }
        self.make_repeats(day);
        self.forget_meetings();
        self.show_notice();
    }

    /// Gives the day the planned routines that repeat, once.
    fn make_repeats(&mut self, day: i32) {
        for repeat in &mut self.repeats {
            if let Some(plan) = repeat.make(day) {
                if let Some(storage) = &self.storage {
                    storage.save_repeat(repeat);
                    storage.save_plan(&plan);
                }
                self.day.plans.push(plan);
            }
        }
    }

    /// Everything of a person is deleted.
    pub fn clear_day(&mut self) {
        self.repeats.clear();
        self.day.plans.clear();
        self.day.by_hand.clear();
        self.day.chosen = None;
        self.gather_meetings();
        self.show_my_day();
    }

    /// Takes the plans of today from the database, and forgets those of earlier days.
    pub fn load_day(
        &mut self,
        plans: Vec<Planned>,
        meetings: Vec<(i32, Meeting)>,
        repeats: Vec<Repeat>,
    ) {
        let today = self.moment().day;
        let plans = plans.into_iter().filter(|p| p.day == today);
        self.day.plans.extend(plans);
        let meetings = meetings.into_iter().filter(|(day, _)| *day == today);
        self.day.by_hand.extend(meetings.map(|(_, m)| m));
        if let Some(storage) = &self.storage {
            storage.forget_days_before(today);
        }
        for repeat in repeats {
            if self.saved_routine(&repeat.routine).is_some() {
                self.repeats.push(repeat);
            } else if let Some(storage) = &self.storage {
                storage.delete_repeat(&repeat.id);
            }
        }
        self.make_repeats(today);
        self.gather_meetings();
        self.show_my_day();
    }

    /// The time until the day needs the app, also with a hidden window.
    pub fn next_in_day(&self) -> Option<Duration> {
        if self.fixed_now.is_some() {
            return None;
        }
        let now = self.now();
        let reminder = next_reminder(&self.meetings, now).unwrap_or(MIDNIGHT);
        let secs = (reminder.min(MIDNIGHT) - now) * 60.0;
        let clock = Duration::from_secs_f64(secs.max(0.0) + 0.05);
        Some(self.next_look().map_or(clock, |look| clock.min(look)))
    }

    fn remind(&mut self, now: f64) {
        let shown = self.day.reminders.first().cloned();
        let new = self.day.reminders.follow(&self.meetings, now);
        if !new.is_empty() {
            self.play(Cue::Focus);
        }
        for m in &new {
            self.notify(&m.name, &starts_in(m, now));
        }
        if self.day.reminders.first() != shown.as_ref() {
            self.show_notice();
        }
    }

    /// The words of the reminder on the screen.
    pub fn reminder(&self) -> Option<(SharedString, SharedString)> {
        let m = self.day.reminders.first()?;
        Some((m.name.as_str().into(), starts_in(m, self.now())))
    }

    pub fn close_reminder(&mut self) {
        self.day.reminders.close_first();
        self.show_notice();
    }

    /// The message of the card, with a note such as "1 of 2".
    fn day_words(&self) -> Option<MessageWords> {
        let day = self.my_day();
        if let Some(message) = day.message(self.calendars.moved.first()) {
            return Some(self.plan_words(&message));
        }

        Some(match self.calendar_trouble()? {
            Trouble::Ask => (
                tr!("Connect your calendar to see your meetings here and plan around them."),
                SharedString::new(),
                vec![(tr!("Connect"), Act::Connect), (tr!("Not now"), Act::Leave)],
            ),
            Trouble::Refused => (
                tr!(
                    "Midmari can't access your calendar. You can still plan routines and add meetings manually."
                ),
                SharedString::new(),
                vec![
                    (tr!("Open System Settings"), Act::Connect),
                    (tr!("Continue without it"), Act::Leave),
                ],
            ),
            Trouble::Link(name, at) => {
                let mut text = tr!("Couldn't load the calendar from {0}.", name);
                if let Some(at) = at {
                    text += &format!(" {}", tr!("Meetings last updated at {0}.", view::clock(at)));
                }
                (
                    text,
                    SharedString::new(),
                    vec![
                        (tr!("Try again"), Act::Again),
                        (tr!("Settings"), Act::Settings),
                    ],
                )
            }
        })
    }

    fn plan_words(&self, message: &Message) -> MessageWords {
        let name = |plan: &Planned| self.name_of(plan);
        let move_to = |plan: &Planned, at: f64| {
            let word = tr!("Move it to {0}", view::clock(at));
            (word, Act::Move(plan.id.clone(), at))
        };
        let remove = |plan: &Planned| (tr!("Remove it"), Act::Remove(plan.id.clone()));
        let keep = |plan: &Planned| (tr!("Keep it"), Act::Keep(plan.id.clone()));
        match message {
            Message::Moved { meeting, was, plan } => {
                let (was, at) = (view::clock(*was), view::clock(meeting.from));
                let mut text = tr!("{0} moved from {1} to {2}.", meeting.name, was, at);
                let mut acts = vec![(tr!("OK"), Act::Seen)];
                if let Some((plan, free)) = plan {
                    let at = view::clock(plan.at);
                    text += &format!(" {}", tr!("This overlaps with {0} at {1}.", name(plan), at));
                    let first = free.map_or_else(|| remove(plan), |at| move_to(plan, at));
                    acts = vec![first, keep(plan)];
                }
                (text, SharedString::new(), acts)
            }
            Message::Clash {
                plan,
                with,
                rounds: fewer,
                start,
                count,
            } => {
                let text = tr!(
                    "{0} at {1} overlaps with {2} at {3}.",
                    name(plan),
                    view::clock(plan.at),
                    with.name,
                    view::clock(with.from)
                );
                let mut acts = Vec::new();
                if let Some(n) = fewer {
                    let word = tr!("Change to {0}", words::rounds(*n));
                    acts.push((word, Act::Rounds(plan.id.clone(), *n)));
                }
                acts.extend(start.map(|at| move_to(plan, at)));
                if acts.is_empty() {
                    acts.push(remove(plan));
                }
                acts.push(keep(plan));
                let note = if *count > 1 {
                    tr!("1 of {0}", count)
                } else {
                    SharedString::new()
                };
                (text, note, acts)
            }
            Message::Missed { plan, start } => {
                let text = tr!(
                    "{0} at {1} is in the past.",
                    name(plan),
                    view::clock(plan.at)
                );
                let mut acts: Vec<_> = start.map(|at| move_to(plan, at)).into_iter().collect();
                acts.push(remove(plan));
                if acts.len() < 2 {
                    acts.push(keep(plan));
                }
                (text, SharedString::new(), acts)
            }
        }
    }

    fn answer_day(&mut self, n: usize) {
        let Some((.., acts)) = self.day_words() else {
            return;
        };
        let Some((_, act)) = acts.into_iter().nth(n) else {
            return;
        };
        let name = |a: &App, id: &str| {
            let plan = a.day.plans.iter().find(|p| p.id == id);
            plan.map_or(SharedString::new(), |p| a.name_of(p))
        };
        let about_plan = !matches!(act, Act::Connect | Act::Leave | Act::Again | Act::Settings);
        if about_plan && !self.calendars.moved.is_empty() {
            self.calendars.moved.remove(0);
        }
        match act {
            Act::Rounds(id, n) => {
                let text = tr!("{0} now has {1}", name(self, &id), words::rounds(n));
                self.change_plan(text, &id, |p| p.rounds = n);
            }
            Act::Move(id, at) => {
                let text = tr!("Moved {0} to {1}", name(self, &id), view::clock(at));
                self.change_plan(text, &id, |p| p.at = at);
            }
            Act::Remove(id) => {
                let text = tr!("Removed {0}", name(self, &id));
                self.change_day(text, |a| a.day.plans.retain(|p| p.id != id));
            }
            Act::Keep(id) => {
                if let Some(plan) = self.day.plans.iter_mut().find(|p| p.id == id) {
                    plan.keeps = true;
                    if let Some(storage) = &self.storage {
                        storage.save_plan(plan);
                    }
                }
            }
            Act::Seen => {}
            Act::Connect => self.connect_calendar(),
            Act::Leave => self.leave_calendar(),
            Act::Again => self.read_calendars_again(),
            Act::Settings => self.open_settings_later(),
        }
        self.show_my_day();
    }

    fn change_plan(&mut self, text: SharedString, id: &str, change: impl FnOnce(&mut Planned)) {
        self.change_day(text, |a| {
            if let Some(plan) = a.day.plans.iter_mut().find(|p| p.id == id) {
                change(plan);
                plan.keeps = false;
            }
        });
    }

    /// Changes the entries of the day, saves them, and offers to undo it.
    fn change_day(&mut self, text: SharedString, change: impl FnOnce(&mut App)) {
        let before = (
            self.day.today,
            self.day.plans.clone(),
            self.day.by_hand.clone(),
            self.repeats.clone(),
        );
        change(self);
        self.save_day(&before.1, &before.2, &before.3);
        self.offer(text, tr!("Undo"), move |a| {
            // The entries of yesterday do not come back after midnight.
            if a.day.today != before.0 {
                return;
            }
            let plans = std::mem::replace(&mut a.day.plans, before.1);
            let by_hand = std::mem::replace(&mut a.day.by_hand, before.2);
            a.day.chosen = None;
            let repeats = std::mem::replace(&mut a.repeats, before.3);
            a.save_day(&plans, &by_hand, &repeats);
        });
    }

    /// Saves what differs from the entries before.
    fn save_day(&mut self, plans: &[Planned], by_hand: &[Meeting], repeats: &[Repeat]) {
        if let (Some(storage), Some(today)) = (&self.storage, self.day.today) {
            let day = &self.day;
            for p in day.plans.iter().filter(|p| !plans.contains(p)) {
                storage.save_plan(p);
            }
            for old in plans {
                if !day.plans.iter().any(|p| p.id == old.id) {
                    storage.delete_plan(&old.id);
                }
            }
            for m in day.by_hand.iter().filter(|m| !by_hand.contains(m)) {
                storage.save_meeting(today, m);
            }
            for old in by_hand {
                if !day.by_hand.iter().any(|m| m.id == old.id) {
                    storage.delete_meeting(&old.id);
                }
            }
            for r in self.repeats.iter().filter(|r| !repeats.contains(r)) {
                storage.save_repeat(r);
            }
            for old in repeats {
                if !self.repeats.iter().any(|r| r.id == old.id) {
                    storage.delete_repeat(&old.id);
                }
            }
        }
        self.gather_meetings();
        self.show_all();
        self.show_settings();
        self.show_my_day();
    }

    /// The planned routine behind a block. A suggestion becomes one when you accept it.
    fn find_plan(&self, block: &str) -> Option<(Planned, bool)> {
        let (kind, id) = block.split_once(':')?;
        if kind == "p" {
            let plan = self.day.plans.iter().find(|p| p.id == id)?;
            return Some((plan.clone(), true));
        }
        let offers = self.my_day().offers(&self.day.answers);
        let offer = offers.iter().find(|o| block_of(o) == block)?;
        Some((self.plan_of(offer)?, false))
    }

    fn plan_of(&self, offer: &Offer) -> Option<Planned> {
        let suggestion = offer.suggestion?;
        Some(Planned {
            id: new_id(),
            routine: suggestion.routine.id.clone(),
            day: self.moment().day,
            at: offer.gap.from,
            rounds: suggestion.rounds,
            keeps: false,
            task: suggestion.task.map(|t| t.id.clone()),
            repeat: None,
        })
    }

    fn name_of(&self, plan: &Planned) -> SharedString {
        words::name(self.my_day().name(plan))
    }

    fn accept(&mut self, block: &str) {
        if let Some((plan, false)) = self.find_plan(block) {
            let text = tr!(
                "Added {0} at {1}",
                self.name_of(&plan),
                view::clock(plan.at)
            );
            self.change_day(text, |a| a.day.plans.push(plan));
        }
    }

    /// Lights up every suggestion, for one answer to all of them.
    fn propose(&mut self, on: bool) {
        self.day.proposes = on;
        self.show_my_day();
    }

    /// Plans the whole day as proposed.
    fn use_proposal(&mut self) {
        let offers = self.my_day().offers(&self.day.answers);
        let plans: Vec<_> = offers.iter().filter_map(|o| self.plan_of(o)).collect();
        self.day.proposes = false;
        let text = words::planned(plans.len());
        self.change_day(text, |a| a.day.plans.extend(plans));
    }

    /// Answers a suggestion: another one, or none.
    fn answer_offer(&mut self, block: &str, another: bool) {
        let offers = self.my_day().offers(&self.day.answers);
        let gap = offers.iter().find(|o| block_of(o) == block).map(|o| o.gap);
        if let Some(gap) = gap {
            if another {
                self.day.answers.another(gap);
            } else {
                self.day.answers.reject(gap);
            }
            self.show_my_day();
        }
    }

    /// Moves a planned routine or a suggestion with the pointer, by a number of minutes.
    fn drag(&mut self, block: &str, by: f64) {
        let Some((mut plan, is_planned)) = self.find_plan(block) else {
            return;
        };
        let Some(routine) = self.my_day().routine(&plan).cloned() else {
            return;
        };
        plan.at += by;
        plan.settle(&routine);
        self.day.dragged = Some((plan, is_planned, block.into()));
        self.show_dragged();
    }

    fn drop_plan(&mut self) {
        let Some((plan, is_planned, _)) = self.day.dragged.take() else {
            return;
        };
        let (name, at) = (self.name_of(&plan), view::clock(plan.at));
        if is_planned {
            let same = |p: &Planned| p.id == plan.id && p.at == plan.at;
            if !self.day.plans.iter().any(same) {
                let id = plan.id.clone();
                return self
                    .change_plan(tr!("Moved {0} to {1}", name, at), &id, |p| p.at = plan.at);
            }
        } else {
            return self.change_day(tr!("Added {0} at {1}", name, at), |a| {
                a.day.plans.push(plan)
            });
        }
        self.show_my_day();
    }

    fn start_plan(&mut self, block: &str) {
        if let Some((plan, true)) = self.find_plan(block)
            && let Some(routine) = self.my_day().routine(&plan)
        {
            let routine = planned_routine(routine, plan.rounds);
            let purpose = Purpose {
                plan: Some(plan.id),
                task: plan.task,
            };
            self.begin(routine, purpose);
        }
    }

    /// The planned routine that comes next. One whose time began counts until its time is over.
    fn next_plan(&self) -> Option<&Planned> {
        let (day, now) = (self.my_day(), self.now());
        let is_ahead = |p: &&Planned| {
            let routine = day.routine(p).map(|r| planned_routine(r, p.rounds));
            routine.is_some_and(|r| p.at + r.total() / 60.0 > now)
        };
        let plans = self.day.plans.iter().filter(is_ahead);
        plans.min_by(|a, b| a.at.total_cmp(&b.at))
    }

    pub fn start_next_plan(&mut self) {
        if let Some(id) = self.next_plan().map(|p| p.id.clone()) {
            self.start_plan(&format!("p:{id}"));
        }
    }

    /// The next planned routine in the menu of the tray icon, such as "Start Pomodoro, 14:45".
    fn show_next_plan(&self) {
        if let Some(tray) = &self.tray {
            tray.set_planned(self.next_plan_words());
        }
    }

    fn next_plan_words(&self) -> SharedString {
        self.next_plan().map_or_else(SharedString::new, |p| {
            let at = view::clock(p.at).into();
            tr!("Start {0}", words::list([self.name_of(p), at]))
        })
    }

    /// The session of a planned routine began, so it leaves the list. The running block takes its place.
    pub fn close_plan(&mut self) {
        let Some(id) = self.day.starting.take() else {
            return;
        };
        self.day.plans.retain(|p| p.id != id);
        // An undo of an earlier change would bring it back.
        self.drop_offer();
        if let Some(storage) = &self.storage {
            storage.delete_plan(&id);
        }
        self.planned = Some(id.clone());
        if matches!(&self.day.chosen, Some(Chosen::Plan(p)) if p.id == id) {
            self.day.chosen = None;
        }
    }

    pub fn open_task(&mut self, id: &str) {
        self.day.is_new = false;
        self.day.chosen = Some(Chosen::Task(id.into()));
        self.show_my_day();
    }

    fn open_entry(&mut self, block: &str) {
        self.day.is_new = false;
        self.day.new_days = None;
        self.day.chosen = match block.split_once(':') {
            Some(("m", id)) => {
                let meeting = self.day.by_hand.iter().find(|m| m.id == id);
                meeting.cloned().map(Chosen::Meeting)
            }
            _ => self.find_plan(block).map(|(plan, is_planned)| {
                self.day.is_new = !is_planned;
                Chosen::Plan(plan)
            }),
        };
        self.show_my_day();
    }

    fn new_entry(&mut self, is_meeting: bool) {
        self.day.is_new = true;
        self.day.new_days = None;
        let start = next_start(self.now());
        self.day.chosen = Some(if is_meeting {
            let mut meeting = Meeting {
                id: new_id(),
                name: String::new(),
                from: 0.0,
                to: 0.0,
                by_hand: true,
            };
            meeting.place(start, MEETING);
            Chosen::Meeting(meeting)
        } else {
            let offers = self.my_day().offers(&self.day.answers);
            let offered = offers.iter().find_map(|o| self.plan_of(o));
            Chosen::Plan(offered.unwrap_or_else(|| {
                let current = &self.session.routine.id;
                let known = self.routines.iter().find(|r| r.id == *current);
                let routine = known.unwrap_or(&self.routines[0]);
                let mut plan = Planned {
                    id: new_id(),
                    routine: routine.id.clone(),
                    day: self.moment().day,
                    at: start,
                    rounds: 1,
                    keeps: false,
                    task: None,
                    repeat: None,
                };
                plan.settle(routine);
                plan
            }))
        });
        self.show_my_day();
    }

    /// Closes the entry and the proposal. A change of an entry is in the day already.
    pub fn leave_day(&mut self) {
        self.day.chosen = None;
        self.day.proposes = false;
    }

    fn close_entry(&mut self) {
        self.day.chosen = None;
        self.show_my_day();
    }

    /// Changes the entry of the detail. One that is in the day already changes there too.
    fn edit_plan(&mut self, change: impl FnOnce(&mut Planned)) {
        let Some(Chosen::Plan(plan)) = &self.day.chosen else {
            return;
        };
        let before = plan.clone();
        let mut plan = before.clone();
        change(&mut plan);
        if let Some(routine) = self.my_day().routine(&plan).cloned() {
            plan.settle(&routine);
        }
        if !self.day.is_new
            && let Some(old) = self.day.plans.iter_mut().find(|p| p.id == plan.id)
        {
            *old = plan.clone();
            if let Some(storage) = &self.storage {
                storage.save_plan(&plan);
            }
            let repeat = self.repeats.iter_mut();
            if let Some(repeat) = repeat
                .into_iter()
                .find(|r| Some(&r.id) == plan.repeat.as_ref())
            {
                repeat.follow(&before, &plan);
                if let Some(storage) = &self.storage {
                    storage.save_repeat(repeat);
                }
            }
        }
        self.day.chosen = Some(Chosen::Plan(plan));
        self.show_all();
        self.show_my_day();
    }

    /// The days on which the routine of the detail comes again.
    fn days_of(&self, plan: &Planned) -> Option<Days> {
        if self.day.is_new {
            return self.day.new_days;
        }
        let repeat = self
            .repeats
            .iter()
            .find(|r| Some(&r.id) == plan.repeat.as_ref());
        repeat.map(|r| r.days)
    }

    /// Repeats the routine of the detail, or stops that. Today keeps what it has.
    fn repeat_on(&mut self, days: Option<Days>) {
        let Some(Chosen::Plan(plan)) = &self.day.chosen else {
            return;
        };
        if self.day.is_new {
            self.day.new_days = days;
            return self.show_my_day();
        }
        let mut plan = plan.clone();
        let place = self
            .repeats
            .iter()
            .position(|r| Some(&r.id) == plan.repeat.as_ref());
        match (place, days) {
            (Some(k), Some(days)) => {
                self.repeats[k].days = days;
                if let Some(storage) = &self.storage {
                    storage.save_repeat(&self.repeats[k]);
                }
            }
            (Some(k), None) => {
                let old = self.repeats.remove(k);
                if let Some(storage) = &self.storage {
                    storage.delete_repeat(&old.id);
                }
                plan.repeat = None;
            }
            (None, Some(days)) => {
                let repeat = Repeat::of(&plan, new_id(), days);
                if let Some(storage) = &self.storage {
                    storage.save_repeat(&repeat);
                }
                plan.repeat = Some(repeat.id.clone());
                self.repeats.push(repeat);
            }
            (None, None) => plan.repeat = None,
        }
        if let Some(old) = self.day.plans.iter_mut().find(|p| p.id == plan.id) {
            old.repeat.clone_from(&plan.repeat);
            if let Some(storage) = &self.storage {
                storage.save_plan(old);
            }
        }
        self.day.chosen = Some(Chosen::Plan(plan));
        self.show_my_day();
    }

    fn edit_meeting(&mut self, change: impl FnOnce(&mut Meeting)) {
        let Some(Chosen::Meeting(meeting)) = &self.day.chosen else {
            return;
        };
        let mut meeting = meeting.clone();
        change(&mut meeting);
        if !self.day.is_new
            && !meeting.name.trim().is_empty()
            && let Some(old) = self.day.by_hand.iter_mut().find(|m| m.id == meeting.id)
        {
            old.clone_from(&meeting);
            old.name = meeting.name.trim().into();
            if let (Some(storage), Some(today)) = (&self.storage, self.day.today) {
                storage.save_meeting(today, old);
            }
            self.gather_meetings();
        }
        self.day.chosen = Some(Chosen::Meeting(meeting));
        self.show_all();
        self.show_my_day();
    }

    fn step_start(&mut self, n: i32) {
        let by = f64::from(n) * GRID;
        self.edit_plan(|p| p.at += by);
        self.edit_meeting(|m| m.place(m.from + by, m.to - m.from));
    }

    fn enter_start(&mut self, text: &str) {
        let Some(at) = view::parse_clock(text) else {
            return self.show_my_day();
        };
        self.edit_plan(|p| p.at = at);
        self.edit_meeting(|m| m.place(at, m.to - m.from));
    }

    fn put_entry(&mut self) {
        match self.day.chosen.take() {
            Some(Chosen::Plan(mut plan)) => {
                let text = tr!(
                    "Added {0} at {1}",
                    self.name_of(&plan),
                    view::clock(plan.at)
                );
                let days = self.day.new_days.take();
                self.change_day(text, |a| {
                    if let Some(days) = days {
                        let repeat = Repeat::of(&plan, new_id(), days);
                        plan.repeat = Some(repeat.id.clone());
                        a.repeats.push(repeat);
                    }
                    a.day.plans.push(plan);
                });
            }
            Some(Chosen::Meeting(mut meeting)) if !meeting.name.trim().is_empty() => {
                meeting.name = meeting.name.trim().into();
                let text = tr!("Added {0}", meeting.name);
                self.change_day(text, |a| a.day.by_hand.push(meeting));
            }
            other => self.day.chosen = other,
        }
        self.show_my_day();
    }

    fn remove_entry(&mut self) {
        match self.day.chosen.take() {
            Some(Chosen::Plan(plan)) => {
                let name = self.name_of(&plan);
                let text = if plan.repeat.is_some() {
                    tr!("Removed {0} for today", name)
                } else {
                    tr!("Removed {0}", name)
                };
                self.change_day(text, |a| a.day.plans.retain(|p| p.id != plan.id));
            }
            Some(Chosen::Meeting(meeting)) => {
                let text = tr!("Removed {0}", meeting.name.trim());
                self.change_day(text, |a| a.day.by_hand.retain(|m| m.id != meeting.id));
            }
            Some(Chosen::Task(id)) => self.delete_task(&id),
            None => {}
        }
        self.show_my_day();
    }

    fn start_entry(&mut self) {
        if let Some(Chosen::Plan(plan)) = &self.day.chosen {
            let block = format!("p:{}", plan.id);
            self.start_plan(&block);
        }
    }

    /// Shows My day, when a person can see it.
    pub fn show_my_day(&mut self) {
        self.show_next_plan();
        let Some(w) = self.window.upgrade() else {
            return;
        };
        // The block under the pointer stays where it is until you let it go.
        if w.get_screen() != 1 || w.get_home() || self.day.dragged.is_some() {
            return;
        }
        let g = w.global::<MyDay>();
        let day = self.my_day();
        let weekday = clock::weekday(self.moment().day);
        let count = self.meetings.len();
        let info = match (count, self.calendar_state()) {
            (0, Some(state)) => state,
            (0, None) => tr!("no meetings"),
            _ => words::meetings(count),
        };
        g.set_info(words::list([weekday, info]));
        let (text, note, acts) = self.day_words().unwrap_or_default();
        g.set_message(text);
        g.set_message_note(note);
        let answers = acts.into_iter().map(|(word, _)| word).collect();
        view::refresh(g.get_answers(), answers, |rows| g.set_answers(rows));
        self.show_glance(&g, &day);

        let rows = self.items(&day);
        let begins = |found: Option<&DayItem>| found.map_or(0.0, |row| row.y);
        let is_now = |row: &&DayItem| row.kind == Rows::Now || row.now >= 0.0;
        g.set_now(begins(rows.iter().find(is_now)));
        g.set_first(begins(rows.iter().find(|row| row.kind == Rows::Suggestion)));
        g.set_tall(rows.last().map_or(0.0, |row| row.y + row.size));
        view::refresh(g.get_items(), rows, |rows| g.set_items(rows));
        let offers = day.offers(&self.day.answers);
        let lengths: Vec<f64> = offers
            .iter()
            .filter_map(|o| Some(length(o.suggestion?.routine, o.suggestion?.rounds)))
            .collect();
        g.set_can_propose(!lengths.is_empty());
        g.set_proposes(self.day.proposes && !lengths.is_empty());
        g.set_proposal(words::routines(lengths.len()));
        g.set_proposal_time(minutes(lengths.iter().sum()));
        self.show_dragged();
        self.show_tasks(&g);
        self.show_entry(&g, &day);
    }

    fn show_glance(&self, g: &MyDay, day: &Day) {
        let today = self.moment().day;
        let (plans, planned) = day.planned();
        let live = if self.session.is_live() && self.began.day == today {
            self.session.focused()
        } else {
            0.0
        };
        let of_today = self.records.iter().filter(|r| r.day == today);
        let focus = of_today.map(|r| r.focus()).sum::<f64>() + live;
        let all = |g: &&midmari_core::history::Goal| {
            g.period == Period::Day && g.measure == Measure::Focus && g.category.is_none()
        };
        let goal = self.goals.iter().find(all).filter(|g| g.asks(today));
        let amount = goal.map(|g| f64::from(g.amount) * 60.0);
        g.set_planned(minutes(planned));
        g.set_planned_note(match plans {
            0 => tr!("Nothing planned"),
            n => words::routines(n),
        });
        let next = day.next(day.now);
        g.set_next(next.map_or(SharedString::default(), |(_, at)| view::clock(at).into()));
        g.set_next_name(next.map_or(SharedString::default(), |(name, _)| words::name(name)));
        g.set_focus(time(focus));
        let of = amount.map(|amount| tr!("of {0}", time(amount)));
        g.set_focus_note(of.unwrap_or_default());
        g.set_has_goal(amount.is_some());
        g.set_goal(amount.map_or(SharedString::default(), |amount| part(focus / amount)));
    }

    /// The rows of the timeline, in the order of the day.
    fn items(&self, day: &Day) -> Vec<DayItem> {
        let mut items: Vec<(f64, DayItem)> = Vec::new();
        let chosen = match &self.day.chosen {
            Some(Chosen::Plan(p)) if !self.day.is_new => p.id.as_str(),
            Some(Chosen::Meeting(m)) if !self.day.is_new => m.id.as_str(),
            _ => "",
        };
        let plans = day.plans();
        for (k, m) in day.meetings.iter().enumerate() {
            let shares = |from: f64, to: f64| from < m.to && to > m.from;
            let over = plans.iter().any(|(p, _, end)| shares(p.at, *end))
                || day.live.is_some_and(|(from, to, _)| shares(from, to))
                || day.meetings[..k].iter().any(|o| shares(o.from, o.to));
            let when = from_to(m.from, m.to);
            items.push((
                m.from,
                DayItem {
                    id: format!("m:{}", m.id).into(),
                    kind: Rows::Meeting,
                    name: m.name.as_str().into(),
                    about: minutes(m.to - m.from),
                    past: m.to <= day.now,
                    over,
                    chosen: m.id == chosen,
                    opens: m.by_hand,
                    spoken: words::list([tr!("Meeting"), m.name.as_str().into(), when.clone()]),
                    ..row(m.from, m.to)
                },
            ));
        }
        for (plan, routine, end) in &plans {
            let clashes = !day.clashes(plan).is_empty();
            items.push((
                plan.at,
                DayItem {
                    past: *end <= day.now,
                    chosen: plan.id == chosen,
                    starts: !clashes,
                    ..self.plan_item(day, plan, routine)
                },
            ));
        }
        if let Some((from, to, routine)) = day.live {
            let when = match self.session.state {
                State::Running => tr!("Running until {0}", view::clock(to)),
                State::Waiting => tr!("Waiting for you"),
                _ => tr!("Paused"),
            };
            let name = day.task(day.live_task);
            let name = name.map_or_else(|| words::name(&routine.name), |t| t.name.as_str().into());
            items.push((
                from,
                DayItem {
                    id: "live".into(),
                    kind: Rows::Live,
                    name: name.clone(),
                    about: when.clone(),
                    opens: true,
                    role: view::role(self.session.step().kind),
                    parts: model(strip(routine, routine.rounds)),
                    spoken: words::list([name, when]),
                    ..row(from, to)
                },
            ));
        }
        for offer in day.offers(&self.day.answers) {
            let gap = offer.gap;
            let id = block_of(&offer).into();
            let item = match offer.suggestion {
                None => DayItem {
                    id,
                    kind: Rows::Gap,
                    name: tr!("Free time"),
                    about: minutes(gap.to - gap.from),
                    many: offer.many > 0,
                    spoken: words::list([tr!("Free time"), from_to(gap.from, gap.to)]),
                    ..row(gap.from, gap.to)
                },
                Some(s) => {
                    let end = gap.from + length(s.routine, s.rounds);
                    let name = offered(&s);
                    let space = row(gap.from, end);
                    let mut about = minutes(end - gap.from);
                    if s.task.is_some() {
                        about = words::list([words::name(&s.routine.name), about]);
                    }
                    DayItem {
                        id,
                        kind: Rows::Suggestion,
                        name: name.clone(),
                        about,
                        lit: self.day.proposes,
                        opens: true,
                        many: offer.many > 1,
                        size: OFFER.max(space.size),
                        parts: model(strip(s.routine, s.rounds)),
                        spoken: words::list([tr!("Suggestion"), name, from_to(gap.from, end)]),
                        ..space
                    }
                }
            };
            items.push((gap.from, item));
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let spans = day.meetings.iter().map(|m| (m.from, m.to));
        let spans = spans.chain(plans.iter().map(|(p, _, end)| (p.at, *end)));
        let spans = spans.chain(day.live.map(|(from, to, _)| (from, to)));
        let runs = |(from, to): &(f64, f64)| *from <= day.now && day.now < *to;
        // The dot of light stands on the bar of what runs now, or on a row of its own.
        if let Some((from, to)) = spans.rev().find(runs) {
            let place = items.iter().rposition(|(at, _)| *at == from);
            if let Some(place) = place {
                items[place].1.now = ((day.now - from) / (to - from)) as f32;
            }
        } else {
            let place = items.partition_point(|(at, _)| *at < day.now);
            let now = DayItem {
                id: "now".into(),
                kind: Rows::Now,
                from: view::clock(day.now).into(),
                now: -1.0,
                size: 24.0,
                ..DayItem::default()
            };
            items.insert(place, (day.now, now));
        }
        let mut y = 0.0;
        let place = |(_, mut item): (f64, DayItem)| {
            item.y = y;
            y += item.size + BETWEEN as f32;
            item
        };
        items.into_iter().map(place).collect()
    }

    fn plan_item(&self, day: &Day, plan: &Planned, routine: &Routine) -> DayItem {
        let end = plan.at + length(routine, plan.rounds);
        let mut about = vec![minutes(end - plan.at), words::rounds(plan.rounds)];
        if plan.task.is_some() {
            about.insert(0, words::name(&routine.name));
        }
        let repeat = self
            .repeats
            .iter()
            .find(|r| Some(&r.id) == plan.repeat.as_ref());
        if let Some(repeat) = repeat {
            about.push(days_word(Some(repeat.days)));
        }
        let name = words::name(day.name(plan));
        DayItem {
            id: format!("p:{}", plan.id).into(),
            kind: Rows::Plan,
            name: name.clone(),
            about: words::list(about),
            opens: true,
            parts: model(strip(routine, plan.rounds)),
            spoken: words::list([tr!("Planned routine"), name, from_to(plan.at, end)]),
            ..row(plan.at, end)
        }
    }

    /// The tasks that a planned routine can have.
    fn open_tasks(&self, plan: &Planned) -> Vec<&Task> {
        let can = |t: &&Task| !t.done || Some(&t.id) == plan.task.as_ref();
        self.tasks.iter().filter(can).collect()
    }

    fn show_dragged(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let g = w.global::<MyDay>();
        let day = self.my_day();
        let item = self.day.dragged.as_ref().and_then(|(plan, _, block)| {
            let routine = day.routine(plan)?;
            let row = g.get_items().iter().find(|row| row.id == *block)?;
            Some(DayItem {
                id: row.id,
                y: row.y,
                ..self.plan_item(&day, plan, routine)
            })
        });
        g.set_drags(item.is_some());
        if let Some(item) = item {
            g.set_dragged(item);
        }
    }

    fn show_entry(&self, g: &MyDay, day: &Day) {
        g.set_is_new(self.day.is_new);
        match &self.day.chosen {
            None => g.set_detail(0),
            Some(Chosen::Plan(plan)) => {
                let Some(routine) = day.routine(plan) else {
                    return g.set_detail(0);
                };
                g.set_detail(1);
                let names = day.routines.iter().map(|r| words::name(&r.name));
                g.set_routines(model(names.collect()));
                let ids: Vec<_> = day.routines.iter().map(|r| &r.id).collect();
                g.set_routine(position(&ids, &&plan.routine));
                let long = length(routine, plan.rounds);
                g.set_ring(ring(&planned_routine(routine, plan.rounds)));
                g.set_total(minutes(long));
                g.set_when(from_to(plan.at, plan.at + long));
                let clashes = day.clashes(plan);
                let first = clashes.first();
                let clash = first.map(|x| tr!("Overlaps with {0}", words::name(x.name)));
                g.set_clash(clash.unwrap_or_default());
                g.set_starts(view::clock(plan.at).into());
                g.set_rounds(plan.rounds.to_string().into());
                let tasks = self.open_tasks(plan);
                let names = tasks.iter().map(|t| t.name.as_str().into());
                let names = std::iter::once(tr!("None")).chain(names).collect();
                g.set_plan_tasks(model(names));
                let place = tasks.iter().position(|t| Some(&t.id) == plan.task.as_ref());
                g.set_plan_task(place.map_or(0, |k| k as i32 + 1));
                let days = self.days_of(plan);
                let choices = repeats(plan, days);
                let words = choices.iter().map(|d| days_word(*d));
                g.set_repeats(model(words.collect()));
                g.set_repeat(position(&choices, &days));
            }
            Some(Chosen::Task(id)) => {
                let shows = self.show_task(g, id);
                g.set_detail(if shows { 3 } else { 0 });
            }
            Some(Chosen::Meeting(m)) => {
                g.set_detail(2);
                g.set_name(m.name.as_str().into());
                g.set_starts(view::clock(m.from).into());
                g.set_minutes(format!("{}", m.to - m.from).into());
                g.set_ends(tr!("Ends {0}", view::clock(m.to)));
                g.set_can_add(!m.name.trim().is_empty());
            }
        }
    }
}

/// The task of a suggestion, or its routine.
fn offered(s: &Suggestion) -> SharedString {
    s.task
        .map_or_else(|| words::name(&s.routine.name), |t| t.name.as_str().into())
}

/// The choices for the days on which a planned routine comes again.
fn repeats(plan: &Planned, days: Option<Days>) -> [Option<Days>; 4] {
    let weekly = match days {
        Some(Days::Weekly(n)) => n,
        _ => weekday(plan.day),
    };
    [
        None,
        Some(Days::Every),
        Some(Days::Weekdays),
        Some(Days::Weekly(weekly)),
    ]
}

fn days_word(days: Option<Days>) -> SharedString {
    match days {
        None => tr!("Doesn't repeat"),
        Some(Days::Every) => tr!("Every day"),
        Some(Days::Weekdays) => tr!("Every weekday"),
        // Day 4 since 1970 was a Monday.
        Some(Days::Weekly(n)) => clock::every(4 + n),
    }
}

fn starts_in(m: &Meeting, now: f64) -> SharedString {
    let at = view::clock(m.from);
    match (m.from - now).ceil() {
        n if n < 1.0 => tr!("Started at {0}", at),
        n => tr!("Starts in {0}, at {1}", words::minutes(n as usize), at),
    }
}

fn block_of(offer: &Offer) -> String {
    format!("g:{}", offer.gap.to)
}

/// The times and the height of a row. A longer entry is a little taller.
fn row(from: f64, to: f64) -> DayItem {
    let more = ((to - from - 30.0) * 0.35).clamp(0.0, 45.0);
    DayItem {
        from: view::clock(from).into(),
        to: view::clock(to).into(),
        now: -1.0,
        size: (52.0 + more) as f32,
        ..DayItem::default()
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let g = window.global::<MyDay>();
    on!(app, g, on_answer, |a, n| a.answer_day(n as usize));
    on!(app, g, on_open, |a, id| if id == "live" {
        a.visit(0);
    } else {
        a.open_entry(&id);
    });
    on!(app, g, on_run, |a, id| a.start_plan(&id));
    on!(app, g, on_accept, |a, id| a.accept(&id));
    on!(app, g, on_another, |a, id| a.answer_offer(&id, true));
    on!(app, g, on_reject, |a, id| a.answer_offer(&id, false));
    on!(app, g, on_drag, |a, id, y| a.drag(&id, f64::from(y) / DRAG));
    on!(app, g, on_drop, |a| a.drop_plan());
    on!(app, g, on_leave_drag, |a| {
        a.day.dragged = None;
        a.show_my_day();
    });
    on!(app, g, on_create, |a, kind| a.new_entry(kind == 1));
    on!(app, g, on_close, |a| a.close_entry());
    on!(app, g, on_put, |a| a.put_entry());
    on!(app, g, on_remove, |a| a.remove_entry());
    on!(app, g, on_start, |a| a.start_entry());
    on!(app, g, on_pick_routine, |a, n| {
        let routine = a.routines.get(n as usize).map(|r| (r.id.clone(), r.rounds));
        if let Some((id, rounds)) = routine {
            a.edit_plan(|p| (p.routine, p.rounds) = (id, rounds));
        }
    });
    on!(app, g, on_pick_task, |a, n| {
        let Some(Chosen::Plan(plan)) = &a.day.chosen else {
            return;
        };
        let tasks = a.open_tasks(plan);
        let task = usize::try_from(n - 1).ok().and_then(|k| tasks.get(k));
        let task = task.map(|t| t.id.clone());
        a.edit_plan(|p| p.task = task);
    });
    on!(app, g, on_pick_repeat, |a, n| {
        if let Some(Chosen::Plan(plan)) = &a.day.chosen {
            let choices = repeats(plan, a.days_of(plan));
            a.repeat_on(choices[n as usize]);
        }
    });
    on!(app, g, on_propose, |a| a.propose(true));
    on!(app, g, on_leave_proposal, |a| a.propose(false));
    on!(app, g, on_use_proposal, |a| a.use_proposal());
    on!(app, g, on_step_start, |a, n| a.step_start(n));
    on!(app, g, on_enter_start, |a, text| a.enter_start(&text));
    on!(app, g, on_step_rounds, |a, n| a.edit_plan(|p| {
        p.rounds = p.rounds.saturating_add_signed(n as isize);
    }));
    on!(app, g, on_enter_rounds, |a, text| {
        match text.trim().parse() {
            Ok(n) => a.edit_plan(|p| p.rounds = n),
            Err(_) => a.show_my_day(),
        }
    });
    on!(app, g, on_step_minutes, |a, n| a.edit_meeting(|m| {
        m.place(m.from, m.to - m.from + f64::from(n) * GRID);
    }));
    on!(app, g, on_enter_minutes, |a, text| {
        match text.trim().parse::<u16>() {
            Ok(n) => a.edit_meeting(|m| m.place(m.from, f64::from(n))),
            Err(_) => a.show_my_day(),
        }
    });
    on!(app, g, on_set_name, |a, text| a
        .edit_meeting(|m| m.name = text.into()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::{Controller, Outside, command};
    use midmari_core::routine::presets;
    use midmari_core::session::State;

    #[test]
    fn a_strip_covers_the_block_and_stays_readable() {
        for routine in presets() {
            let parts = strip(&routine, routine.rounds);
            assert!(parts.len() <= MOST_PARTS.max(routine.steps.len() + 1));
            let last = parts.last().unwrap();
            assert!((last.start + last.size - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn the_tray_offers_the_planned_routine_that_comes_next() {
        i_slint_backend_testing::init_no_event_loop();
        let now = Some(700.0);
        let c = Controller::new(Outside {
            now,
            ..Outside::default()
        });
        let c = c.expect("a window");
        command(c.shared(), |a| {
            let plan = |id: &str, at| Planned {
                id: id.into(),
                routine: "preset-training".into(),
                day: a.moment().day,
                at,
                rounds: 4,
                keeps: false,
                task: None,
                repeat: None,
            };
            let plans = vec![plan("late", 885.0), plan("over", 600.0), plan("now", 690.0)];
            a.load_day(plans, Vec::new(), Vec::new());
            assert_eq!(a.next_plan_words(), "Start Training, 11:30");
            a.start_next_plan();
            assert_eq!(a.session.state, State::Running);
            assert_eq!(a.next_plan_words(), "Start Training, 14:45");
        });
    }

    #[test]
    fn an_undo_does_not_bring_back_a_planned_routine_that_began() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let app = c.shared();
        command(app, |a| {
            let today = a.moment().day;
            let plan = Planned {
                id: "p".into(),
                routine: "preset-training".into(),
                day: today,
                at: 600.0,
                rounds: 4,
                keeps: false,
                task: None,
                repeat: None,
            };
            a.load_day(vec![plan], Vec::new(), Vec::new());
            a.change_plan("Moved".into(), "p", |p| p.at = 660.0);
            assert!(a.undo.is_some());
            a.day.starting = Some("p".into());
            a.toggle();
        });
        c.window.invoke_undo();
        assert!(app.borrow().day.plans.is_empty());
        assert_eq!(c.window.get_toast(), "");
    }

    #[test]
    fn a_session_from_before_midnight_is_no_focus_of_today() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let focus = || c.window.global::<MyDay>().get_focus();
        command(c.shared(), |a| {
            a.toggle();
            a.advance(90.0);
            a.visit(1);
            a.show_my_day();
        });
        assert_eq!(focus(), time(90.0));
        command(c.shared(), |a| {
            a.began.day -= 1;
            a.show_my_day();
        });
        assert_eq!(focus(), time(0.0));
    }

    #[test]
    fn a_reminder_says_when_the_meeting_starts() {
        let _window = crate::words::tests::english();
        let m = Meeting {
            id: "1".into(),
            name: "Client call".into(),
            from: 840.0,
            to: 870.0,
            by_hand: false,
        };
        assert_eq!(starts_in(&m, 835.2), "Starts in 5 minutes, at 14:00");
        assert_eq!(starts_in(&m, 839.5), "Starts in 1 minute, at 14:00");
        assert_eq!(starts_in(&m, 840.0), "Started at 14:00");
    }
}
