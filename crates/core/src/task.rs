//! A thing that you want to get done, and the time that it got so far.

use crate::history::Record;
use crate::routine::Category;

#[derive(Clone, PartialEq, Debug)]
pub struct Task {
    pub id: String,
    pub name: String,
    pub category: Category,
    /// The ID of the routine that you do it with. Without one, the app never offers the task.
    pub routine: Option<String>,
    /// The planned time in minutes. Zero stands for no plan.
    pub minutes: u32,
    /// The day on which it is due, in days since 1970-01-01.
    pub due: Option<i32>,
    pub done: bool,
}

/// The order in which tasks need the user: the nearest day comes first, and tasks without one keep their order at the end.
pub fn by_due<'a>(tasks: impl IntoIterator<Item = &'a Task>) -> Vec<&'a Task> {
    let mut all: Vec<_> = tasks.into_iter().collect();
    all.sort_by_key(|t| t.due.unwrap_or(i32::MAX));
    all
}

impl Task {
    const MOST: u32 = 6000;

    pub fn plan_minutes(&mut self, minutes: u32) {
        self.minutes = minutes.min(Self::MOST);
    }

    /// Moves the day by some days. A task without one starts at today, and a day before today takes the date away.
    pub fn step_due(&mut self, days: i32, today: i32) {
        let next = match self.due {
            Some(day) => day.saturating_add(days),
            None => today + days - 1,
        };
        self.due = if days > 0 {
            Some(next.max(today))
        } else {
            Some(next).filter(|day| *day >= today)
        };
    }

    /// Whether its day is over and the task is not done.
    pub fn is_late(&self, today: i32) -> bool {
        !self.done && self.due.is_some_and(|day| day < today)
    }

    /// The seconds in focus that the sessions of the history gave it.
    pub fn spent(&self, records: &[Record]) -> f64 {
        let belongs = |r: &&Record| r.task.as_ref().is_some_and(|t| t.id == self.id);
        records
            .iter()
            .filter(belongs)
            .map(Record::focus)
            .sum::<f64>()
            + 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::ForTask;
    use crate::routine::presets;
    use crate::session::Session;

    #[test]
    fn a_task_counts_the_focus_of_its_own_sessions() {
        let mut task = Task {
            id: "t1".into(),
            name: "Report".into(),
            category: Category::Work,
            routine: None,
            minutes: 0,
            due: None,
            done: false,
        };
        let record = |id: Option<&str>| {
            let mut s = Session::new(presets().remove(0));
            s.toggle();
            s.advance(130.0);
            let mut r = Record {
                id: "r".into(),
                routine: String::new(),
                name: String::new(),
                category: Category::Work,
                task: id.map(|id| ForTask {
                    id: id.into(),
                    name: "An old name".into(),
                }),
                started: 0,
                day: 0,
                minute: 0,
                steps: vec![],
                index: 0,
                left: 0.0,
                over: true,
                note: String::new(),
                by_hand: false,
            };
            r.follow(&s);
            r
        };
        let one = record(Some("t1")).focus();
        assert!(one > 0.0);
        let all = [
            record(Some("t1")),
            record(Some("t2")),
            record(None),
            record(Some("t1")),
        ];
        assert_eq!(task.spent(&all), 2.0 * one);
        assert_eq!(task.spent(&[]), 0.0);
        task.plan_minutes(9999);
        assert_eq!(task.minutes, 6000);
    }

    fn due(id: &str, day: Option<i32>) -> Task {
        Task {
            id: id.into(),
            name: String::new(),
            category: Category::Work,
            routine: None,
            minutes: 0,
            due: day,
            done: false,
        }
    }

    #[test]
    fn a_day_steps_from_today_and_ends_without_a_date() {
        let mut task = due("a", None);
        let mut step = |days| {
            task.step_due(days, 100);
            task.due
        };
        assert_eq!(step(-1), None);
        assert_eq!([step(1), step(1)], [Some(100), Some(101)]);
        assert_eq!([step(-1), step(-1)], [Some(100), None]);
        let mut old = due("b", Some(90));
        assert!(old.is_late(100) && !old.is_late(90));
        old.step_due(1, 100);
        assert_eq!(old.due, Some(100), "a late task moves to today");
        old.due = Some(90);
        old.done = true;
        assert!(!old.is_late(100), "a task that is done is never late");
    }

    #[test]
    fn the_nearest_day_comes_first() {
        let tasks = [
            due("a", None),
            due("b", Some(9)),
            due("c", Some(3)),
            due("d", None),
            due("e", Some(3)),
        ];
        let order: Vec<_> = by_due(&tasks).into_iter().map(|t| t.id.as_str()).collect();
        assert_eq!(order, ["c", "e", "b", "a", "d"]);
    }
}
