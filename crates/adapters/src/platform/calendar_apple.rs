//! The calendar of macOS and iOS, which also holds the accounts that a person added to the Calendar app.

use super::Permission;
use crate::calendar::ours::{Block, Plan, Shelf, block_of, notes};
use crate::calendar::{Entry, Listed, Problem, Source};
use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{Bool, NSObjectProtocol};
use objc2::sel;
use objc2_event_kit::{
    EKAuthorizationStatus, EKCalendar, EKEntityType, EKEvent, EKEventAvailability, EKEventStatus,
    EKEventStore, EKParticipantStatus, EKSpan,
};
use objc2_foundation::{NSArray, NSDate, NSError, NSString};

/// Whether the app can read a calendar of the system.
pub const HAS_CALENDAR: bool = true;

/// The calendars of a person. Keep it on one thread, because its calls can take long.
pub struct SystemCalendar {
    store: Retained<EKEventStore>,
    hidden: Vec<String>,
}

impl Default for SystemCalendar {
    fn default() -> Self {
        Self {
            // SAFETY: a new store has no rules. It asks for nothing.
            store: unsafe { EKEventStore::new() },
            hidden: Vec::new(),
        }
    }
}

impl SystemCalendar {
    pub fn permission() -> Permission {
        // SAFETY: the type is one that the system knows.
        let status = unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) };
        match status {
            EKAuthorizationStatus::FullAccess => Permission::Allowed,
            EKAuthorizationStatus::NotDetermined => Permission::NotAsked,
            _ => Permission::Refused,
        }
    }

    /// Asks the person, and waits for the answer.
    pub fn ask(&self) {
        let (done, wait) = std::sync::mpsc::channel();
        let block = RcBlock::new(move |_: Bool, _: *mut NSError| {
            let _ = done.send(());
        });
        // SAFETY: the block takes what the system passes, and lives until the system called it.
        unsafe {
            if self
                .store
                .respondsToSelector(sel!(requestFullAccessToEventsWithCompletion:))
            {
                self.store
                    .requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&block));
            } else {
                #[allow(deprecated)] // The new call needs macOS 14, and the app runs on 11.
                self.store.requestAccessToEntityType_completion(
                    EKEntityType::Event,
                    RcBlock::as_ptr(&block),
                );
            }
        }
        let _ = wait.recv();
    }

    fn all(&self) -> Vec<Retained<EKCalendar>> {
        // SAFETY: the store is alive, and the type is one that the system knows.
        unsafe { self.store.calendarsForEntityType(EKEntityType::Event) }.to_vec()
    }

    /// The names of the calendars, for the settings.
    pub fn calendars(&self) -> Vec<Listed> {
        let mut all: Vec<_> = self
            .all()
            .iter()
            .map(|calendar| Listed {
                id: id(calendar),
                // SAFETY: reads a property of an object that is alive.
                name: unsafe { calendar.title() }.to_string(),
                // SAFETY: the same.
                writable: unsafe { calendar.allowsContentModifications() },
            })
            .collect();
        all.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        all
    }

    fn events(
        &self,
        calendars: &[Retained<EKCalendar>],
        from: i64,
        to: i64,
    ) -> Retained<NSArray<EKEvent>> {
        let calendars = NSArray::from_retained_slice(calendars);
        // SAFETY: the predicate comes from this store, which its search needs.
        unsafe {
            let range = self
                .store
                .predicateForEventsWithStartDate_endDate_calendars(
                    &date(from),
                    &date(to),
                    Some(&calendars),
                );
            self.store.eventsMatchingPredicate(&range)
        }
    }

    /// The calendar for the planned routines, when it still takes events.
    fn writable(&self, id: &str) -> Result<Retained<EKCalendar>, Problem> {
        // SAFETY: the store is alive.
        let calendar = unsafe { self.store.calendarWithIdentifier(&NSString::from_str(id)) };
        calendar
            // SAFETY: reads a property of an object that is alive.
            .filter(|calendar| unsafe { calendar.allowsContentModifications() })
            .ok_or(Problem::ReadOnly)
    }

    fn event(&self, id: &str) -> Result<Retained<EKEvent>, Problem> {
        // SAFETY: the store is alive.
        let event = unsafe { self.store.eventWithIdentifier(&NSString::from_str(id)) };
        event.ok_or(Problem::ReadOnly)
    }

    /// Leaves these calendars out.
    pub fn hide(&mut self, hidden: &[String]) {
        self.hidden = hidden.to_vec();
    }
}

fn date(at: i64) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970(at as f64)
}

/// The ID of the block that the app wrote into this event.
fn block_id(event: &EKEvent, mark: &str) -> Option<String> {
    // SAFETY: reads a property of an object that is alive.
    let notes = unsafe { event.notes() }?.to_string();
    block_of(&notes, mark).map(Into::into)
}

fn id(calendar: &EKCalendar) -> String {
    // SAFETY: reads a property of an object that is alive.
    unsafe { calendar.calendarIdentifier() }.to_string()
}

/// Whether the event takes time of the person.
fn takes_time(event: &EKEvent) -> bool {
    // SAFETY: reads properties of objects that are alive.
    unsafe {
        let guests = event.attendees();
        let declined = guests.iter().flatten().any(|guest| {
            guest.isCurrentUser() && guest.participantStatus() == EKParticipantStatus::Declined
        });
        !event.isAllDay()
            && !declined
            && event.status() != EKEventStatus::Canceled
            && event.availability() != EKEventAvailability::Free
    }
}

fn entry(event: &EKEvent) -> Entry {
    let seconds = |date: &NSDate| date.timeIntervalSince1970().round() as i64;
    // SAFETY: reads properties of an object that is alive.
    unsafe {
        let from = seconds(&event.startDate());
        // A meeting that repeats is known by the time that it had at first.
        let first = event.occurrenceDate().map_or(from, |date| seconds(&date));
        let item = event.calendarItemIdentifier();
        let repeats = event.hasRecurrenceRules() || event.isDetached();
        Entry {
            id: if repeats {
                format!("{item}@{first}")
            } else {
                item.to_string()
            },
            name: event.title().to_string(),
            from,
            to: seconds(&event.endDate()),
        }
    }
}

impl Source for SystemCalendar {
    fn read(&mut self, from: i64, to: i64, mark: &str) -> Result<Vec<Entry>, Problem> {
        // This thread has no pool of its own, so each read clears what it made.
        autoreleasepool(|_| {
            // SAFETY: the store is alive, and nothing keeps an object of an earlier read.
            unsafe { self.store.reset() };
            let mut shown = self.all();
            shown.retain(|calendar| !self.hidden.contains(&id(calendar)));
            if shown.is_empty() {
                return Ok(Vec::new());
            }
            let events = self.events(&shown, from, to);
            let events = events.iter().filter(|event| takes_time(event));
            let events = events.filter(|event| block_id(event, mark).is_none());
            Ok(events.map(|event| entry(&event)).collect())
        })
    }
}

fn refused(_: Retained<NSError>) -> Problem {
    Problem::ReadOnly
}

impl Shelf for SystemCalendar {
    fn marked(&mut self, plan: &Plan) -> Result<Vec<(String, Block)>, Problem> {
        autoreleasepool(|_| {
            // SAFETY: the store is alive, and nothing keeps an object of an earlier read.
            unsafe { self.store.reset() };
            let calendar = self.writable(&plan.calendar)?;
            let events = self.events(&[calendar], plan.from, plan.to);
            let marked = events.iter().filter_map(|event| {
                let entry = entry(&event);
                let block = Block {
                    id: block_id(&event, &plan.mark)?,
                    name: entry.name,
                    from: entry.from,
                    to: entry.to,
                };
                // SAFETY: reads a property of an object that is alive.
                Some((unsafe { event.eventIdentifier() }?.to_string(), block))
            });
            Ok(marked.collect())
        })
    }

    fn put(&mut self, plan: &Plan, event: Option<&str>, block: &Block) -> Result<(), Problem> {
        autoreleasepool(|_| {
            let calendar = self.writable(&plan.calendar)?;
            let event = match event {
                Some(id) => self.event(id)?,
                // SAFETY: the store is alive.
                None => unsafe { EKEvent::eventWithEventStore(&self.store) },
            };
            // SAFETY: the event and the calendar come from this store.
            unsafe {
                event.setCalendar(Some(&calendar));
                event.setTitle(Some(&NSString::from_str(&block.name)));
                event.setStartDate(Some(&date(block.from)));
                event.setEndDate(Some(&date(block.to)));
                event.setNotes(Some(&NSString::from_str(&notes(&plan.mark, &block.id))));
                self.store.saveEvent_span_error(&event, EKSpan::ThisEvent)
            }
            .map_err(refused)
        })
    }

    fn remove(&mut self, event: &str) -> Result<(), Problem> {
        autoreleasepool(|_| {
            let event = self.event(event)?;
            // SAFETY: the event comes from this store.
            unsafe { self.store.removeEvent_span_error(&event, EKSpan::ThisEvent) }.map_err(refused)
        })
    }
}
