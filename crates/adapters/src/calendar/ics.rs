//! The meetings in the text of a calendar link (ICS).
//!
//! `calcard` reads the text and repeats the events. It gets one event at a time, with its changes: then
//! an event without an end cannot use up the limit of the others, and a change finds its event also when
//! the numbers of their versions differ.

use super::Entry;
use super::ours::block_of;
use calcard::common::PartialDateTime;
use calcard::common::timezone::Tz;
use calcard::icalendar::{
    ICalendar, ICalendarComponent, ICalendarParameterName, ICalendarProperty as Property,
    ICalendarStatus, ICalendarTransparency, ICalendarValue as Value,
};
use calcard::{Entry as Parsed, Parser};
use std::collections::BTreeMap;
use std::str::FromStr;

/// The most repeats of one event. A meeting on every day reaches it after 270 years.
const REPEATS: usize = 100_000;
const DAY: i64 = 86_400;

/// Reads the text of a link. Nothing when it is not a calendar.
pub fn parse(text: &str) -> Option<ICalendar> {
    match Parser::new(text).entry() {
        Parsed::ICalendar(calendar) => Some(calendar),
        _ => None,
    }
}

/// The name that the calendar gives itself.
pub fn name(calendar: &ICalendar) -> Option<String> {
    let entries = calendar.components.iter().flat_map(|c| &c.entries);
    let mut names = entries.filter(|e| match &e.name {
        Property::Name => true,
        Property::Other(name) => name.eq_ignore_ascii_case("X-WR-CALNAME"),
        _ => false,
    });
    let name = names.find_map(|e| e.values.first()?.as_text())?.trim();
    (!name.is_empty()).then(|| name.chars().take(40).collect())
}

fn date<'a>(component: &'a ICalendarComponent, name: &Property) -> Option<&'a PartialDateTime> {
    let value = component.property(name)?.values.first()?;
    value.as_partial_date_time()
}

/// The time of a property, in seconds since 1970.
fn seconds(
    component: &ICalendarComponent,
    name: &Property,
    zone: impl Fn(Option<&str>) -> Tz,
) -> Option<i64> {
    let zone = zone(component.property(name)?.tz_id());
    let at = date(component, name)?.to_date_time_with_tz(zone)?;
    Some(at.timestamp())
}

/// Whether the event takes time of the person: it has a time of the day, and nobody called it off.
fn takes_time(component: &ICalendarComponent) -> bool {
    component.component_type.is_event()
        && date(component, &Property::Dtstart).is_some_and(PartialDateTime::has_time)
        && (component.has_property(&Property::Dtend) || component.has_property(&Property::Duration))
        && component.status() != Some(&ICalendarStatus::Cancelled)
        && component.transparency() != Some(&ICalendarTransparency::Transparent)
}

/// The meetings between two times, in seconds since 1970. `here` is the time zone of the computer,
/// and `mark` the one of the events that the app wrote itself.
pub fn meetings(calendar: &ICalendar, from: i64, to: i64, here: &str, mark: &str) -> Vec<Entry> {
    let here = Tz::from_str(here).unwrap_or(Tz::UTC);
    let zones: Vec<_> = calendar.timezones().cloned().collect();
    let resolver = calendar.build_tz_resolver().with_default(here);
    let mut events: BTreeMap<&str, Vec<&ICalendarComponent>> = BTreeMap::new();
    for component in &calendar.components {
        if component.component_type.is_event() {
            let id = component.uid().unwrap_or_default();
            events.entry(id).or_default().push(component);
        }
    }
    let mut found = Vec::new();
    for (id, parts) in events {
        let near = |part: &&ICalendarComponent| {
            let at = |name| seconds(part, name, |zone| resolver.resolve_or_default(zone));
            part.is_recurrent()
                || (at(&Property::Dtstart).is_some_and(|start| start < to)
                    && at(&Property::Dtend).is_none_or(|end| end > from))
        };
        if !parts.iter().any(near) {
            continue;
        }
        // A repeat of an event in UTC stays in UTC. `calcard` takes the default zone for it.
        let first = parts.iter().find(|p| !p.is_recurrence_override());
        let start = first.and_then(|p| date(p, &Property::Dtstart));
        let default = if start.is_some_and(PartialDateTime::has_zone) {
            Tz::UTC
        } else {
            here
        };
        let mut one = ICalendar {
            components: zones.clone(),
        };
        for part in parts {
            let mut part = part.clone();
            let zone = part.property(&Property::Dtstart).and_then(|p| p.tz_id());
            let zone = match zone {
                Some(zone) => resolver.resolve_or_default(Some(zone)),
                None => default,
            };
            part.entries.retain(|e| e.name != Property::Sequence);
            if let Some(entry) = part.property_mut(&Property::Rrule) {
                for value in &mut entry.values {
                    if let Value::RecurrenceRule(rule) = value {
                        rule.until = until(rule.until.as_ref(), zone, to + DAY);
                    }
                }
            }
            one.components.push(part);
        }
        let resolver = one.build_tz_resolver().with_default(default);
        for event in one.expand_dates(default, REPEATS).events {
            let (start, end) = event.timestamps();
            let Some(part) = one.component_by_id(event.comp_id) else {
                continue;
            };
            let notes = part.property(&Property::Description);
            let notes = notes.and_then(|e| e.values.first()?.as_text());
            if notes.is_some_and(|notes| block_of(notes, mark).is_some()) {
                continue;
            }
            if !takes_time(part) || start >= to || end <= from || end <= start {
                continue;
            }
            // A meeting that repeats is known by the time that it had at first.
            let one_change = part
                .property(&Property::RecurrenceId)
                .is_some_and(|e| !e.has_parameter(&ICalendarParameterName::Range));
            let first = if one_change {
                let zone = |zone: Option<&str>| resolver.resolve_or_default(zone);
                seconds(part, &Property::RecurrenceId, zone).unwrap_or(start)
            } else {
                start
            };
            let title = part.property(&Property::Summary);
            let title = title.and_then(|e| e.values.first()?.as_text());
            let title = title.map(str::trim).filter(|t| !t.is_empty());
            found.push(Entry {
                id: if part.is_recurrent_or_override() {
                    format!("{id}@{first}")
                } else {
                    id.into()
                },
                name: title.unwrap_or_default().into(),
                from: start,
                to: end,
            });
        }
    }
    found.sort_by(|a, b| (a.from, &a.id).cmp(&(b.from, &b.id)));
    found
}

/// The last repeat that matters, on the clock of the event, which is how `calcard` compares it.
fn until(own: Option<&PartialDateTime>, zone: Tz, last: i64) -> Option<PartialDateTime> {
    let last = on_clock(last, zone)?;
    let Some(own) = own else { return Some(last) };
    let mut own = own.clone();
    if !own.has_time() {
        // A day without a time includes all of it.
        (own.hour, own.minute, own.second) = (Some(23), Some(59), Some(59));
    } else if own.has_zone()
        && let Some(at) = own.to_date_time_with_tz(zone)
    {
        own = on_clock(at.timestamp(), zone)?;
    }
    let order = |t: &PartialDateTime| (t.year, t.month, t.day, t.hour, t.minute, t.second);
    Some(if order(&own) < order(&last) {
        own
    } else {
        last
    })
}

/// A time on the clock of a zone.
fn on_clock(at: i64, zone: Tz) -> Option<PartialDateTime> {
    let utc = PartialDateTime::from_utc_timestamp(at).to_date_time_with_tz(Tz::UTC)?;
    let there = utc.with_timezone(&zone).naive_local().and_utc();
    Some(PartialDateTime::from_naive_timestamp(there.timestamp()))
}
