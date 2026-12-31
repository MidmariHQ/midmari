//! Sessions of the past, and what they add up to. A day is the number of days since 1970-01-01, where you were.

use crate::routine::{Category, Kind, Routine, Scene};
use crate::session::{Session, State, Step};

/// The task of a session, with the name that it had then.
#[derive(Clone, PartialEq, Debug)]
pub struct ForTask {
    pub id: String,
    pub name: String,
}

/// One run of a routine. It keeps copies, so it stays complete when the routine changes or goes.
#[derive(Clone, PartialEq, Debug)]
pub struct Record {
    pub id: String,
    pub routine: String,
    pub name: String,
    pub category: Category,
    pub task: Option<ForTask>,
    /// The start: seconds since 1970 in UTC, and the day and the minute on the clock on the wall.
    pub started: i64,
    pub day: i32,
    pub minute: u32,
    pub steps: Vec<Step>,
    /// The step that the session reached, and the seconds left in it.
    pub index: usize,
    pub left: f64,
    /// It is over: finished or stopped. The app has one session at most that is not.
    pub over: bool,
    pub note: String,
    /// A person added it, and no timer ran.
    pub by_hand: bool,
}

/// A session of the past that a person adds.
#[derive(Clone, PartialEq, Debug)]
pub struct Past {
    /// The ID, the name, and the category of its routine.
    pub routine: String,
    pub name: String,
    pub category: Category,
    /// Where you were, as in a record.
    pub day: i32,
    pub minute: u32,
    /// The minutes in focus.
    pub minutes: u32,
}

impl Past {
    /// Half an hour that ends now, given as the day and the minutes after midnight.
    pub fn new(routine: &Routine, today: i32, now: u32) -> Self {
        let mut past = Self {
            routine: String::new(),
            name: String::new(),
            category: Category::Training,
            day: today,
            minute: now,
            minutes: 30,
        };
        past.choose(routine);
        past.limit(today, now);
        past
    }

    pub fn choose(&mut self, routine: &Routine) {
        self.routine.clone_from(&routine.id);
        self.name.clone_from(&routine.name);
        self.category = routine.category;
    }

    /// It ends now at the latest, lasts half a day at most, and is not older than ten years.
    pub fn limit(&mut self, today: i32, now: u32) {
        const DAY: i64 = 1440;
        self.minutes = self.minutes.clamp(1, 720);
        let latest = i64::from(today) * DAY + i64::from(now) - i64::from(self.minutes);
        let start = i64::from(self.day) * DAY + i64::from(self.minute);
        let start = start.clamp(latest - 3650 * DAY, latest);
        self.day = start.div_euclid(DAY) as i32;
        self.minute = start.rem_euclid(DAY) as u32;
    }

    /// One focus step that ran to its end. `started` is the start in seconds since 1970, in UTC.
    pub fn record(self, id: String, started: i64) -> Record {
        let secs = f64::from(self.minutes) * 60.0;
        let step = Step {
            name: self.name.clone(),
            kind: Kind::Focus,
            secs,
            speed: None,
            scene: Scene::Plain,
            waits: false,
            round: 1,
            place: None,
            ran: secs,
            meters: 0.0,
        };
        Record {
            id,
            routine: self.routine,
            name: self.name,
            category: self.category,
            task: None,
            started,
            day: self.day,
            minute: self.minute,
            steps: vec![step],
            index: 0,
            left: 0.0,
            over: true,
            note: String::new(),
            by_hand: true,
        }
    }
}

impl Record {
    /// Takes over the state of the session.
    pub fn follow(&mut self, s: &Session) {
        self.steps.clone_from(&s.steps);
        (self.index, self.left) = (s.index, s.left);
        self.over = !s.is_live();
    }

    /// Brings a session from outside of the app into its limits.
    pub fn limit(&mut self) {
        const DAY: f64 = 86_400.0;
        for step in &mut self.steps {
            step.secs = step.secs.clamp(0.0, DAY);
            step.ran = step.ran.clamp(0.0, DAY);
            step.meters = step.meters.clamp(0.0, 1_000_000.0);
        }
        self.left = self.left.clamp(0.0, DAY);
    }

    /// The seconds in focus.
    pub fn focus(&self) -> f64 {
        let focus = self.steps.iter().filter(|s| s.kind == Kind::Focus);
        focus.map(|s| s.ran).sum::<f64>() + 0.0
    }

    /// The seconds that ran.
    pub fn ran(&self) -> f64 {
        self.steps.iter().map(|s| s.ran).sum::<f64>() + 0.0
    }

    pub fn meters(&self) -> f64 {
        self.steps.iter().map(|s| s.meters).sum::<f64>() + 0.0
    }

    /// The average speed of the walk in km/h.
    pub fn speed(&self) -> Option<f64> {
        let walk = self.steps.iter().filter(|s| s.meters > 0.0);
        let secs: f64 = walk.map(|s| s.ran).sum();
        (secs > 0.0).then(|| self.meters() / secs * 3.6)
    }

    pub fn stopped_early(&self) -> bool {
        self.left > 0.0
    }

    pub fn rounds(&self) -> usize {
        self.steps.iter().map(|s| s.round).max().unwrap_or(1)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Measure {
    /// Minutes of focus.
    Focus,
    Sessions,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Period {
    Day,
    Week,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Goal {
    pub id: String,
    pub measure: Measure,
    /// Minutes or sessions.
    pub amount: u32,
    pub period: Period,
    /// Without one, every session counts.
    pub category: Option<Category>,
    /// Saturday and Sunday do not break a streak of days.
    pub weekdays: bool,
}

/// How far a goal is, in its own measure.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Progress {
    pub now: f64,
    /// The days or weeks in a row, and the most of them.
    pub streak: u32,
    pub best: u32,
}

/// The day of the week, from 0 for Monday.
pub fn weekday(day: i32) -> i32 {
    // 1970-01-01 was a Thursday.
    (day + 3).rem_euclid(7)
}

fn counts(r: &Record, category: Option<Category>) -> bool {
    r.over && category.is_none_or(|c| c == r.category)
}

/// The seconds in focus on each day, from `first` on.
pub fn focus_by_day(
    records: &[Record],
    category: Option<Category>,
    first: i32,
    days: usize,
) -> Vec<f64> {
    let mut sums = vec![0.0; days];
    for r in records.iter().filter(|r| counts(r, category)) {
        if let Some(sum) = usize::try_from(r.day - first)
            .ok()
            .and_then(|k| sums.get_mut(k))
        {
            *sum += r.focus();
        }
    }
    sums
}

/// The records of these days, the newest first.
pub fn between(
    records: &[Record],
    category: Option<Category>,
    first: i32,
    days: usize,
) -> Vec<&Record> {
    let in_range = |r: &&Record| (first..first + days as i32).contains(&r.day);
    let mut found: Vec<_> = records
        .iter()
        .filter(|r| counts(r, category))
        .filter(in_range)
        .collect();
    found.sort_by_key(|r| std::cmp::Reverse((r.day, r.minute, r.started)));
    found
}

impl Goal {
    /// The limits of the amount.
    pub fn limit(&mut self) {
        let most = if self.measure == Measure::Focus {
            6000
        } else {
            99
        };
        self.amount = self.amount.clamp(1, most);
    }

    /// Whether this day asks for something.
    pub fn asks(&self, day: i32) -> bool {
        self.period == Period::Week || !self.weekdays || weekday(day) < 5
    }

    fn amount_of(&self, records: &[Record], first: i32, days: i32) -> f64 {
        let range = first..first + days;
        let found = records
            .iter()
            .filter(|r| counts(r, self.category) && range.contains(&r.day));
        match self.measure {
            Measure::Focus => found.map(|r| r.focus()).sum::<f64>() / 60.0 + 0.0,
            Measure::Sessions => found.count() as f64,
        }
    }

    /// A day or a week that is still open never breaks a streak. It adds to it once the goal is met.
    pub fn progress(&self, records: &[Record], today: i32) -> Progress {
        let (length, start) = match self.period {
            Period::Day => (1, today),
            Period::Week => (7, today - weekday(today)),
        };
        let now = self.amount_of(records, start, length);
        let oldest = records.iter().map(|r| r.day).min().unwrap_or(today);
        let (mut streak, mut best, mut run, mut open) = (0, 0, 0, true);
        if now >= f64::from(self.amount) && self.asks(start) {
            (streak, run, best) = (1, 1, 1);
        }
        let mut first = start - length;
        while first + length > oldest {
            if self.asks(first) {
                if self.amount_of(records, first, length) >= f64::from(self.amount) {
                    run += 1;
                    best = best.max(run);
                    if open {
                        streak = run;
                    }
                } else {
                    (open, run) = (false, 0);
                }
            }
            first -= length;
        }
        Progress { now, streak, best }
    }
}

/// Whether a session that ended belongs in the history.
pub fn keeps(s: &Session) -> bool {
    s.state != State::Ready && s.counts()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routine::presets;

    /// Monday, 28 December 2026.
    const TODAY: i32 = 20_815;

    fn record(day: i32, minutes: f64, category: Category) -> Record {
        let mut s = Session::new(presets().remove(0));
        s.toggle();
        s.advance(10.0);
        s.steps[0].ran = minutes * 60.0;
        let mut r = Record {
            id: format!("{day}-{minutes}"),
            routine: s.routine.id.clone(),
            name: s.routine.name.clone(),
            category,
            task: None,
            started: i64::from(day) * 86_400,
            day,
            minute: 600,
            steps: vec![],
            index: 0,
            left: 0.0,
            over: false,
            note: String::new(),
            by_hand: false,
        };
        r.follow(&s);
        r.over = true;
        r
    }

    fn goal(measure: Measure, amount: u32, period: Period) -> Goal {
        Goal {
            id: "1".into(),
            measure,
            amount,
            period,
            category: None,
            weekdays: false,
        }
    }

    #[test]
    fn today_is_a_monday() {
        assert_eq!((weekday(TODAY), weekday(TODAY - 1), weekday(-1)), (0, 6, 2));
    }

    #[test]
    fn a_past_session_ends_now_at_the_latest() {
        let training = &presets()[0];
        let mut past = Past::new(training, TODAY, 605);
        assert_eq!((past.day, past.minute, past.minutes), (TODAY, 575, 30));
        let mut set = |day, minute, minutes| {
            (past.day, past.minute, past.minutes) = (day, minute, minutes);
            past.limit(TODAY, 605);
            (past.day, past.minute, past.minutes)
        };
        assert_eq!(set(TODAY, 600, 30), (TODAY, 575, 30));
        assert_eq!(set(TODAY + 3, 10, 30), (TODAY, 575, 30));
        assert_eq!(set(TODAY, 300, 5000), (TODAY - 1, 1325, 720));
        assert_eq!(set(TODAY - 4, 1430, 0), (TODAY - 4, 1430, 1));
        assert!(set(0, 0, 30).0 > TODAY - 3660);
        // Just after midnight, it began yesterday.
        assert_eq!(Past::new(training, TODAY, 5).minute, 1415);
        assert_eq!(Past::new(training, TODAY, 5).day, TODAY - 1);
    }

    #[test]
    fn a_past_session_counts_like_each_other_one() {
        let mut past = Past::new(&presets()[0], TODAY - 1, 1200);
        past.minutes = 45;
        let mut all = vec![record(TODAY, 60.0, Category::Training)];
        let goal = goal(Measure::Focus, 45, Period::Day);
        assert_eq!(goal.progress(&all, TODAY).streak, 1);
        let added = past.record("p".into(), 0);
        assert!(added.by_hand && added.over && !added.stopped_early());
        assert_eq!((added.focus(), added.ran()), (2700.0, 2700.0));
        all.push(added);
        assert_eq!(goal.progress(&all, TODAY).streak, 2);
        assert_eq!(
            focus_by_day(&all, Some(Category::Training), TODAY - 1, 1),
            [2700.0]
        );
    }

    #[test]
    fn each_day_has_its_focus() {
        use Category::{Study, Work};
        let mut all = vec![
            record(TODAY, 50.0, Work),
            record(TODAY - 2, 25.0, Work),
            record(TODAY - 2, 10.0, Study),
            record(TODAY - 9, 99.0, Work),
        ];
        assert_eq!(
            focus_by_day(&all, None, TODAY - 2, 3),
            [2100.0, 0.0, 3000.0]
        );
        assert_eq!(
            focus_by_day(&all, Some(Study), TODAY - 2, 3),
            [600.0, 0.0, 0.0]
        );
        assert_eq!(between(&all, None, TODAY - 6, 7).len(), 3);
        all[0].over = false;
        assert_eq!(between(&all, None, TODAY, 1).len(), 0, "it still runs");
    }

    #[test]
    fn an_open_day_does_not_break_a_streak() {
        let g = goal(Measure::Focus, 60, Period::Day);
        let mut all: Vec<_> = [1, 2, 3, 5, 6, 7, 8]
            .map(|d| record(TODAY - d, 60.0, Category::Work))
            .into();
        let p = g.progress(&all, TODAY);
        assert_eq!((p.now, p.streak, p.best), (0.0, 3, 4));
        all.push(record(TODAY, 61.0, Category::Work));
        assert_eq!(g.progress(&all, TODAY).streak, 4);
    }

    #[test]
    fn a_weekend_can_be_free() {
        let mut g = goal(Measure::Focus, 60, Period::Day);
        let all = [3, 4, 5].map(|d| record(TODAY - d, 60.0, Category::Work));
        assert_eq!(g.progress(&all, TODAY).streak, 0);
        g.weekdays = true;
        assert_eq!(g.progress(&all, TODAY).streak, 3);
        // A goal that is met on Saturday counts on no day, so Sunday cannot take it away.
        let mut all = all.to_vec();
        all.push(record(TODAY - 2, 60.0, Category::Work));
        assert_eq!(g.progress(&all, TODAY - 2).streak, 3);
        assert_eq!(g.progress(&all, TODAY - 1).streak, 3);
    }

    #[test]
    fn a_week_starts_on_monday() {
        let mut g = goal(Measure::Sessions, 2, Period::Week);
        g.category = Some(Category::Training);
        let all = [0, 1, 7, 8, 9].map(|d| record(TODAY - d, 5.0, Category::Training));
        let p = g.progress(&all, TODAY);
        assert_eq!((p.now, p.streak, p.best), (1.0, 2, 2));
        g.category = Some(Category::Work);
        assert_eq!(g.progress(&all, TODAY).now, 0.0);
    }

    #[test]
    fn no_sessions_give_no_streak() {
        let p = goal(Measure::Sessions, 1, Period::Day).progress(&[], TODAY);
        assert_eq!((p.now, p.streak, p.best), (0.0, 0, 0));
    }
}
