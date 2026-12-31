//! For a system without a calendar that the app reads: the meetings come from calendar links.

use super::Permission;
use crate::calendar::ours::{Block, Plan, Shelf};
use crate::calendar::{Entry, Listed, Problem, Source};

/// Whether the app can read a calendar of the system. Linux has none that every desktop shares.
pub const HAS_CALENDAR: bool = false;

#[derive(Default)]
pub struct SystemCalendar;

impl SystemCalendar {
    pub fn permission() -> Permission {
        Permission::Missing
    }

    pub fn ask(&self) {}

    pub fn calendars(&self) -> Vec<Listed> {
        Vec::new()
    }

    pub fn hide(&mut self, _: &[String]) {}
}

impl Source for SystemCalendar {
    fn read(&mut self, _: i64, _: i64, _: &str) -> Result<Vec<Entry>, Problem> {
        Err(Problem::Refused)
    }
}

impl Shelf for SystemCalendar {
    fn marked(&mut self, _: &Plan) -> Result<Vec<(String, Block)>, Problem> {
        Err(Problem::ReadOnly)
    }

    fn put(&mut self, _: &Plan, _: Option<&str>, _: &Block) -> Result<(), Problem> {
        Err(Problem::ReadOnly)
    }

    fn remove(&mut self, _: &str) -> Result<(), Problem> {
        Err(Problem::ReadOnly)
    }
}
