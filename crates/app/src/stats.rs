//! The Stats screen: focus time, goals, and the history.

use crate::clock::{day_name, last_with, moment, short_date, weekday, weekday_name};
use crate::connect::on;
use crate::controller::{App, Shared};
use crate::editor::CATEGORIES;
use crate::keeper::Data;
use crate::view_model as view;
use crate::view_model::position;
use crate::words::{self, tr};
use crate::{
    Bar, CategoryRow, ChartLine, Fact, GoalNote, GoalRow, HistoryDay, HistoryRow, Stats,
    TimerWindow,
};
use midmari_adapters::storage::new_id;
use midmari_core::history::{Goal, Measure, Past, Period, Record, between, focus_by_day};
use midmari_core::routine::Category;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

const RANGES: [usize; 2] = [7, 30];
const PAGE: usize = 12;

#[derive(Clone, PartialEq, Default)]
enum Detail {
    #[default]
    None,
    Goal(Goal),
    Session(String),
    /// A session of the past that a person adds.
    Past(Past),
}

/// What a person looks at.
#[derive(Default)]
pub(crate) struct StatsView {
    /// The place in `RANGES`.
    range: usize,
    /// How many ranges back.
    back: i32,
    category: Option<Category>,
    day: Option<i32>,
    shown: usize,
    detail: Detail,
}

pub(crate) fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Hours and minutes, from seconds.
pub(crate) fn time(secs: f64) -> SharedString {
    if secs < 30.0 {
        return tr!("{0} min", 0);
    }
    view::span((secs / 60.0).round() * 60.0)
}

fn amount(goal: &Goal, value: f64) -> SharedString {
    match goal.measure {
        Measure::Focus => time(value * 60.0),
        Measure::Sessions => words::sessions(value as usize),
    }
}

pub(crate) fn goal_title(goal: &Goal) -> SharedString {
    let n = goal.amount as usize;
    let time = time(f64::from(goal.amount) * 60.0);
    let much = match (goal.measure, goal.category) {
        (Measure::Focus, None) => tr!("{0} of focus", time),
        (Measure::Focus, Some(Category::Training)) => tr!("{0} of training", time),
        (Measure::Focus, Some(Category::Work)) => tr!("{0} of work", time),
        (Measure::Focus, Some(Category::Study)) => tr!("{0} of study", time),
        (Measure::Sessions, None) => words::sessions(n),
        (Measure::Sessions, Some(category)) => {
            let kind = match category {
                Category::Training => tr!("training"),
                Category::Work => tr!("work"),
                Category::Study => tr!("study"),
            };
            words::sessions_of(n, &kind)
        }
    };
    match goal.period {
        Period::Day => tr!("{0} a day", much),
        Period::Week => tr!("{0} a week", much),
    }
}

/// The lines of the chart: at most five, at round times. The last one is the top.
fn grid(most: f64) -> Vec<f64> {
    let units = [15.0, 30.0, 60.0, 120.0, 180.0, 240.0].map(|m| m * 60.0);
    let unit = units
        .into_iter()
        .find(|u| most / u <= 4.0)
        .unwrap_or(360.0 * 60.0);
    let lines = (most / unit).ceil().max(1.0) as usize;
    (0..=lines).map(|k| k as f64 * unit).collect()
}

pub(crate) fn part(value: f64) -> SharedString {
    let end = (value.clamp(0.0, 1.0) * 359.9 - 90.0).to_radians();
    if value <= 0.0 {
        return SharedString::default();
    }
    let (x, y) = (50.0 + 44.0 * end.cos(), 50.0 + 44.0 * end.sin());
    let long = u8::from(value > 0.5);
    format!("M50 6A44 44 0 {long} 1 {x:.2} {y:.2}").into()
}

fn done(r: &Record) -> f64 {
    r.steps[..r.index.min(r.steps.len())]
        .iter()
        .map(|s| s.secs)
        .sum::<f64>()
        + r.steps.get(r.index).map_or(0.0, |s| s.secs - r.left)
}

fn history_row(r: &Record) -> HistoryRow {
    let mut about = vec![view::clock(f64::from(r.minute)).into(), time(r.focus())];
    if r.meters() > 0.0 {
        about.push(view::distance(r.meters()));
    }
    if r.stopped_early() {
        about.push(tr!("stopped early"));
    }
    if r.by_hand {
        about.push(tr!("added manually"));
    }
    HistoryRow {
        id: r.id.as_str().into(),
        name: words::name(&r.name),
        about: words::list(about),
        note: r.note.as_str().into(),
        task: r
            .task
            .as_ref()
            .map_or("".into(), |t| t.name.as_str().into()),
        ring: view::paths(&r.steps, done(r)),
    }
}

impl App {
    /// What the kept session added to a goal: one of the day before one of the week.
    pub fn show_kept(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let record = self.kept.as_ref();
        let record = record.and_then(|id| self.records.iter().find(|r| r.id == *id));
        w.set_kept(record.is_some());
        w.set_session_note(record.map_or("".into(), |r| r.note.as_str().into()));
        let goal = record.and_then(|r| {
            let counts = |g: &&Goal| g.category.is_none_or(|c| c == r.category);
            let goals = || self.goals.iter().filter(counts);
            goals()
                .find(|g| g.period == Period::Day && g.asks(r.day))
                .or_else(|| goals().find(|g| g.period == Period::Week))
                .map(|g| self.goal_row(g, r.day))
        });
        self.show_kept_task(&w);
        w.set_goal(goal.map_or_else(GoalNote::default, |g| GoalNote {
            title: g.title,
            now: g.now,
            part: g.part,
        }));
    }

    fn goal_row(&self, goal: &Goal, today: i32) -> GoalRow {
        let p = goal.progress(&self.records, today);
        let reached = p.now >= f64::from(goal.amount);
        let much = amount(goal, p.now);
        let now = match (goal.period, reached) {
            (Period::Day, true) => tr!("Goal reached, {0} today", much),
            (Period::Day, false) => tr!("{0} today", much),
            (Period::Week, true) => tr!("Goal reached, {0} this week", much),
            (Period::Week, false) => tr!("{0} this week", much),
        };
        let row = |n: u32| match goal.period {
            Period::Day => words::days(n as usize),
            Period::Week => words::weeks(n as usize),
        };
        let streak = match p.streak {
            0 => tr!("No streak yet"),
            n if p.best > n => tr!("Streak: {0}, best: {1}", row(n), p.best),
            n => tr!("Streak: {0}", row(n)),
        };
        GoalRow {
            id: goal.id.as_str().into(),
            title: goal_title(goal),
            now,
            streak,
            part: part(p.now / f64::from(goal.amount)),
            category: goal.category.map_or(-1, |c| position(&CATEGORIES, &c)),
        }
    }

    pub fn show_stats(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let g = w.global::<Stats>();
        g.set_state(match self.data {
            Data::Loading => 1,
            Data::Failed => 2,
            _ if self.records.is_empty() && !matches!(self.stats.detail, Detail::Past(_)) => 3,
            _ => 0,
        });
        let name = &self.session.routine.name;
        g.set_first_action(if self.session.is_live() {
            tr!("Open the timer")
        } else {
            tr!("Start {0}", words::name(name))
        });
        let today = self.moment().day;
        self.show_numbers(&g, today);
        g.set_goals(model(
            self.goals
                .iter()
                .map(|goal| self.goal_row(goal, today))
                .collect(),
        ));
        self.show_history(&g, today);
        self.show_detail(&g, today);
    }

    /// The first day of the period.
    fn first_day(&self, today: i32) -> i32 {
        let days = RANGES[self.stats.range] as i32;
        today - (self.stats.back + 1) * days + 1
    }

    fn show_numbers(&self, g: &Stats, today: i32) {
        let v = &self.stats;
        let days = RANGES[v.range];
        let first = self.first_day(today);
        let last = first + days as i32 - 1;
        let focus = focus_by_day(&self.records, v.category, first, days);
        let total: f64 = focus.iter().sum();
        let before: f64 = focus_by_day(&self.records, v.category, first - days as i32, days)
            .iter()
            .sum();
        let oldest = self.records.iter().map(|r| r.day).min().unwrap_or(today);
        g.set_range(v.range as i32);
        g.set_category(v.category.map_or(0, |c| position(&CATEGORIES, &c) + 1));
        g.set_period(if v.back == 0 {
            tr!("Last {0} days", days)
        } else {
            tr!("{0} to {1}", short_date(first), short_date(last))
        });
        g.set_total(time(total));
        let change = total - before;
        g.set_compared(match () {
            () if oldest >= first => tr!("of focus"),
            () if change.abs() < 60.0 => tr!("of focus, the same as before"),
            () if change > 0.0 => tr!(
                "of focus, {0} more than the previous {1} days",
                time(change),
                days
            ),
            () => tr!(
                "of focus, {0} less than the previous {1} days",
                time(-change),
                days
            ),
        });
        g.set_can_earlier(oldest < first);
        g.set_can_later(v.back > 0);

        let is_line = |goal: &&Goal| {
            goal.period == Period::Day
                && goal.measure == Measure::Focus
                && goal.category == v.category
        };
        let goal = self.goals.iter().find(is_line);
        let aim = goal.map_or(0.0, |goal| f64::from(goal.amount) * 60.0);
        let most = focus.iter().copied().fold(aim.max(3600.0), f64::max);
        let grid = grid(most);
        let top = grid[grid.len() - 1];
        g.set_lines(model(
            grid.iter()
                .map(|secs| ChartLine {
                    at: (secs / top) as f32,
                    text: match (secs / 60.0) as u32 {
                        m if m % 60 == 0 => tr!("{0}h", m / 60),
                        m => tr!("{0}m", m),
                    },
                })
                .collect(),
        ));
        let bar = |(k, secs): (usize, &f64)| {
            let day = first + k as i32;
            let sessions = between(&self.records, v.category, day, 1).len();
            let named = day_name(day, today);
            let text = match (days, day == today) {
                (_, true) => tr!("Today"),
                (7, _) => weekday_name(day),
                _ if (last - day) % 7 == 0 => short_date(day),
                _ => SharedString::new(),
            };
            Bar {
                day,
                size: (secs / top) as f32,
                goal: goal
                    .filter(|goal| goal.asks(day))
                    .map_or(-1.0, |_| (aim / top) as f32),
                text,
                strong: day == today,
                picked: v.day == Some(day),
                spoken: words::list([named.clone(), time(*secs)]),
                value: time(*secs),
                note: words::list([named, words::sessions(sessions)]),
            }
        };
        g.set_bars(model(focus.iter().enumerate().map(bar).collect()));
        g.set_goal_line(match goal {
            Some(goal) if goal.weekdays => tr!("Goal: {0} on weekdays", time(aim)),
            Some(_) => tr!("Goal: {0} a day", time(aim)),
            None => "".into(),
        });

        let found = between(&self.records, v.category, first, days);
        let active = focus.iter().filter(|f| **f > 0.0).count().max(1);
        let walked: f64 = found.iter().map(|r| r.meters()).sum();
        let best = focus.iter().copied().fold(0.0, f64::max);
        let fact = |value: SharedString, text: SharedString| Fact { value, text };
        g.set_facts(model(vec![
            fact(time(total / active as f64), tr!("per active day")),
            fact(
                found.len().to_string().into(),
                words::sessions_word(found.len()),
            ),
            if walked > 0.0 {
                fact(view::distance(walked), tr!("walked"))
            } else {
                fact(time(best), tr!("best day"))
            },
        ]));
        let sums = CATEGORIES.map(|c| {
            focus_by_day(&self.records, Some(c), first, days)
                .iter()
                .sum::<f64>()
        });
        let most = sums.iter().copied().fold(60.0, f64::max);
        let rows = CATEGORIES.iter().zip(sums).map(|(c, sum)| CategoryRow {
            name: view::category_name(*c),
            share: (sum / most) as f32,
            value: time(sum),
            picked: v.category == Some(*c),
        });
        g.set_categories(model(rows.collect()));
    }

    fn show_history(&self, g: &Stats, today: i32) {
        let v = &self.stats;
        let (first, days) = match v.day {
            Some(day) => (day, 1),
            None => (self.first_day(today), RANGES[v.range]),
        };
        let found = between(&self.records, v.category, first, days);
        let room = v.shown.max(PAGE);
        let mut list: Vec<HistoryDay> = Vec::new();
        for day in found
            .iter()
            .take(room)
            .collect::<Vec<_>>()
            .chunk_by(|a, b| a.day == b.day)
        {
            let all = found.iter().filter(|r| r.day == day[0].day);
            list.push(HistoryDay {
                name: day_name(day[0].day, today),
                value: time(all.map(|r| r.focus()).sum()),
                rows: model(day.iter().map(|r| history_row(r)).collect()),
            });
        }
        g.set_days(model(list));
        g.set_more(found.len() > room);
        g.set_picked_day(match v.day {
            Some(_) => tr!("Show all {0} days", RANGES[v.range]),
            None => "".into(),
        });
    }

    fn show_detail(&self, g: &Stats, today: i32) {
        g.set_detail(match &self.stats.detail {
            Detail::None => 0,
            Detail::Goal(goal) => {
                g.set_goal_is_new(!self.goals.iter().any(|x| x.id == goal.id));
                g.set_goal_measure(i32::from(goal.measure == Measure::Sessions));
                g.set_goal_amount(goal.amount.to_string().into());
                let long = goal.measure == Measure::Focus && goal.amount >= 60;
                let hours = if long {
                    time(f64::from(goal.amount) * 60.0)
                } else {
                    SharedString::new()
                };
                g.set_goal_hours(hours);
                g.set_goal_period(i32::from(goal.period == Period::Week));
                g.set_goal_category(goal.category.map_or(0, |c| position(&CATEGORIES, &c) + 1));
                g.set_goal_weekdays(goal.weekdays);
                1
            }
            Detail::Session(id) => {
                let Some(r) = self.records.iter().find(|r| r.id == *id) else {
                    return g.set_detail(0);
                };
                g.set_name(words::name(&r.name));
                g.set_focus(time(r.focus()));
                g.set_ring(view::paths(&r.steps, done(r)));
                let start = f64::from(r.minute);
                let mut facts: Vec<SharedString> = vec![
                    tr!("of focus, {0} in total", time(r.ran())),
                    words::list([day_name(r.day, today), view::clock(start).into()]),
                ];
                if let Some(speed) = r.speed() {
                    facts.push(tr!(
                        "{0} at {1} km/h",
                        view::distance(r.meters()),
                        words::decimal(speed)
                    ));
                }
                if let Some(task) = &r.task {
                    facts.push(tr!("For {0}", task.name));
                }
                if r.stopped_early() {
                    facts.push(tr!("Stopped early"));
                }
                if r.by_hand {
                    facts.push(tr!("Added manually"));
                }
                g.set_session_facts(model(facts));
                g.set_note(r.note.as_str().into());
                g.set_can_run(self.routines.iter().any(|x| x.id == r.routine));
                2
            }
            Detail::Past(past) => {
                let names = self.routines.iter().map(|r| words::name(&r.name));
                g.set_past_routines(model(names.collect()));
                let place = self.routines.iter().position(|r| r.id == past.routine);
                g.set_past_routine(place.map_or(-1, |k| k as i32));
                g.set_past_day(match today - past.day {
                    0 => tr!("Today"),
                    1 => tr!("Yesterday"),
                    _ => short_date(past.day),
                });
                g.set_past_weekday(weekday(past.day));
                let start = f64::from(past.minute);
                g.set_past_start(view::clock(start).into());
                g.set_past_minutes(past.minutes.to_string().into());
                let end = view::clock(start + f64::from(past.minutes));
                g.set_past_ends(tr!("Ends {0}", end));
                3
            }
        });
    }

    fn new_past(&mut self) {
        self.leave_detail();
        let now = self.moment();
        // The routine that ran last is a good guess.
        let last = self.records.iter().max_by_key(|r| r.started);
        let last = last.and_then(|r| self.routines.iter().find(|x| x.id == r.routine));
        if let Some(routine) = last.or(self.routines.first()) {
            let past = Past::new(routine, now.day, now.minute as u32);
            self.look(|v| v.detail = Detail::Past(past));
        }
    }

    fn past(&mut self, change: impl FnOnce(&mut Past)) {
        let now = self.moment();
        if let Detail::Past(past) = &mut self.stats.detail {
            change(past);
            past.limit(now.day, now.minute as u32);
        }
        self.show_stats();
    }

    fn step_past(&mut self, minutes: i32) {
        self.past(|p| {
            let start = p.minute as i32 + minutes;
            p.day += start.div_euclid(1440);
            p.minute = start.rem_euclid(1440) as u32;
        });
    }

    fn add_past(&mut self) {
        let Detail::Past(past) = std::mem::take(&mut self.stats.detail) else {
            return;
        };
        let started = moment(past.day, f64::from(past.minute));
        let record = past.record(new_id(), started);
        if let Some(storage) = &self.storage {
            storage.save_record(&record);
        }
        // The view moves to the days that show it.
        let today = self.moment().day;
        let v = &mut self.stats;
        let days = today - record.day;
        v.back = days / RANGES[v.range] as i32;
        (v.day, v.shown) = (None, 0);
        v.category = v.category.filter(|c| *c == record.category);
        let id = record.id.clone();
        self.records.push(record);
        self.show_stats();
        self.offer(tr!("Added to your history"), tr!("Undo"), move |a| {
            a.records.retain(|r| r.id != id);
            if let Some(storage) = &a.storage {
                storage.delete_record(&id);
            }
            a.show_stats();
        });
    }

    fn goal(&mut self, change: impl FnOnce(&mut Goal)) {
        if let Detail::Goal(goal) = &mut self.stats.detail {
            change(goal);
            goal.limit();
        }
        self.show_stats();
    }

    fn put_goal(&mut self) {
        let Detail::Goal(goal) = std::mem::take(&mut self.stats.detail) else {
            return;
        };
        self.save_goal(goal);
        self.show_stats();
    }

    fn save_goal(&mut self, goal: Goal) {
        if let Some(storage) = &self.storage {
            storage.save_goal(&goal);
        }
        match self.goals.iter_mut().find(|x| x.id == goal.id) {
            Some(old) => *old = goal,
            None => self.goals.push(goal),
        }
    }

    fn delete_goal(&mut self) {
        let Detail::Goal(goal) = std::mem::take(&mut self.stats.detail) else {
            return;
        };
        self.goals.retain(|x| x.id != goal.id);
        if let Some(storage) = &self.storage {
            storage.delete_goal(&goal.id);
        }
        self.show_stats();
        self.offer(tr!("Goal deleted"), tr!("Undo"), move |a| {
            a.save_goal(goal);
            a.show_stats();
        });
    }

    pub fn set_record_note(&mut self, id: &str, note: &str) {
        if let Some(r) = self.records.iter_mut().find(|r| r.id == id) {
            r.note = note.into();
            if let Some(storage) = &self.storage {
                storage.save_record(r);
            }
        }
        if self.kept.as_deref() == Some(id) {
            self.show_kept();
        }
    }

    fn delete_session(&mut self) {
        let Detail::Session(id) = std::mem::take(&mut self.stats.detail) else {
            return;
        };
        let Some(place) = self.records.iter().position(|r| r.id == id) else {
            return;
        };
        let record = self.records.remove(place);
        if let Some(storage) = &self.storage {
            storage.delete_record(&id);
        }
        self.show_stats();
        let text = tr!("Deleted {0} from your history", words::name(&record.name));
        self.offer(text, tr!("Undo"), move |a| {
            if let Some(storage) = &a.storage {
                storage.save_record(&record);
            }
            a.records.push(record);
            a.show_stats();
        });
    }

    /// Goes back to the last days, and keeps the changes of a goal. Only a new goal goes away.
    pub fn leave_stats(&mut self) {
        self.leave_detail();
        let view = std::mem::take(&mut self.stats);
        (self.stats.range, self.stats.category) = (view.range, view.category);
    }

    /// Closes what is open beside the chart, and keeps the changes of a goal that is saved already.
    fn leave_detail(&mut self) {
        if let Detail::Goal(goal) = std::mem::take(&mut self.stats.detail)
            && self.goals.iter().any(|x| x.id == goal.id)
        {
            self.save_goal(goal);
        }
    }

    /// Opens a session of the history, such as for a note.
    pub fn open_session(&mut self, id: String) {
        self.leave_detail();
        self.stats.detail = Detail::Session(id);
        self.visit(3);
    }

    fn look(&mut self, change: impl FnOnce(&mut StatsView)) {
        change(&mut self.stats);
        self.show_stats();
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let g = window.global::<Stats>();
    let category = |n: i32| (n > 0).then(|| CATEGORIES[n as usize - 1]);
    on!(app, g, on_set_range, |a, n| {
        a.leave_detail();
        a.look(|v| {
            *v = StatsView {
                range: n as usize,
                category: v.category,
                ..StatsView::default()
            }
        });
    });
    on!(app, g, on_set_category, |a, n| a
        .look(|v| (v.category, v.shown) = (category(n), 0)));
    on!(app, g, on_move_period, |a, n| a
        .look(
            |v| (v.back, v.day, v.shown) = ((v.back + n).max(0), None, 0)
        ));
    on!(app, g, on_pick_day, |a, day| {
        a.leave_detail();
        a.look(|v| v.day = (v.day != Some(day)).then_some(day));
    });
    on!(app, g, on_all_days, |a| a.look(|v| v.day = None));
    on!(app, g, on_show_more, |a| a
        .look(|v| v.shown = v.shown.max(PAGE) + PAGE));
    on!(app, g, on_open_goal, |a, id| {
        a.leave_detail();
        let goal = a.goals.iter().find(|x| x.id == id.as_str()).cloned();
        a.look(|v| v.detail = goal.map_or(Detail::None, Detail::Goal));
    });
    on!(app, g, on_new_goal, |a| {
        a.leave_detail();
        a.look(|v| {
            v.detail = Detail::Goal(Goal {
                id: new_id(),
                measure: Measure::Focus,
                amount: 60,
                period: Period::Day,
                category: v.category,
                weekdays: false,
            });
        });
    });
    on!(app, g, on_set_goal_measure, |a, n| a.goal(|x| {
        let new = [Measure::Focus, Measure::Sessions][n as usize];
        if new != x.measure {
            (x.measure, x.amount) = (new, if n == 0 { 60 } else { 3 });
        }
    }));
    on!(app, g, on_step_goal, |a, n| a.goal(|x| {
        let step = if x.measure == Measure::Focus { 15 } else { 1 };
        x.amount = x.amount.saturating_add_signed(n * step).max(step as u32);
    }));
    on!(app, g, on_enter_goal, |a, text| {
        a.goal(|x| x.amount = text.trim().parse().unwrap_or(x.amount))
    });
    on!(app, g, on_set_goal_period, |a, n| {
        a.goal(|x| x.period = [Period::Day, Period::Week][n as usize])
    });
    on!(app, g, on_set_goal_category, |a, n| a
        .goal(|x| x.category = category(n)));
    on!(app, g, on_set_goal_weekdays, |a, on| a
        .goal(|x| x.weekdays = on));
    on!(app, g, on_put_goal, |a| a.put_goal());
    on!(app, g, on_delete_goal, |a| a.delete_goal());
    on!(app, g, on_open_session, |a, id| a.open_session(id.into()));
    on!(app, g, on_set_note, |a, note| {
        if let Detail::Session(id) = a.stats.detail.clone() {
            a.set_record_note(&id, &note);
        }
    });
    on!(app, g, on_run_again, |a| {
        if let Detail::Session(id) = a.stats.detail.clone() {
            let routine = a
                .records
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.routine.clone());
            a.start_routine(&routine.unwrap_or_default());
        }
    });
    on!(app, g, on_delete_session, |a| a.delete_session());
    on!(app, g, on_close, |a| a.look(|v| v.detail = Detail::None));
    on!(app, g, on_new_past, |a| a.new_past());
    on!(app, g, on_pick_past_routine, |a, n| {
        if let Some(routine) = a.routines.get(n as usize).cloned() {
            a.past(|p| p.choose(&routine));
        }
    });
    on!(app, g, on_step_past_day, |a, n| a.past(|p| p.day += n));
    on!(app, g, on_enter_past_day, |a, text| {
        let today = a.moment().day;
        let day = text.trim().parse().ok().and_then(|n| last_with(n, today));
        a.past(|p| p.day = day.unwrap_or(p.day));
    });
    on!(app, g, on_step_past_start, |a, n| a.step_past(5 * n));
    on!(app, g, on_enter_past_start, |a, text| {
        let start = view::parse_clock(&text).map(|m| m as u32);
        a.past(|p| p.minute = start.unwrap_or(p.minute));
    });
    on!(app, g, on_step_past_minutes, |a, n| a.past(|p| {
        p.minutes = p.minutes.saturating_add_signed(5 * n);
    }));
    on!(app, g, on_enter_past_minutes, |a, text| a.past(|p| {
        p.minutes = text.trim().parse().unwrap_or(p.minutes);
    }));
    on!(app, g, on_add_past, |a| a.add_past());
    on!(app, g, on_export, |a| a.export_history());
    on!(app, g, on_first, |a| {
        a.visit(0);
        if !a.session.is_live() {
            a.toggle();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::{Controller, Outside};
    use midmari_adapters::storage::Saved;
    use slint::Model as _;

    #[test]
    fn the_chart_has_a_few_round_lines() {
        assert_eq!(grid(3600.0).len(), 5);
        assert_eq!(grid(4.0 * 3600.0), [0.0, 3600.0, 7200.0, 10800.0, 14400.0]);
        assert_eq!(grid(4.1 * 3600.0), [0.0, 7200.0, 14400.0, 21600.0]);
        assert!(grid(24.0 * 3600.0).len() <= 5);
    }

    #[test]
    fn a_goal_keeps_its_changes_in_every_way_out() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let g = c.window.global::<Stats>();
        let new = |g: &Stats| {
            g.invoke_new_goal();
            g.invoke_put_goal();
        };
        new(&g);
        let id = c.shared().borrow().goals[0].id.clone();
        let ways: [&dyn Fn(); 5] = [
            &|| g.invoke_pick_day(0),
            &|| g.invoke_set_range(1),
            &|| g.invoke_new_goal(),
            &|| g.invoke_open_session("walk".into()),
            &|| g.invoke_leave(),
        ];
        for (n, leave) in ways.iter().enumerate() {
            g.invoke_open_goal(id.as_str().into());
            g.invoke_step_goal(1);
            leave();
            let amount = 60 + 15 * (n as u32 + 1);
            assert_eq!(c.shared().borrow().goals[0].amount, amount, "way {n}");
        }
    }

    /// A person can open a screen while the history still loads.
    #[test]
    fn the_open_screen_shows_the_history_when_it_comes() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let g = c.window.global::<Stats>();
        let shared = c.shared();
        for (saved, state) in [(Ok(Saved::default()), 3), (Err("broken".into()), 2)] {
            shared.borrow_mut().data = Data::Loading;
            c.visit(3);
            assert_eq!(g.get_state(), 1, "it loads");
            shared.borrow_mut().loaded(saved);
            assert_eq!((g.get_state(), c.window.get_screen()), (state, 3));
        }
    }

    #[test]
    fn a_past_session_is_added_and_taken_back() {
        i_slint_backend_testing::init_no_event_loop();
        let c = Controller::new(Outside::default()).expect("a window");
        let g = c.window.global::<Stats>();
        c.shared().borrow_mut().data = Data::Ready;
        c.shared().borrow().show_stats();
        assert_eq!(g.get_state(), 3, "nothing yet");
        g.invoke_new_past();
        assert_eq!((g.get_state(), g.get_detail()), (0, 3));
        // Just after midnight, a session that ends now began the day before.
        let Detail::Past(Past { day: offered, .. }) = c.shared().borrow().stats.detail else {
            panic!("no form");
        };
        g.invoke_step_past_day(-40);
        g.invoke_enter_past_start("18:30".into());
        g.invoke_enter_past_start("soon".into());
        g.invoke_step_past_start(1);
        g.invoke_step_past_minutes(3);
        assert_eq!(
            (g.get_past_start(), g.get_past_minutes(), g.get_past_ends()),
            ("18:35".into(), "45".into(), "Ends 19:20".into())
        );
        g.invoke_add_past();
        let shared = c.shared();
        let record = shared.borrow().records[0].clone();
        assert!(record.by_hand && record.over);
        assert_eq!(
            (record.day, record.minute, record.focus()),
            (offered - 40, 1115, 2700.0)
        );
        // The stats go back to the days that show it.
        let day = g.get_days().row_data(0).expect("a day");
        let row = day.rows.row_data(0).expect("a session");
        assert_eq!(row.about, "18:35, 45 min, added manually");
        g.invoke_step_past_day(-1);
        shared.borrow_mut().act();
        assert!(shared.borrow().records.is_empty());
    }

    #[test]
    fn a_goal_reads_as_a_sentence() {
        let _window = crate::words::tests::english();
        let mut goal = Goal {
            id: String::new(),
            measure: Measure::Focus,
            amount: 240,
            period: Period::Day,
            category: None,
            weekdays: true,
        };
        assert_eq!(goal_title(&goal), "4 h of focus a day");
        goal.category = Some(Category::Study);
        assert_eq!(goal_title(&goal), "4 h of study a day");
        goal.category = None;
        (goal.measure, goal.amount, goal.period) = (Measure::Sessions, 3, Period::Week);
        assert_eq!(goal_title(&goal), "3 sessions a week");
        (goal.amount, goal.category) = (1, Some(Category::Training));
        assert_eq!(goal_title(&goal), "1 training session a week");
    }
}
