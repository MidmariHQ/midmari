//! A calendar link: an address that gives a calendar as text (ICS).

use super::{Entry, Problem, Source, ics};
use crate::web;
use calcard::icalendar::ICalendar;

/// A big company calendar is a few megabytes. More than this is no calendar.
const LARGEST: u64 = 20 * 1024 * 1024;

/// The address behind a text that a person pasted. Only a safe connection keeps it private.
pub fn tidy(text: &str) -> Option<String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://")?;
    let known = ["https", "webcal", "webcals"];
    let good = known.iter().any(|s| scheme.eq_ignore_ascii_case(s))
        && rest
            .split('/')
            .next()
            .is_some_and(|host| host.contains('.'))
        && !rest.contains(char::is_whitespace);
    good.then(|| format!("https://{rest}"))
}

pub struct Link(pub String);

impl Link {
    fn get(&self) -> Result<ICalendar, Problem> {
        let mut answer = web::agent(5)
            .get(&self.0)
            .call()
            .map_err(|_| Problem::Offline)?;
        if answer.status().is_server_error() {
            return Err(Problem::Offline);
        }
        if !answer.status().is_success() {
            return Err(Problem::NoCalendar);
        }
        let body = answer.body_mut().with_config().limit(LARGEST);
        let bytes = body.read_to_vec().map_err(|_| Problem::Offline)?;
        ics::parse(&String::from_utf8_lossy(&bytes)).ok_or(Problem::NoCalendar)
    }

    /// The name of the calendar, or of the place that it comes from.
    pub fn name(&self) -> Result<String, Problem> {
        let host = self.0.split('/').nth(2).unwrap_or_default();
        Ok(ics::name(&self.get()?).unwrap_or_else(|| host.into()))
    }
}

impl Source for Link {
    fn read(&mut self, from: i64, to: i64, mark: &str) -> Result<Vec<Entry>, Problem> {
        let zone = crate::platform::zone();
        let here = zone.iana_name().unwrap_or("UTC");
        Ok(ics::meetings(&self.get()?, from, to, here, mark))
    }
}
