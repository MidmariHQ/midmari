//! The calendars in the app: when it reads them, the meetings of today, and the words for a calendar
//! that does not answer. The reading itself is in `adapters`.

use crate::clock;
use crate::controller::{App, Handle, News};
use crate::keeper::Data;
use crate::words::{self, tr};
use crate::{CalendarRow, LinkRow, SettingsPanel, view_model as view};
use midmari_adapters::calendar::ours::{Block, Plan};
use midmari_adapters::calendar::{Calendars, Entry, Listed, Look, News as Read, Problem, tidy};
use midmari_adapters::platform::{self, HAS_CALENDAR};
use midmari_adapters::secrets::Stored;
use midmari_adapters::settings::CalendarLink;
use midmari_adapters::storage::new_id;
use midmari_core::planner::{self, Meeting, Moved};
use midmari_core::session::SHORTEST;
use slint::SharedString;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The time between two looks at the calendars.
const EVERY: Duration = Duration::from_secs(300);
/// A look when the app comes to the front, unless the last one is as fresh as this.
const FRESH: Duration = Duration::from_secs(30);

/// One place that has meetings, with the last ones that it gave.
#[derive(Default)]
struct Source {
    meetings: Vec<Meeting>,
    /// The minute of the last answer.
    read_at: Option<f64>,
    problem: Option<Problem>,
}

#[derive(Default)]
pub(crate) struct CalendarState {
    worker: Option<Calendars>,
    system: Source,
    links: BTreeMap<String, Source>,
    listed: Vec<Listed>,
    looked: Option<Instant>,
    /// The person has the question of the system on the screen, or a new link is being read.
    asking: bool,
    adding: bool,
    /// Why the last new link did not work.
    refused: SharedString,
    /// The meetings that moved, until you answer.
    pub moved: Vec<Moved>,
    /// The planned routines as the calendar has them.
    written: Option<Plan>,
    /// The calendar did not take the last ones.
    unwritten: bool,
    /// The session of a planned routine that runs, and those of today that ended.
    live: Option<Block>,
    ended: Vec<Block>,
}

/// The end of a session moves with each pause. The calendar has it on the next full step of this many seconds.
const GRID: i64 = 300;

impl App {
    fn uses_system_calendar(&self) -> bool {
        HAS_CALENDAR && self.accounts && self.settings.calendar == Some(true)
    }

    fn uses_calendars(&self) -> bool {
        self.uses_system_calendar() || self.accounts && !self.settings.calendar_links.is_empty()
    }

    /// A check with a fixed time never reaches the calendars of a person.
    fn may_read_calendars(&self) -> bool {
        self.outside && self.fixed_now.is_none()
    }

    /// The thread that reads the calendars, from its first use.
    fn calendar_worker(&mut self) -> Option<&Calendars> {
        if !self.may_read_calendars() {
            return None;
        }
        let app = Handle::of(self);
        let start = || {
            Calendars::start(Stored("calendars"), move |read| {
                app.tell(News::Calendar(read))
            })
        };
        Some(self.calendars.worker.get_or_insert_with(start))
    }

    /// Reads the calendars, when the last look is old enough.
    pub fn read_calendars(&mut self, age: Duration) {
        let looked = self.calendars.looked;
        if !self.uses_calendars() || looked.is_some_and(|at| at.elapsed() < age) {
            return;
        }
        let (from, to) = clock::bounds(self.moment().day);
        let links = self.settings.calendar_links.iter();
        let look = Look {
            from,
            to,
            system: self
                .uses_system_calendar()
                .then(|| self.settings.hidden_calendars.clone()),
            links: links.map(|link| link.id.clone()).collect(),
            mark: self.settings.calendar_mark.clone(),
        };
        if self.calendars.unwritten {
            self.calendars.written = None;
        }
        if let Some(worker) = self.calendar_worker() {
            worker.look(look);
            self.calendars.looked = Some(Instant::now());
        }
    }

    pub fn read_calendars_when_old(&mut self) {
        self.read_calendars(EVERY);
    }

    pub fn read_calendars_now(&mut self) {
        self.read_calendars(FRESH);
    }

    /// Reads them again although the last look is fresh, such as after a change of the settings.
    pub fn read_calendars_again(&mut self) {
        self.calendars.looked = None;
        self.read_calendars(EVERY);
    }

    /// The time until the next look.
    pub fn next_look(&self) -> Option<Duration> {
        let looked = self.calendars.looked.filter(|_| self.uses_calendars())?;
        Some(EVERY.saturating_sub(looked.elapsed()))
    }

    pub fn gather_meetings(&mut self) {
        let links = self.calendars.links.values().flat_map(|s| &s.meetings);
        let read = self.calendars.system.meetings.iter().chain(links);
        self.meetings = planner::gather(read.chain(&self.day.by_hand));
    }

    /// A day begins: the meetings of the last one are not of today.
    pub fn forget_meetings(&mut self) {
        self.calendars.system = Source::default();
        self.calendars.links.clear();
        self.calendars.moved.clear();
        self.calendars.ended.clear();
        self.gather_meetings();
        self.read_calendars_again();
    }

    /// The meetings of a day that is the same in every picture.
    pub fn use_sample_day(&mut self, meetings: Vec<Meeting>) {
        self.calendars.system = Source {
            meetings,
            read_at: Some(self.now()),
            problem: None,
        };
        self.gather_meetings();
    }

    pub fn connect_calendar(&mut self) {
        self.settings.calendar = Some(true);
        if self.may_read_calendars() && self.calendars.system.problem == Some(Problem::Refused) {
            platform::open_calendar_settings();
        } else if let Some(worker) = self.calendar_worker() {
            worker.ask();
            self.calendars.asking = true;
        }
        self.calendars.system.problem = None;
        self.use_settings();
        self.read_calendars_again();
        self.show_my_day();
    }

    /// The session of a planned routine, for the calendar. It keeps its place after its end.
    fn follow_planned(&mut self) {
        let now = self.moment();
        let old = self.calendars.live.take();
        let live = self.planned.as_ref().filter(|_| self.session.is_live());
        let live = live.map(|id| {
            let end = now.unix + (self.session.total() - self.session.done()) as i64;
            let same = old.as_ref().filter(|b| b.id == *id);
            let kept = same.filter(|b| (b.to - GRID - 30..=b.to + 30).contains(&end));
            Block {
                id: id.clone(),
                name: words::name(&self.session.routine.name).into(),
                from: self.began.unix,
                to: kept.map_or((end + GRID - 1).div_euclid(GRID) * GRID, |b| b.to),
            }
        });
        if let Some(mut old) = old
            && live.as_ref().is_none_or(|b| b.id != old.id)
        {
            old.to = now.unix;
            // A short try leaves no trace, as in the history.
            if (old.to - old.from) as f64 >= SHORTEST {
                self.calendars.ended.push(old);
            }
        }
        self.calendars.live = live;
    }

    /// Writes the planned routines of today to the calendar that a person chose, when they changed.
    pub fn write_calendar(&mut self) {
        self.follow_planned();
        // Before the database answers, the app does not know the planned routines.
        if !self.may_read_calendars() || self.data != Data::Ready || !self.uses_system_calendar() {
            return;
        }
        let Some(mut plan) = self.nothing_planned() else {
            return;
        };
        let day = self.moment().day;
        // Others can read the calendar, so it gets the name of the routine, and not the one of a task.
        let plans = self.my_day().plans();
        let plans = plans.into_iter().map(|(plan, routine, end)| Block {
            id: plan.id.clone(),
            name: words::name(&routine.name).into(),
            from: clock::moment(day, plan.at),
            to: clock::moment(day, end),
        });
        let state = &self.calendars;
        let blocks = plans.chain(state.live.clone()).chain(state.ended.clone());
        plan.blocks = blocks.collect();
        if state.written.as_ref() != Some(&plan)
            && let Some(worker) = self.calendar_worker()
        {
            worker.write(plan.clone());
            self.calendars.written = Some(plan);
        }
    }

    /// The plan of today for the calendar that a person chose, without a routine.
    fn nothing_planned(&self) -> Option<Plan> {
        let (from, to) = clock::bounds(self.moment().day);
        Some(Plan {
            calendar: self.settings.own_calendar.as_ref()?.id.clone(),
            mark: self.settings.calendar_mark.clone(),
            from,
            to,
            blocks: Vec::new(),
        })
    }

    /// Takes the planned routines that are not over out of the calendar. The last run of the app can have
    /// written them, so it does not matter what this one wrote.
    fn clear_own_calendar(&mut self) {
        (self.calendars.unwritten, self.calendars.written) = (false, None);
        if let Some(plan) = self.nothing_planned()
            && let Some(worker) = self.calendar_worker()
        {
            worker.write(plan);
        }
    }

    /// Chooses the calendar for the planned routines, from the list in the settings. The first choice is none.
    pub fn pick_own_calendar(&mut self, n: usize) {
        let choices = self.own_choices();
        self.clear_own_calendar();
        self.settings.own_calendar = n.checked_sub(1).and_then(|k| choices.get(k)).cloned();
        if self.settings.own_calendar.is_some() && self.settings.calendar_mark.is_empty() {
            self.settings.calendar_mark = new_id();
        }
        self.use_settings();
    }

    /// The calendars that can take the planned routines. The one that has them stays, also when it is gone.
    fn own_choices(&self) -> Vec<CalendarLink> {
        let writable = self.calendars.listed.iter().filter(|c| c.writable);
        let mut choices: Vec<_> = writable
            .map(|c| CalendarLink {
                id: c.id.clone(),
                name: c.name.clone(),
            })
            .collect();
        if let Some(own) = &self.settings.own_calendar
            && !choices.iter().any(|c| c.id == own.id)
        {
            choices.push(own.clone());
        }
        choices
    }

    /// Goes on without the calendar of the system.
    pub fn leave_calendar(&mut self) {
        self.clear_own_calendar();
        self.settings.own_calendar = None;
        self.settings.calendar = Some(false);
        self.calendars.system = Source::default();
        self.calendars.listed.clear();
        self.calendars.asking = false;
        self.gather_meetings();
        self.use_settings();
        self.show_my_day();
    }

    /// Lets go of every calendar, as before the first one. The app can ask for them again.
    pub fn forget_calendars(&mut self) {
        self.leave_calendar();
        self.calendars.moved.clear();
        self.calendars.ended.clear();
        self.settings.calendar = None;
        self.settings.hidden_calendars.clear();
        for link in self.settings.calendar_links.clone() {
            self.forget_calendar_link(link.id);
        }
    }

    pub fn show_calendar(&mut self, n: usize, on: bool) {
        let Some(id) = self.calendars.listed.get(n).map(|c| c.id.clone()) else {
            return;
        };
        self.settings
            .hidden_calendars
            .retain(|hidden| *hidden != id);
        if !on {
            self.settings.hidden_calendars.push(id);
        }
        self.use_settings();
        self.read_calendars_again();
    }

    pub fn add_calendar_link(&mut self, text: &str) {
        self.calendars.refused = SharedString::new();
        match tidy(text) {
            Some(address) => {
                if let Some(worker) = self.calendar_worker() {
                    worker.add(address);
                    self.calendars.adding = true;
                }
            }
            None => {
                self.calendars.refused =
                    tr!("Paste a calendar link starting with https:// or webcal://")
            }
        }
        self.show_settings();
    }

    pub fn remove_calendar_link(&mut self, n: usize) {
        let link = self.settings.calendar_links.get(n);
        if let Some(id) = link.map(|link| link.id.clone()) {
            self.forget_calendar_link(id);
        }
    }

    /// The address is a secret. The link stays in the list until the secret store has let it go.
    fn forget_calendar_link(&mut self, id: String) {
        match self.calendar_worker() {
            Some(worker) => worker.forget(id),
            None => self.drop_calendar_link(&id),
        }
    }

    fn drop_calendar_link(&mut self, id: &str) {
        self.settings.calendar_links.retain(|link| link.id != id);
        self.calendars.links.remove(id);
        self.gather_meetings();
        self.use_settings();
    }

    pub fn hear_calendar(&mut self, read: Read) {
        match read {
            Read::System(_) if !self.uses_system_calendar() => return,
            Read::System(Ok((listed, entries))) => {
                self.calendars.asking = false;
                self.calendars.listed = listed;
                self.take("", Ok(entries));
            }
            Read::System(Err(problem)) => {
                self.calendars.asking = false;
                self.take("", Err(problem));
            }
            Read::Link(id, result) => {
                if self.settings.calendar_links.iter().any(|l| l.id == id) {
                    self.take(&id, result);
                }
            }
            Read::Forgot(id, Ok(())) => self.drop_calendar_link(&id),
            Read::Forgot(_, Err(_)) => return self.say(tr!("Couldn't save the last change")),
            Read::Wrote(result) => {
                self.calendars.unwritten = result.is_err();
                return self.show_settings();
            }
            Read::Added(result) => {
                self.calendars.adding = false;
                match result {
                    Ok((id, name)) => {
                        self.calendars.refused = SharedString::new();
                        self.settings.calendar_links.push(CalendarLink { id, name });
                        self.use_settings();
                        self.read_calendars_again();
                    }
                    Err(problem) => {
                        self.calendars.refused = match problem {
                            Problem::NoCalendar => tr!("This isn't a valid calendar link"),
                            Problem::NoStore => {
                                tr!("Couldn't securely save the calendar link")
                            }
                            _ => tr!("Couldn't reach the calendar"),
                        }
                    }
                }
            }
        }
        self.gather_meetings();
        self.show_settings();
        self.show_all();
        self.show_my_day();
    }

    /// Takes the answer of one place. Without a good one, the last meetings stay.
    fn take(&mut self, id: &str, result: Result<Vec<Entry>, Problem>) {
        let now = self.moment();
        let source = match id {
            "" => &mut self.calendars.system,
            _ => self.calendars.links.entry(id.into()).or_default(),
        };
        let entries = match result {
            Ok(entries) => entries,
            Err(problem) => {
                source.problem = Some(problem);
                // Without the permission, the app has no right to the meetings that it read before.
                if matches!(problem, Problem::Refused | Problem::NotAsked) {
                    source.meetings.clear();
                }
                return;
            }
        };
        let meeting = |e: Entry| Meeting {
            id: format!("{id}/{}", e.id),
            from: clock::on_clock(e.from, now.day),
            to: clock::on_clock(e.to, now.day),
            name: if e.name.trim().is_empty() {
                tr!("Meeting").into()
            } else {
                e.name
            },
            by_hand: false,
        };
        let new: Vec<_> = entries
            .into_iter()
            .map(meeting)
            .filter(|m| m.to > m.from)
            .collect();
        let open = &mut self.calendars.moved;
        planner::follow_moves(open, &source.meetings, &new, now.minute);
        source.meetings = new;
        source.read_at = Some(now.minute);
        source.problem = None;
    }

    /// What the calendars mean for the title of My day, when they have no meetings yet.
    pub fn calendar_state(&self) -> Option<SharedString> {
        if !self.accounts {
            return None;
        }
        let state = &self.calendars;
        let waits = |s: &Source| s.read_at.is_none() && s.problem.is_none();
        let links = &self.settings.calendar_links;
        if self.uses_system_calendar() {
            match state.system.problem {
                _ if state.asking => return Some(tr!("no calendar yet")),
                Some(Problem::Refused) => return Some(tr!("no calendar access")),
                Some(_) => return Some(tr!("no calendar yet")),
                None if waits(&state.system) => return Some(tr!("loading your calendar")),
                None => return None,
            }
        }
        if links.is_empty() {
            return (HAS_CALENDAR && self.settings.calendar.is_none())
                .then(|| tr!("no calendar yet"));
        }
        let all_wait = links
            .iter()
            .all(|l| state.links.get(&l.id).is_none_or(waits));
        all_wait.then(|| tr!("loading your calendar"))
    }

    /// A calendar that needs an answer from you: the words, and whether it is the one of the system.
    pub fn calendar_trouble(&self) -> Option<Trouble> {
        if !self.accounts {
            return None;
        }
        let asks = match self.settings.calendar {
            None => HAS_CALENDAR && self.settings.calendar_links.is_empty(),
            Some(true) => {
                HAS_CALENDAR
                    && !self.calendars.asking
                    && self.calendars.system.problem == Some(Problem::NotAsked)
            }
            Some(false) => false,
        };
        if asks {
            return Some(Trouble::Ask);
        }
        if self.uses_system_calendar() && self.calendars.system.problem == Some(Problem::Refused) {
            return Some(Trouble::Refused);
        }
        self.settings.calendar_links.iter().find_map(|link| {
            let source = self.calendars.links.get(&link.id)?;
            source.problem?;
            Some(Trouble::Link(link.name.clone(), source.read_at))
        })
    }

    pub fn show_calendars(&self, w: &SettingsPanel) {
        let (s, state) = (&self.settings, &self.calendars);
        w.set_has_calendar(HAS_CALENDAR);
        w.set_calendar_on(s.calendar == Some(true));
        w.set_calendar_refused(state.system.problem == Some(Problem::Refused));
        let note = match (s.calendar, state.system.problem) {
            (Some(true), _) if state.asking => tr!("Your system will ask for permission"),
            (Some(true), Some(Problem::Refused)) => {
                tr!("Blocked in your system settings")
            }
            (Some(true), Some(_)) => tr!("Waiting for your permission"),
            (Some(true), None) if s.own_calendar.is_some() => {
                tr!("Midmari can see your calendar and add your planned routines")
            }
            (Some(true), None) => tr!("Midmari can see your calendar but can't change it"),
            _ => tr!("Shows your meetings in My day and plans around them"),
        };
        w.set_calendar_note(note);
        let hidden = &s.hidden_calendars;
        let listed = state.listed.iter().filter(|_| s.calendar == Some(true));
        let listed: Vec<_> = listed
            .map(|c| CalendarRow {
                name: c.name.as_str().into(),
                on: !hidden.contains(&c.id),
            })
            .collect();
        view::refresh(w.get_calendars(), listed, |rows| w.set_calendars(rows));
        let own = self.own_choices();
        let place = own.iter().position(|c| Some(c) == s.own_calendar.as_ref());
        let place = place.map_or(0, |k| k as i32 + 1);
        let names = own.iter().map(|c| c.name.as_str().into());
        let names = std::iter::once(tr!("None")).chain(names).collect();
        view::refresh(w.get_own_calendars(), names, |rows| {
            w.set_own_calendars(rows)
        });
        w.set_own_calendar(place);
        w.set_own_note(if state.unwritten {
            tr!("This calendar doesn't accept new events. Choose another one.")
        } else {
            tr!("Others see you as busy during today's planned routines")
        });
        let row = |link: &CalendarLink| {
            let source = state.links.get(&link.id);
            let at = source.and_then(|s| s.read_at).map(view::clock);
            let (note, bad) = match (source.and_then(|s| s.problem), at) {
                (Some(Problem::NoStore), _) => {
                    (tr!("Couldn't retrieve the saved calendar link"), true)
                }
                (Some(_), Some(at)) => (tr!("Not responding. Last updated at {0}.", at), true),
                (Some(_), None) => (tr!("Not responding"), true),
                (None, Some(at)) => (tr!("Updated at {0}", at), false),
                (None, None) => (tr!("Loading"), false),
            };
            LinkRow {
                name: link.name.as_str().into(),
                note,
                bad,
            }
        };
        let links: Vec<_> = s.calendar_links.iter().map(row).collect();
        view::refresh(w.get_links(), links, |rows| w.set_links(rows));
        w.set_link_waits(state.adding);
        w.set_link_problem(state.refused.clone());
    }
}

/// A calendar that does not give its meetings.
pub(crate) enum Trouble {
    Ask,
    Refused,
    /// The name of a link, and the minute of its last answer.
    Link(String, Option<f64>),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Controller, Outside};

    #[test]
    fn the_calendar_can_be_cleared_without_a_write_of_this_run() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let mut a = c.app.borrow_mut();
        assert!(a.nothing_planned().is_none(), "no calendar is chosen");
        a.settings.calendar_mark = "this copy".into();
        a.settings.own_calendar = Some(CalendarLink {
            id: "own".into(),
            name: "Work".into(),
        });
        assert!(a.calendars.written.is_none());
        let (from, to) = clock::bounds(a.moment().day);
        let plan = Plan {
            calendar: "own".into(),
            mark: "this copy".into(),
            from,
            to,
            blocks: Vec::new(),
        };
        assert_eq!(a.nothing_planned(), Some(plan));
    }
}
