//! Planned routines that come again. Each day gets a planned routine of its own, made from the repeat.

use crate::history::weekday;
use crate::planner::Planned;

/// The days on which a planned routine comes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Days {
    Every,
    Weekdays,
    /// One day of the week, from 0 for Monday.
    Weekly(i32),
}

impl Days {
    pub fn has(self, day: i32) -> bool {
        match self {
            Self::Every => true,
            Self::Weekdays => weekday(day) < 5,
            Self::Weekly(n) => weekday(day) == n,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Repeat {
    pub id: String,
    pub routine: String,
    pub task: Option<String>,
    pub at: f64,
    pub rounds: usize,
    pub days: Days,
    /// The last day that got its planned routine. What you start or remove does not come back on that day.
    pub made: i32,
}

impl Repeat {
    /// Repeats a planned routine on later days.
    pub fn of(plan: &Planned, id: String, days: Days) -> Self {
        Self {
            id,
            routine: plan.routine.clone(),
            task: plan.task.clone(),
            at: plan.at,
            rounds: plan.rounds,
            days,
            made: plan.day,
        }
    }

    /// Takes over what you changed in the detail. The rest can differ, because today has another place.
    pub fn follow(&mut self, before: &Planned, after: &Planned) {
        if before.routine != after.routine {
            self.routine.clone_from(&after.routine);
        }
        if before.task != after.task {
            self.task.clone_from(&after.task);
        }
        if before.at != after.at {
            self.at = after.at;
        }
        if before.rounds != after.rounds {
            self.rounds = after.rounds;
        }
    }

    /// The planned routine of this day, once.
    pub fn make(&mut self, day: i32) -> Option<Planned> {
        // A made day far ahead comes from a clock that was wrong. One day ahead can come from another time zone.
        let is_made = (self.made - 1..=self.made).contains(&day);
        if is_made || !self.days.has(day) {
            return None;
        }
        self.made = day;
        Some(Planned {
            id: format!("{}@{day}", self.id),
            routine: self.routine.clone(),
            task: self.task.clone(),
            repeat: Some(self.id.clone()),
            day,
            at: self.at,
            rounds: self.rounds,
            keeps: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monday, 28 December 2026.
    const MONDAY: i32 = 20_815;

    fn plan() -> Planned {
        Planned {
            id: "p".into(),
            routine: "training".into(),
            task: None,
            repeat: None,
            day: MONDAY,
            at: 1080.0,
            rounds: 4,
            keeps: false,
        }
    }

    fn days(days: Days) -> Vec<i32> {
        let mut repeat = Repeat::of(&plan(), "r".into(), days);
        let made = (MONDAY..MONDAY + 15).filter_map(|day| repeat.make(day));
        made.map(|p| p.day - MONDAY).collect()
    }

    #[test]
    fn a_planned_routine_comes_again_on_its_days() {
        assert_eq!(days(Days::Every), (1..15).collect::<Vec<_>>());
        assert_eq!(days(Days::Weekdays), [1, 2, 3, 4, 7, 8, 9, 10, 11, 14]);
        assert_eq!(days(Days::Weekly(0)), [7, 14]);
        assert_eq!(days(Days::Weekly(6)), [6, 13]);
    }

    #[test]
    fn a_day_gets_it_once() {
        let mut repeat = Repeat::of(&plan(), "r".into(), Days::Every);
        let made = repeat.make(MONDAY + 3).unwrap();
        assert_eq!((made.at, made.rounds), (1080.0, 4));
        assert_eq!(made.repeat.as_deref(), Some("r"));
        assert_eq!(repeat.make(MONDAY + 3), None, "you started or removed it");
        assert_eq!(repeat.make(MONDAY + 2), None, "the clock went back");
        assert!(repeat.make(MONDAY + 30).is_some(), "the clock is wrong");
        assert!(repeat.make(MONDAY + 4).is_some(), "it is right again");
        assert_eq!(repeat.make(MONDAY + 4), None);
    }

    #[test]
    fn the_detail_changes_only_what_you_changed_there() {
        let mut repeat = Repeat::of(&plan(), "r".into(), Days::Every);
        // You moved it with the pointer, for today only.
        let before = Planned {
            at: 1140.0,
            ..plan()
        };
        let after = Planned {
            rounds: 2,
            ..before.clone()
        };
        repeat.follow(&before, &after);
        assert_eq!((repeat.at, repeat.rounds), (1080.0, 2));
    }
}
