//! The meetings of a person, from the calendar of the system and from calendar links, and the planned
//! routines that go into a calendar. One thread does it, so the screen never waits. A name of a meeting never goes into a log.

mod ics;
mod link;
pub mod ours;

use crate::platform::{Permission, SystemCalendar};
use crate::secrets::Secret;
use link::Link;
pub use link::tidy;
use ours::Plan;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};

/// A meeting as its calendar has it, in seconds since 1970.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// It stays the same when the meeting moves.
    pub id: String,
    pub name: String,
    pub from: i64,
    pub to: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    /// The person did not allow it yet, or said no.
    NotAsked,
    Refused,
    /// No answer.
    Offline,
    /// The address gives something else, such as a page to log in.
    NoCalendar,
    /// The secret store does not give or take the address.
    NoStore,
    /// The calendar is gone, or takes no events.
    ReadOnly,
}

/// A place that has meetings.
pub trait Source {
    /// The meetings between two times, without those that this copy of the app wrote.
    fn read(&mut self, from: i64, to: i64, mark: &str) -> Result<Vec<Entry>, Problem>;
}

/// What to read.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub from: i64,
    pub to: i64,
    /// The calendars of the system that a person switched off. Without a list, the system is not asked.
    pub system: Option<Vec<String>>,
    /// The IDs of the links.
    pub links: Vec<String>,
    /// The mark of the events that the app wrote.
    pub mark: String,
}

/// A calendar of the system.
#[derive(Clone, PartialEq, Debug)]
pub struct Listed {
    pub id: String,
    pub name: String,
    /// The app can write events into it.
    pub writable: bool,
}

pub enum News {
    System(Result<(Vec<Listed>, Vec<Entry>), Problem>),
    Link(String, Result<Vec<Entry>, Problem>),
    /// The ID and the name of a new link.
    Added(Result<(String, String), Problem>),
    /// The address of the link with this ID is gone, or the secret store keeps it.
    Forgot(String, Result<(), Problem>),
    /// The planned routines are in the calendar.
    Wrote(Result<(), Problem>),
}

enum Order {
    Look(Look),
    Ask,
    Add(String),
    Forget(String),
    Write(Plan),
}

/// The thread that reads. It ends when this is dropped.
pub struct Calendars(Sender<Order>);

impl Calendars {
    /// `links` holds the addresses. An address can open a private calendar, so it is a secret.
    /// `tell` runs on the thread that reads.
    pub fn start(
        links: impl Secret + 'static,
        tell: impl Fn(News) + Send + Sync + 'static,
    ) -> Self {
        let (orders, inbox) = channel();
        std::thread::spawn(move || {
            let mut worker = Worker {
                secret: links,
                links: None,
                system: None,
            };
            worker.run(&inbox, &tell);
        });
        Self(orders)
    }

    pub fn look(&self, look: Look) {
        let _ = self.0.send(Order::Look(look));
    }

    /// Asks the person for the calendar of the system. The next look has the answer.
    pub fn ask(&self) {
        let _ = self.0.send(Order::Ask);
    }

    /// Reads a new link, and keeps it when it is a calendar.
    pub fn add(&self, address: String) {
        let _ = self.0.send(Order::Add(address));
    }

    /// Makes a calendar hold the planned routines of today.
    pub fn write(&self, plan: Plan) {
        let _ = self.0.send(Order::Write(plan));
    }

    pub fn forget(&self, id: String) {
        let _ = self.0.send(Order::Forget(id));
    }
}

struct Worker<S> {
    secret: S,
    links: Option<BTreeMap<String, String>>,
    system: Option<SystemCalendar>,
}

impl<S: Secret> Worker<S> {
    fn run(&mut self, inbox: &Receiver<Order>, tell: &dyn Fn(News)) {
        while let Ok(order) = inbox.recv() {
            match order {
                Order::Look(look) => self.look(&look, tell),
                Order::Ask => {
                    self.system().ask();
                }
                Order::Add(address) => tell(News::Added(self.add(address))),
                Order::Write(plan) => tell(News::Wrote(self.write(&plan))),
                Order::Forget(id) => {
                    let gone = self.forget(&id);
                    tell(News::Forgot(id, gone));
                }
            }
        }
    }

    fn system(&mut self) -> &mut SystemCalendar {
        self.system.get_or_insert_with(SystemCalendar::default)
    }

    fn write(&mut self, plan: &Plan) -> Result<(), Problem> {
        if SystemCalendar::permission() != Permission::Allowed {
            return Err(Problem::Refused);
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let now = now.map_or(0, |d| d.as_secs() as i64);
        ours::write(self.system(), plan, now)
    }

    fn look(&mut self, look: &Look, tell: &dyn Fn(News)) {
        if let Some(hidden) = &look.system {
            tell(News::System(match SystemCalendar::permission() {
                Permission::Allowed => {
                    let system = self.system();
                    system.hide(hidden);
                    let found = system.read(look.from, look.to, &look.mark);
                    found.map(|entries| (system.calendars(), entries))
                }
                Permission::NotAsked => Err(Problem::NotAsked),
                Permission::Refused | Permission::Missing => Err(Problem::Refused),
            }));
        }
        for id in &look.links {
            let address = self.links().map(|links| links.get(id).cloned());
            let found = match address {
                Ok(Some(address)) => Link(address).read(look.from, look.to, &look.mark),
                Ok(None) | Err(_) => Err(Problem::NoStore),
            };
            tell(News::Link(id.clone(), found));
        }
    }

    fn links(&mut self) -> Result<&mut BTreeMap<String, String>, Problem> {
        if self.links.is_none() {
            let text = self.secret.read().map_err(|e| {
                eprintln!("The secret store does not answer: {e}");
                Problem::NoStore
            })?;
            let saved = text.map(|text| serde_json::from_str(&text).unwrap_or_default());
            self.links = Some(saved.unwrap_or_default());
        }
        self.links.as_mut().ok_or(Problem::NoStore)
    }

    fn add(&mut self, address: String) -> Result<(String, String), Problem> {
        let name = Link(address.clone()).name()?;
        let id = crate::storage::new_id();
        self.links()?.insert(id.clone(), address);
        self.save()?;
        Ok((id, name))
    }

    fn forget(&mut self, id: &str) -> Result<(), Problem> {
        self.links()?.remove(id);
        self.save()
    }

    fn save(&mut self) -> Result<(), Problem> {
        let text = serde_json::to_string(self.links()?).map_err(|_| Problem::NoStore)?;
        self.secret.write(&text).map_err(|e| {
            eprintln!("The secret store does not take a calendar link: {e}");
            // The next read shows what the store really has.
            self.links = None;
            Problem::NoStore
        })
    }
}

#[cfg(test)]
mod tests;
