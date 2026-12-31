//! The day: meetings, planned routines, and the free time between them. A time is a number of minutes
//! after midnight, where you are.

use crate::routine::{Category, Routine};
use crate::task::{Task, by_due};
use std::collections::BTreeMap;

pub const MIDNIGHT: f64 = 24.0 * 60.0;
/// A planned routine starts at a multiple of this.
pub const GRID: f64 = 5.0;
/// A shorter gap gets no suggestion.
const SHORTEST: f64 = 20.0;
/// How long before a meeting the reminder comes.
const AHEAD: f64 = 5.0;

#[derive(Clone, PartialEq, Debug)]
pub struct Meeting {
    /// It stays the same when the meeting moves.
    pub id: String,
    pub name: String,
    pub from: f64,
    pub to: f64,
    /// You added it, so you can change it here.
    pub by_hand: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Planned {
    pub id: String,
    /// The ID of its routine.
    pub routine: String,
    /// The ID of its task.
    pub task: Option<String>,
    /// The ID of the repeat that it comes from.
    pub repeat: Option<String>,
    pub day: i32,
    pub at: f64,
    pub rounds: usize,
    /// It stays where it is, although it runs into something.
    pub keeps: bool,
}

impl Meeting {
    /// The length of one that you add, in minutes.
    const LENGTHS: (f64, f64) = (5.0, 480.0);

    /// Gives it a start and a length that stay in the day.
    pub fn place(&mut self, from: f64, minutes: f64) {
        let minutes = minutes.round().clamp(Self::LENGTHS.0, Self::LENGTHS.1);
        self.from = from.round().clamp(0.0, MIDNIGHT - minutes);
        self.to = self.from + minutes;
    }
}

impl Planned {
    const MOST: usize = 99;

    /// Keeps it in the day after a change. A new place can run into something, so the app may ask again.
    pub fn settle(&mut self, routine: &Routine) {
        let rounds = self.rounds.clamp(1, Self::MOST);
        self.rounds = fitting(routine, rounds, MIDNIGHT).max(1);
        self.at = limit_start(self.at, length(routine, self.rounds));
        self.keeps = false;
    }
}

/// The working hours, and the free time around everything that takes time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hours {
    pub from: f64,
    pub to: f64,
    pub around: f64,
}

impl Hours {
    /// The working hours are at least one hour long.
    const SHORTEST: f64 = 60.0;

    pub fn start_at(&mut self, minute: f64) {
        self.from = limit_start(minute, 0.0).min(self.to - Self::SHORTEST);
    }

    pub fn end_at(&mut self, minute: f64) {
        self.to = limit_start(minute, 0.0).max(self.from + Self::SHORTEST);
    }
}

/// A part of the day that is not free.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Taken<'a> {
    pub from: f64,
    pub to: f64,
    pub name: &'a str,
    /// The ID of the meeting or the planned routine. The session that runs has none.
    pub id: &'a str,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Gap {
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Suggestion<'a> {
    pub routine: &'a Routine,
    pub rounds: usize,
    pub task: Option<&'a Task>,
}

/// What the app shows in free time.
#[derive(Clone, PartialEq, Debug)]
pub struct Offer<'a> {
    pub gap: Gap,
    /// None after a no, or when nothing fits.
    pub suggestion: Option<Suggestion<'a>>,
    /// How many different suggestions the gap has.
    pub many: usize,
}

/// What you answered to the suggestions of today. A gap keeps its answer as long as its end stays.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Answers(BTreeMap<i64, (usize, bool)>);

impl Answers {
    fn key(gap: Gap) -> i64 {
        gap.to.round() as i64
    }

    fn of(&self, gap: Gap) -> (usize, bool) {
        self.0.get(&Self::key(gap)).copied().unwrap_or_default()
    }

    pub fn reject(&mut self, gap: Gap) {
        self.0.entry(Self::key(gap)).or_default().1 = true;
    }

    /// Offers the next routine for this gap, or the first one again after a no.
    pub fn another(&mut self, gap: Gap) {
        let (n, rejected) = self.0.entry(Self::key(gap)).or_default();
        *n = if *rejected { 0 } else { *n + 1 };
        *rejected = false;
    }
}

/// A meeting that has another time than before.
#[derive(Clone, PartialEq, Debug)]
pub struct Moved {
    pub meeting: String,
    pub was: f64,
}

/// What needs your answer. The most urgent comes first.
#[derive(Clone, PartialEq, Debug)]
pub enum Message<'a> {
    Moved {
        meeting: &'a Meeting,
        was: f64,
        /// The planned routine that is in its way now, and the nearest free start for it.
        plan: Option<(&'a Planned, Option<f64>)>,
    },
    Clash {
        plan: &'a Planned,
        with: Taken<'a>,
        /// Fewer rounds that end in time.
        rounds: Option<usize>,
        /// The nearest free start for the whole routine.
        start: Option<f64>,
        /// All planned routines that run into something.
        count: usize,
    },
    /// Its time is over, and it did not start.
    Missed {
        plan: &'a Planned,
        /// The nearest free start from now on.
        start: Option<f64>,
    },
}

/// Everything that decides what fits.
#[derive(Clone, Copy, Debug)]
pub struct Day<'a> {
    pub routines: &'a [Routine],
    pub meetings: &'a [Meeting],
    /// The planned routines of this day.
    pub plans: &'a [Planned],
    pub tasks: &'a [Task],
    /// The session that runs, from its start to its end.
    pub live: Option<(f64, f64, &'a Routine)>,
    /// The ID of the task that the session is for.
    pub live_task: Option<&'a str>,
    pub now: f64,
    pub hours: Hours,
}

/// The minutes of a routine with this number of rounds.
pub fn length(routine: &Routine, rounds: usize) -> f64 {
    let mut routine = routine.clone();
    routine.rounds = rounds;
    routine.total() / 60.0
}

/// The most rounds that fit, up to the given number. Zero when not even one fits.
fn fitting(routine: &Routine, rounds: usize, room: f64) -> usize {
    let fits = |n: &usize| length(routine, *n) <= room;
    (1..=rounds).rev().find(fits).unwrap_or(0)
}

/// The next time that a planned routine can start.
pub fn next_start(minute: f64) -> f64 {
    (minute / GRID - 1e-6).ceil() * GRID
}

/// The nearest start that keeps the whole length in the day.
pub fn limit_start(at: f64, length: f64) -> f64 {
    let last = ((MIDNIGHT - length) / GRID).floor().max(0.0) * GRID;
    ((at / GRID).round() * GRID).clamp(0.0, last)
}

/// The meetings of every place, in the order of the day. One that is in two calendars counts once.
pub fn gather<'a>(places: impl IntoIterator<Item = &'a Meeting>) -> Vec<Meeting> {
    let mut all: Vec<Meeting> = Vec::new();
    for m in places {
        let same = |x: &Meeting| (x.from, x.to, &x.name) == (m.from, m.to, &m.name);
        if m.by_hand || !all.iter().any(same) {
            all.push(m.clone());
        }
    }
    all.sort_by(|a, b| a.from.total_cmp(&b.from));
    all
}

/// Follows the meetings of one place that moved, until you answer. `old` and `new` are its last two answers.
pub fn follow_moves(open: &mut Vec<Moved>, old: &[Meeting], new: &[Meeting], now: f64) {
    for x in moved(old, new, now) {
        // It can move twice. The time that you know is the first one.
        if !open.iter().any(|known| known.meeting == x.meeting) {
            open.push(x);
        }
    }
    // One that is gone, or back at its time, needs no word.
    open.retain(|x| match new.iter().find(|m| m.id == x.meeting) {
        Some(m) => m.from != x.was,
        None => !old.iter().any(|m| m.id == x.meeting),
    });
}

/// The reminders that wait for an OK, and those that came already.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Reminders {
    open: Vec<Meeting>,
    told: Vec<(String, f64)>,
}

impl Reminders {
    /// Gives the meetings that need a reminder now. Each one comes once for each start.
    pub fn follow(&mut self, meetings: &[Meeting], now: f64) -> Vec<Meeting> {
        let is_same = |a: &Meeting, b: &Meeting| a.id == b.id && a.from == b.from;
        self.open
            .retain(|r| meetings.iter().any(|m| is_same(m, r) && m.to > now));
        let mut new: Vec<_> = soon(meetings, now).cloned().collect();
        new.retain(|m| !self.told.contains(&(m.id.clone(), m.from)));
        self.told.extend(new.iter().map(|m| (m.id.clone(), m.from)));
        self.open.extend(new.iter().cloned());
        new
    }

    /// The one on the screen.
    pub fn first(&self) -> Option<&Meeting> {
        self.open.first()
    }

    pub fn close_first(&mut self) {
        if !self.open.is_empty() {
            self.open.remove(0);
        }
    }
}

/// The meetings that begin at another time than before. One that is over needs no word.
fn moved(old: &[Meeting], new: &[Meeting], now: f64) -> Vec<Moved> {
    let was = |m: &Meeting| {
        old.iter()
            .find(|o| o.id == m.id && o.from != m.from)
            .map(|o| o.from)
    };
    let mut found = Vec::new();
    for m in new.iter().filter(|m| m.to > now) {
        found.extend(was(m).map(|was| Moved {
            meeting: m.id.clone(),
            was,
        }));
    }
    found
}

/// The meetings that begin in the next minutes.
fn soon(meetings: &[Meeting], now: f64) -> impl Iterator<Item = &Meeting> {
    let near = move |m: &&Meeting| m.from - AHEAD <= now && now < m.from;
    meetings.iter().filter(near)
}

/// The time of the next reminder.
pub fn next_reminder(meetings: &[Meeting], now: f64) -> Option<f64> {
    let times = meetings.iter().map(|m| m.from - AHEAD);
    times.filter(|at| *at > now).min_by(f64::total_cmp)
}

impl<'a> Day<'a> {
    pub fn routine(&self, plan: &Planned) -> Option<&'a Routine> {
        self.routines.iter().find(|r| r.id == plan.routine)
    }

    pub fn task(&self, id: Option<&str>) -> Option<&'a Task> {
        self.tasks.iter().find(|t| Some(t.id.as_str()) == id)
    }

    /// What you do in a planned routine: its task, or the routine itself.
    pub fn name(&self, plan: &Planned) -> &'a str {
        let task = self.task(plan.task.as_deref()).map(|t| t.name.as_str());
        task.or_else(|| Some(&self.routine(plan)?.name))
            .unwrap_or_default()
    }

    /// Planned routines in the order of the day, each with its end. One whose routine is deleted is gone.
    pub fn plans(&self) -> Vec<(&'a Planned, &'a Routine, f64)> {
        let with_end = |p: &'a Planned| {
            let routine = self.routine(p)?;
            Some((p, routine, p.at + length(routine, p.rounds)))
        };
        let mut plans: Vec<_> = self.plans.iter().filter_map(with_end).collect();
        plans.sort_by(|a, b| a.0.at.total_cmp(&b.0.at));
        plans
    }

    /// Everything that takes time, except one planned routine.
    pub fn taken(&self, except: &str) -> Vec<Taken<'a>> {
        let mut taken: Vec<_> = self
            .meetings
            .iter()
            .map(|m| Taken {
                from: m.from,
                to: m.to,
                name: &m.name,
                id: &m.id,
            })
            .collect();
        let plans = self.plans().into_iter().filter(|(p, ..)| p.id != except);
        taken.extend(plans.map(|(p, _, to)| Taken {
            from: p.at,
            to,
            name: self.name(p),
            id: &p.id,
        }));
        taken.extend(self.live.map(|(from, to, r)| Taken {
            from,
            to,
            name: self.task(self.live_task).map_or(&r.name, |t| &t.name),
            id: "",
        }));
        taken.sort_by(|a, b| a.from.total_cmp(&b.from));
        taken
    }

    /// What a planned routine runs into.
    pub fn clashes(&self, plan: &Planned) -> Vec<Taken<'a>> {
        let Some(routine) = self.routine(plan) else {
            return Vec::new();
        };
        let end = plan.at + length(routine, plan.rounds);
        let mut taken = self.taken(&plan.id);
        taken.retain(|x| x.from < end && x.to > plan.at);
        taken
    }

    /// The free parts of the working hours, from now on.
    pub fn gaps(&self) -> Vec<Gap> {
        let Hours { from, to, around } = self.hours;
        let mut gaps = Vec::new();
        let mut free_from = from.max(self.now);
        let ends = self.taken("").into_iter().map(|x| (x.from - around, x.to));
        for (end, next) in ends.chain([(to, to)]) {
            let gap = Gap {
                from: next_start(free_from),
                to: end.min(to),
            };
            if gap.to - gap.from >= SHORTEST {
                gaps.push(gap);
            }
            free_from = free_from.max(next + around);
        }
        gaps
    }

    /// One suggestion for each free time: an open task first, then the longest routine that fits, and
    /// training after the others. A task comes in one gap, and not when the day has it already.
    pub fn offers(&self, answers: &Answers) -> Vec<Offer<'a>> {
        let running = self.live.map(|(_, _, r)| r.id.as_str());
        let trains = |r: &Routine| r.category == Category::Training;
        let planned = self.plans.iter().filter_map(|p| p.task.as_deref());
        let mut used: Vec<&str> = planned.chain(self.live_task).collect();
        let mut offers = Vec::new();
        for gap in self.gaps() {
            let open = by_due(self.tasks)
                .into_iter()
                .filter(|t| !t.done && !used.contains(&t.id.as_str()));
            let of_tasks = open.filter_map(|t| {
                let id = t.routine.as_ref()?;
                Some((self.routines.iter().find(|r| r.id == *id)?, Some(t)))
            });
            let room = gap.to - gap.from;
            let others = self
                .routines
                .iter()
                .filter(|r| Some(r.id.as_str()) != running);
            // The time that each one takes in this gap. Of two with the same time, the one that loses fewer rounds comes first.
            let mut order: Vec<_> = others
                .map(|r| (r, length(r, fitting(r, r.rounds, room))))
                .collect();
            order.sort_by(|(a, x), (b, y)| {
                let whole = |r: &Routine| length(r, r.rounds);
                (trains(a).cmp(&trains(b))).then_with(|| {
                    if trains(a) {
                        std::cmp::Ordering::Equal
                    } else {
                        y.total_cmp(x).then(whole(a).total_cmp(&whole(b)))
                    }
                })
            });
            let mut fits: Vec<Suggestion> = Vec::new();
            for (routine, task) in of_tasks.chain(order.iter().map(|(r, _)| (*r, None))) {
                let rounds = fitting(routine, routine.rounds, room);
                // A routine that a task brings already does not come again without it.
                let is_new = task.is_some() || fits.iter().all(|s| s.routine.id != routine.id);
                if rounds > 0 && is_new {
                    fits.push(Suggestion {
                        routine,
                        rounds,
                        task,
                    });
                }
            }
            let (n, rejected) = answers.of(gap);
            let many = fits.len();
            let suggestion = (!rejected && many > 0).then(|| fits[n % many]);
            used.extend(suggestion.and_then(|s| s.task).map(|t| t.id.as_str()));
            offers.push(Offer {
                gap,
                suggestion,
                many,
            });
        }
        offers
    }

    /// The free start nearest to the one that a planned routine has, for all of its rounds.
    pub fn free_start(&self, plan: &Planned) -> Option<f64> {
        let length = length(self.routine(plan)?, plan.rounds);
        let taken = self.taken(&plan.id);
        let around = self.hours.around;
        let is_free = |at: &f64| {
            let free = |x: &Taken| x.from - around >= at + length || x.to + around <= *at;
            taken.iter().all(free)
        };
        let first = next_start(self.now);
        let starts = (0..).map(|n| first + f64::from(n) * GRID);
        starts
            .take_while(|at| at + length <= MIDNIGHT)
            .filter(is_free)
            .min_by(|a, b| (a - plan.at).abs().total_cmp(&(b - plan.at).abs()))
    }

    /// The most urgent message: a meeting that moved, then a routine that runs into something, then one that did not start.
    pub fn message(&self, moved: Option<&Moved>) -> Option<Message<'a>> {
        let open: Vec<_> = self
            .plans()
            .into_iter()
            .filter(|(p, _, end)| !p.keeps && *end > self.now)
            .map(|(p, r, _)| (p, r, self.clashes(p)))
            .filter(|(.., clashes)| !clashes.is_empty())
            .collect();
        let moved =
            moved.and_then(|x| Some((x, self.meetings.iter().find(|m| m.id == x.meeting)?)));
        if let Some((moved, meeting)) = moved {
            let in_way =
                |(_, _, clashes): &&(_, _, Vec<Taken>)| clashes.iter().any(|x| x.id == meeting.id);
            let plan = open.iter().find(in_way);
            return Some(Message::Moved {
                meeting,
                was: moved.was,
                plan: plan.map(|(p, ..)| (*p, self.free_start(p))),
            });
        }
        let Some((plan, routine, clashes)) = open.first() else {
            return self.missed();
        };
        let with = clashes[0];
        let room = with.from - self.hours.around - plan.at;
        let rounds = fitting(routine, plan.rounds, room);
        Some(Message::Clash {
            plan,
            with,
            rounds: (rounds > 0 && rounds < plan.rounds).then_some(rounds),
            start: self.free_start(plan),
            count: open.len(),
        })
    }

    fn missed(&self) -> Option<Message<'a>> {
        let mut plans = self.plans().into_iter();
        let (plan, ..) = plans.find(|(p, _, end)| !p.keeps && *end <= self.now)?;
        let start = self.free_start(plan);
        Some(Message::Missed { plan, start })
    }

    /// The next meeting or planned routine, with its name and its start.
    pub fn next(&self, after: f64) -> Option<(&'a str, f64)> {
        let taken = self.taken("").into_iter();
        let next = taken.filter(|x| !x.id.is_empty() && x.from >= after);
        next.map(|x| (x.name, x.from)).next()
    }

    /// The planned routines that are not over: how many, and their minutes.
    pub fn planned(&self) -> (usize, f64) {
        let open = self.plans().into_iter().filter(|(.., end)| *end > self.now);
        let lengths: Vec<f64> = open.map(|(p, _, end)| end - p.at).collect();
        (lengths.len(), lengths.iter().sum::<f64>() + 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routine::presets;

    const HOURS: Hours = Hours {
        from: 540.0,
        to: 1080.0,
        around: 5.0,
    };

    fn meeting(from: f64, to: f64, name: &str) -> Meeting {
        Meeting {
            id: name.into(),
            name: name.into(),
            from,
            to,
            by_hand: false,
        }
    }

    fn plan(name: &str, at: f64, rounds: usize) -> Planned {
        let all = presets();
        let routine = all.iter().find(|r| r.name == name).unwrap();
        Planned {
            id: format!("{name} {at}"),
            routine: routine.id.clone(),
            day: 20_816,
            at,
            rounds,
            keeps: false,
            task: None,
            repeat: None,
        }
    }

    fn day<'a>(
        now: f64,
        routines: &'a [Routine],
        meetings: &'a [Meeting],
        plans: &'a [Planned],
    ) -> Day<'a> {
        Day {
            routines,
            meetings,
            plans,
            tasks: &[],
            live: None,
            live_task: None,
            now,
            hours: HOURS,
        }
    }

    fn sample() -> Vec<Meeting> {
        vec![
            meeting(570.0, 600.0, "Team standup"),
            meeting(660.0, 705.0, "Design review"),
            meeting(840.0, 870.0, "Client call"),
            meeting(960.0, 990.0, "Planning"),
        ]
    }

    #[test]
    fn the_longest_routine_counts_the_rounds_that_fit() {
        let (routines, meetings) = (presets(), [meeting(695.0, 1080.0, "Workshop")]);
        let d = day(600.0, &routines, &meetings, &[]);
        let offer = d.offers(&Answers::default()).remove(0);
        assert_eq!(offer.gap.to - offer.gap.from, 90.0);
        let s = offer.suggestion.unwrap();
        assert_eq!(length(s.routine, s.rounds), 90.0);
        assert_eq!(s.rounds, s.routine.rounds, "it loses no round");
    }

    #[test]
    fn a_suggestion_fits_before_the_next_meeting() {
        let (routines, meetings) = (presets(), sample());
        let d = day(607.0, &routines, &meetings, &[]);
        let offers = d.offers(&Answers::default());
        assert_eq!(
            offers[0].gap,
            Gap {
                from: 610.0,
                to: 655.0
            }
        );
        for offer in offers {
            let s = offer.suggestion.unwrap();
            let end = offer.gap.from + length(s.routine, s.rounds);
            assert!(end <= offer.gap.to, "{} is too long", s.routine.name);
            let next = meetings.iter().find(|m| m.from >= offer.gap.from);
            assert!(next.is_none_or(|m| end + HOURS.around <= m.from));
        }
    }

    #[test]
    fn a_gap_stays_inside_the_working_hours() {
        let routines = presets();
        let late = [meeting(1140.0, 1200.0, "Dinner")];
        let d = day(0.0, &routines, &late, &[]);
        assert_eq!(
            d.gaps(),
            [Gap {
                from: 540.0,
                to: 1080.0
            }]
        );
        assert_eq!(day(1070.0, &routines, &late, &[]).gaps(), []);
        assert_eq!(day(1200.0, &routines, &late, &[]).gaps(), []);
    }

    #[test]
    fn meetings_that_overlap_leave_no_gap_between_them() {
        let routines = presets();
        let long = [
            meeting(540.0, 720.0, "Workshop"),
            meeting(560.0, 600.0, "Call"),
        ];
        let gaps = day(540.0, &routines, &long, &[]).gaps();
        assert_eq!(
            gaps,
            [Gap {
                from: 725.0,
                to: 1080.0
            }]
        );
    }

    fn task(id: &str, routine: &str) -> Task {
        let all = presets();
        let routine = all.iter().find(|r| r.name == routine);
        Task {
            id: id.into(),
            name: format!("Task {id}"),
            category: Category::Work,
            routine: routine.map(|r| r.id.clone()),
            minutes: 60,
            due: None,
            done: false,
        }
    }

    #[test]
    fn an_open_task_comes_first_and_in_one_gap_only() {
        let (routines, meetings) = (presets(), sample());
        let mut tasks = [
            task("done", "Pomodoro"),
            task("planned", "Pomodoro"),
            task("without a routine", "None"),
            task("a", "Pomodoro"),
            task("b", "Pomodoro"),
        ];
        tasks[0].done = true;
        let plans = [Planned {
            task: Some("planned".into()),
            ..plan("Pomodoro", 1100.0, 1)
        }];
        let d = Day {
            tasks: &tasks,
            ..day(607.0, &routines, &meetings, &plans)
        };
        let names = |answers: &Answers| {
            let offers = d.offers(answers).into_iter();
            let ids = offers.map(|o| o.suggestion.and_then(|s| s.task).map(|t| t.id.as_str()));
            ids.collect::<Vec<_>>()
        };
        let mut answers = Answers::default();
        let all = names(&answers);
        assert_eq!(all[..2], [Some("a"), Some("b")]);
        assert!(all[2..].iter().all(Option::is_none));
        answers.reject(d.gaps()[0]);
        assert_eq!(
            names(&answers)[..2],
            [None, Some("a")],
            "the next gap gets it"
        );
        assert_eq!(d.name(&plans[0]), "Task planned");
        // The task with a day goes before the older one without.
        tasks[4].due = Some(7);
        let d = Day {
            tasks: &tasks,
            ..day(607.0, &routines, &meetings, &plans)
        };
        let first = d.offers(&Answers::default())[0]
            .suggestion
            .and_then(|s| s.task);
        assert_eq!(first.map(|t| t.id.as_str()), Some("b"));
    }

    #[test]
    fn one_approval_plans_a_day() {
        let (routines, meetings) = (presets(), sample());
        let tasks = [task("a", "Pomodoro"), task("b", "Pomodoro")];
        let before = Day {
            tasks: &tasks,
            ..day(607.0, &routines, &meetings, &[])
        };
        let offers = before.offers(&Answers::default());
        assert!(offers.len() > 2);
        let plans: Vec<_> = offers
            .iter()
            .enumerate()
            .filter_map(|(k, o)| {
                let s = o.suggestion?;
                Some(Planned {
                    id: k.to_string(),
                    routine: s.routine.id.clone(),
                    task: s.task.map(|t| t.id.clone()),
                    repeat: None,
                    day: 20_816,
                    at: o.gap.from,
                    rounds: s.rounds,
                    keeps: false,
                })
            })
            .collect();
        let after = Day {
            plans: &plans,
            ..before
        };
        assert_eq!(after.message(None), None, "nothing runs into anything");
        for task in &tasks {
            let same = |p: &&Planned| p.task.as_ref() == Some(&task.id);
            assert_eq!(plans.iter().filter(same).count(), 1);
        }
    }

    #[test]
    fn another_suggestion_comes_until_you_say_no() {
        let (routines, meetings) = (presets(), sample());
        let d = day(607.0, &routines, &meetings, &[]);
        let mut answers = Answers::default();
        let name = |answers: &Answers| {
            let offer = d.offers(answers).remove(0);
            offer.suggestion.map(|s| s.routine.name.clone())
        };
        let first = name(&answers);
        let gap = d.gaps()[0];
        answers.another(gap);
        assert_ne!(name(&answers), first);
        answers.reject(gap);
        assert_eq!(name(&answers), None);
        answers.another(gap);
        assert_eq!(name(&answers), first);
        for _ in 0..d.offers(&answers)[0].many {
            answers.another(gap);
        }
        assert_eq!(name(&answers), first);
    }

    #[test]
    fn training_comes_after_work_and_study() {
        let routines = presets();
        let d = day(540.0, &routines, &[], &[]);
        let mut answers = Answers::default();
        let mut categories = Vec::new();
        for _ in 0..d.offers(&answers)[0].many {
            let s = d.offers(&answers)[0].suggestion.unwrap();
            categories.push(s.routine.category == Category::Training);
            answers.another(d.gaps()[0]);
        }
        assert_eq!(categories.len(), routines.len());
        assert!(categories.is_sorted());
    }

    #[test]
    fn a_routine_that_runs_into_a_meeting_gets_fewer_rounds_or_another_start() {
        let (routines, meetings) = (presets(), sample());
        let plans = [plan("Pomodoro", 885.0, 4), plan("Training", 1080.0, 4)];
        let d = day(607.0, &routines, &meetings, &plans);
        let Some(Message::Clash {
            with,
            rounds,
            start,
            count,
            ..
        }) = d.message(None)
        else {
            panic!("no message");
        };
        assert_eq!((with.name, with.from), ("Planning", 960.0));
        assert_eq!((rounds, count), (Some(2), 1));
        assert_eq!(start, Some(715.0), "two hours before the client call");
        let later = day(607.0, &routines, &meetings, &plans[..1]).free_start(&plans[0]);
        assert_eq!(
            later,
            Some(995.0),
            "after the last meeting, which is nearer"
        );
        let kept = [Planned {
            keeps: true,
            ..plans[0].clone()
        }];
        assert_eq!(day(607.0, &routines, &meetings, &kept).message(None), None);
        let over = Message::Missed {
            plan: &plans[0],
            start: Some(1105.0),
        };
        let d = day(1010.0, &routines, &meetings, &plans);
        assert_eq!(d.message(None), Some(over));
    }

    #[test]
    fn a_full_day_has_no_free_start() {
        let routines = presets();
        let all = [meeting(0.0, MIDNIGHT, "Conference")];
        let plans = [plan("Pomodoro", 885.0, 4)];
        let d = day(607.0, &routines, &all, &plans);
        let Some(Message::Clash { rounds, start, .. }) = d.message(None) else {
            panic!("no message");
        };
        assert_eq!((rounds, start), (None, None));
    }

    #[test]
    fn a_meeting_that_moves_comes_before_every_other_message() {
        let routines = presets();
        let old = sample();
        let mut new = sample();
        (new[2].from, new[2].to) = (885.0, 915.0);
        (new[0].from, new[0].to) = (575.0, 605.0);
        let moves = moved(&old, &new, 607.0);
        assert_eq!(moves.len(), 1, "the standup is over");
        let plans = [plan("Stretching", 890.0, 10)];
        let d = day(607.0, &routines, &new, &plans);
        let Some(Message::Moved { meeting, was, plan }) = d.message(moves.first()) else {
            panic!("no message");
        };
        assert_eq!((meeting.name.as_str(), was), ("Client call", 840.0));
        assert_eq!(plan, Some((&plans[0], Some(870.0))));
        // A meeting that went away has nothing to say.
        let d = day(607.0, &routines, &new[..1], &[]);
        assert_eq!(d.message(moves.first()), None);
    }

    #[test]
    fn a_routine_that_did_not_start_gets_the_next_free_time() {
        let (routines, meetings) = (presets(), sample());
        let mut plans = [plan("Training", 615.0, 4)];
        let at = |now, plans: &[Planned]| {
            let d = day(now, &routines, &meetings, plans);
            matches!(d.message(None), Some(Message::Missed { start: Some(at), .. }) if at >= now)
        };
        assert!(!at(630.0, &plans), "a start is still possible");
        assert!(at(631.0, &plans));
        plans[0].keeps = true;
        assert!(!at(631.0, &plans), "the person answered already");
        plans[0].keeps = false;
        let d = day(1430.0, &routines, &meetings, &plans);
        let start = None;
        let plan = &plans[0];
        assert_eq!(d.message(None), Some(Message::Missed { plan, start }));
    }

    #[test]
    fn a_session_that_runs_takes_its_time() {
        let routines = presets();
        let live = routines.iter().find(|r| r.name == "Pomodoro").unwrap();
        let mut d = day(600.0, &routines, &[], &[]);
        d.live = Some((590.0, 770.0, live));
        assert_eq!(d.gaps()[0].from, 775.0);
        let offers = d.offers(&Answers::default());
        assert_ne!(offers[0].suggestion.unwrap().routine.name, "Pomodoro");
        let plans = [plan("Training", 765.0, 4)];
        d.plans = &plans;
        assert_eq!(d.clashes(&plans[0])[0].name, "Pomodoro");
    }

    #[test]
    fn a_start_stays_on_the_grid_and_in_the_day() {
        assert_eq!((next_start(605.0), next_start(605.1)), (605.0, 610.0));
        assert_eq!(limit_start(612.0, 30.0), 610.0);
        assert_eq!(limit_start(1430.0, 32.0), 1405.0);
        assert_eq!(limit_start(-20.0, 30.0), 0.0);
        assert_eq!(limit_start(300.0, 2000.0), 0.0);
    }

    #[test]
    fn a_change_keeps_a_plan_and_a_meeting_in_the_day() {
        let routines = presets();
        let pomodoro = routines.iter().find(|r| r.name == "Pomodoro").unwrap();
        let mut late = plan("Pomodoro", 1430.0, 4);
        late.keeps = true;
        late.settle(pomodoro);
        assert_eq!((late.at, late.rounds, late.keeps), (1320.0, 4, false));
        late.rounds = 500;
        late.settle(pomodoro);
        assert_eq!((late.at, late.rounds), (0.0, 48));

        let mut m = meeting(600.0, 630.0, "Call");
        m.place(1430.0, 30.0);
        assert_eq!((m.from, m.to), (1410.0, 1440.0));
        m.place(-20.0, 1.0);
        assert_eq!((m.from, m.to), (0.0, 5.0));
    }

    #[test]
    fn the_working_hours_never_turn_around() {
        let mut hours = HOURS;
        hours.start_at(1200.0);
        assert_eq!(hours.from, 1020.0);
        hours.end_at(0.0);
        assert_eq!(hours.to, 1080.0);
        hours.end_at(9000.0);
        assert_eq!(hours.to, MIDNIGHT);
    }

    #[test]
    fn a_meeting_in_two_calendars_counts_once() {
        let mut twin = meeting(660.0, 705.0, "Design review");
        twin.id = "other".into();
        let mut own = meeting(660.0, 705.0, "Design review");
        own.by_hand = true;
        let early = meeting(540.0, 550.0, "Call");
        let review = meeting(660.0, 705.0, "Design review");
        let all = gather([&review, &twin, &own, &early]);
        let names: Vec<_> = all.iter().map(|m| (m.name.as_str(), m.by_hand)).collect();
        let expected = [
            ("Call", false),
            ("Design review", false),
            ("Design review", true),
        ];
        assert_eq!(names, expected);
    }

    #[test]
    fn a_meeting_that_moves_twice_keeps_the_time_that_you_know() {
        let at = |from: f64| vec![meeting(from, from + 30.0, "Call")];
        let mut open = vec![Moved {
            meeting: "of another place".into(),
            was: 600.0,
        }];
        follow_moves(&mut open, &at(660.0), &at(720.0), 600.0);
        follow_moves(&mut open, &at(720.0), &at(780.0), 600.0);
        assert_eq!((open.len(), open[1].was), (2, 660.0));
        let mut back = open.clone();
        follow_moves(&mut back, &at(780.0), &at(660.0), 600.0);
        assert_eq!(back.len(), 1, "it is back at its time");
        follow_moves(&mut open, &at(780.0), &[], 600.0);
        assert_eq!(
            open.len(),
            1,
            "it is gone, and the other place did not answer"
        );
    }

    #[test]
    fn a_reminder_comes_once_and_stays_until_the_end() {
        let mut meetings = [meeting(660.0, 690.0, "Call")];
        let mut reminders = Reminders::default();
        assert!(reminders.follow(&meetings, 650.0).is_empty());
        assert_eq!(reminders.follow(&meetings, 655.0).len(), 1);
        assert!(reminders.follow(&meetings, 656.0).is_empty());
        assert!(reminders.first().is_some());
        // It moves, so the old reminder goes, and a new one comes later.
        (meetings[0].from, meetings[0].to) = (720.0, 750.0);
        assert!(reminders.follow(&meetings, 657.0).is_empty());
        assert!(reminders.first().is_none());
        assert_eq!(reminders.follow(&meetings, 716.0).len(), 1);
        reminders.follow(&meetings, 740.0);
        assert!(reminders.first().is_some());
        reminders.follow(&meetings, 750.0);
        assert!(reminders.first().is_none());
        reminders.close_first();
    }

    #[test]
    fn a_reminder_comes_five_minutes_before() {
        let meetings = sample();
        let names = |now| soon(&meetings, now).map(|m| m.name.as_str()).last();
        assert_eq!(names(654.9), None);
        assert_eq!(names(655.0), Some("Design review"));
        assert_eq!(names(660.0), None);
        assert_eq!(next_reminder(&meetings, 655.0), Some(835.0));
        assert_eq!(next_reminder(&meetings, 1000.0), None);
    }

    #[test]
    fn the_next_entry_can_be_after_the_working_hours() {
        let routines = presets();
        let night = [meeting(1290.0, MIDNIGHT, "Launch")];
        let d = day(607.0, &routines, &night, &[]);
        assert_eq!(d.next(607.0), Some(("Launch", 1290.0)));
    }

    #[test]
    fn a_plan_without_its_routine_takes_no_time() {
        let plans = [Planned {
            routine: "gone".into(),
            ..plan("Training", 700.0, 4)
        }];
        let d = day(607.0, &[], &[], &plans);
        assert_eq!((d.plans().len(), d.planned()), (0, (0, 0.0)));
        assert_eq!(d.free_start(&plans[0]), None);
    }
}
