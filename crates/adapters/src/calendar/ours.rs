//! The planned routines in a calendar of the person. Each event carries a mark in its notes, so the app
//! changes and removes only what it wrote, and never takes it for a meeting.

use super::Problem;
use crate::phrases::phrases;

/// A planned routine as others see it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Block {
    pub id: String,
    pub name: String,
    pub from: i64,
    pub to: i64,
}

/// What a calendar holds from now on, until the end of the day.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    /// The ID of the calendar.
    pub calendar: String,
    /// The ID of this copy of the app. Another computer with the same calendar has another one.
    pub mark: String,
    pub from: i64,
    pub to: i64,
    pub blocks: Vec<Block>,
}

/// A calendar that takes events. A test has one in memory.
pub trait Shelf {
    /// The events between two times whose notes have the mark, each with its own ID and its notes.
    fn marked(&mut self, plan: &Plan) -> Result<Vec<(String, Block)>, Problem>;
    /// Writes a block, as a new event or over the one with this ID.
    fn put(&mut self, plan: &Plan, event: Option<&str>, block: &Block) -> Result<(), Problem>;
    fn remove(&mut self, event: &str) -> Result<(), Problem>;
}

fn sign(mark: &str) -> String {
    format!("midmari:{mark}/")
}

pub fn notes(mark: &str, id: &str) -> String {
    format!("{}\n{}{id}", phrases().planned, sign(mark))
}

/// The ID of the block that these notes belong to. None for the event of somebody else.
pub fn block_of<'a>(notes: &'a str, mark: &str) -> Option<&'a str> {
    let (_, rest) = notes.split_once(&sign(mark))?;
    rest.split_whitespace().next()
}

/// Makes the calendar hold the blocks of the plan. What is over stays as it was.
pub fn write(shelf: &mut impl Shelf, plan: &Plan, now: i64) -> Result<(), Problem> {
    let mut missing: Vec<_> = plan.blocks.iter().filter(|b| b.to > now).collect();
    for (event, old) in shelf.marked(plan)? {
        let place = missing.iter().position(|b| b.id == old.id);
        match place.map(|k| missing.remove(k)) {
            Some(block) if *block == old => {}
            Some(block) => shelf.put(plan, Some(&event), block)?,
            None if old.to <= now => {}
            None => match plan.blocks.iter().find(|b| b.id == old.id) {
                // The session ended before its planned end.
                Some(block) if block.from < block.to => shelf.put(plan, Some(&event), block)?,
                _ => shelf.remove(&event)?,
            },
        }
    }
    for block in missing {
        shelf.put(plan, None, block)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Memory {
        events: Vec<(String, Block, String)>,
        writes: usize,
    }

    impl Shelf for Memory {
        fn marked(&mut self, plan: &Plan) -> Result<Vec<(String, Block)>, Problem> {
            let mine = self.events.iter().filter_map(|(event, block, notes)| {
                let id = block_of(notes, &plan.mark)?.into();
                Some((
                    event.clone(),
                    Block {
                        id,
                        ..block.clone()
                    },
                ))
            });
            Ok(mine.collect())
        }

        fn put(&mut self, plan: &Plan, event: Option<&str>, block: &Block) -> Result<(), Problem> {
            self.writes += 1;
            let id = event.map_or(format!("e{}", self.writes), Into::into);
            self.events.retain(|(e, ..)| *e != id);
            let notes = notes(&plan.mark, &block.id);
            self.events.push((id, block.clone(), notes));
            Ok(())
        }

        fn remove(&mut self, event: &str) -> Result<(), Problem> {
            self.writes += 1;
            self.events.retain(|(e, ..)| e != event);
            Ok(())
        }
    }

    fn block(id: &str, from: i64, to: i64) -> Block {
        Block {
            id: id.into(),
            name: "Pomodoro".into(),
            from,
            to,
        }
    }

    fn plan(blocks: &[Block]) -> Plan {
        Plan {
            calendar: "work".into(),
            mark: "me".into(),
            from: 0,
            to: 1000,
            blocks: blocks.into(),
        }
    }

    fn times(shelf: &Memory) -> Vec<(i64, i64)> {
        let mut times: Vec<_> = shelf
            .events
            .iter()
            .map(|(_, b, _)| (b.from, b.to))
            .collect();
        times.sort_unstable();
        times
    }

    #[test]
    fn the_calendar_follows_the_plan() {
        let mut shelf = Memory::default();
        let (a, b) = (block("a", 100, 200), block("b@20816", 300, 400));
        write(&mut shelf, &plan(&[a.clone(), b.clone()]), 0).unwrap();
        assert_eq!(times(&shelf), [(100, 200), (300, 400)]);
        // The same plan again writes nothing.
        write(&mut shelf, &plan(&[a.clone(), b]), 0).unwrap();
        assert_eq!(shelf.writes, 2);
        let moved = block("a", 120, 220);
        write(&mut shelf, &plan(&[moved]), 0).unwrap();
        assert_eq!(times(&shelf), [(120, 220)]);
        write(&mut shelf, &plan(&[]), 0).unwrap();
        assert_eq!(times(&shelf), []);
    }

    #[test]
    fn events_of_others_stay() {
        let mut shelf = Memory::default();
        let other = |notes: String| ("x".to_string(), block("x", 100, 200), notes);
        shelf.events.push(other(String::new()));
        shelf
            .events
            .push(other("Ask about midmari: is it good?".into()));
        shelf.events.push(other(notes("another computer", "a")));
        write(&mut shelf, &plan(&[]), 0).unwrap();
        assert_eq!((shelf.events.len(), shelf.writes), (3, 0));
    }

    #[test]
    fn what_is_over_stays_and_a_session_that_stopped_ends_there() {
        let mut shelf = Memory::default();
        let all = [block("a", 100, 200), block("b", 200, 400)];
        write(&mut shelf, &plan(&all), 0).unwrap();
        // The first one is over. The session of the second one stopped after 50.
        write(&mut shelf, &plan(&[block("b", 200, 250)]), 250).unwrap();
        assert_eq!(times(&shelf), [(100, 200), (200, 250)]);
        write(&mut shelf, &plan(&[]), 300).unwrap();
        assert_eq!(times(&shelf), [(100, 200), (200, 250)]);
        // A block that is over does not come late.
        write(&mut shelf, &plan(&[block("c", 100, 150)]), 300).unwrap();
        assert_eq!(shelf.events.len(), 2);
    }

    #[test]
    fn a_calendar_that_fails_says_so() {
        struct Closed;
        impl Shelf for Closed {
            fn marked(&mut self, _: &Plan) -> Result<Vec<(String, Block)>, Problem> {
                Ok(Vec::new())
            }
            fn put(&mut self, _: &Plan, _: Option<&str>, _: &Block) -> Result<(), Problem> {
                Err(Problem::ReadOnly)
            }
            fn remove(&mut self, _: &str) -> Result<(), Problem> {
                Err(Problem::ReadOnly)
            }
        }
        let wanted = plan(&[block("a", 100, 200)]);
        assert_eq!(write(&mut Closed, &wanted, 0), Err(Problem::ReadOnly));
    }
}
