//! The list of treadmills: its pages in the settings, and the search for more. The rules are in `core`.

use crate::chooser::{self, Act};
use crate::connect::on;
use crate::controller::{App, Handle, News, Shared};
use crate::words::{self, decimal, tr};
use crate::{MillBook, MillCard, TimerWindow, view_model as view};
use midmari_adapters::platform;
use midmari_adapters::treadmill::{Device, News as MillNews, Treadmill};
use midmari_core::belt::Reason;
use midmari_core::treadmills::Treadmill as Saved;
use slint::{ComponentHandle, SharedString};

/// The search for treadmills, and the one that is open in the settings.
#[derive(Default)]
pub(crate) struct Search {
    worker: Option<Treadmill>,
    runs: bool,
    /// Counts the searches, so a word from an old one is not taken for a new one.
    turn: u32,
    /// Those that answered, also the saved ones.
    found: Vec<Device>,
    /// The search came to its end.
    over: bool,
    failed: Option<Reason>,
    /// The ID of the treadmill on its own page.
    open: Option<String>,
}

/// Why there is no connection, in a few words.
pub(crate) fn why(reason: Reason) -> SharedString {
    match reason {
        Reason::NotFound => {
            tr!("Not found. Turn it on, stay close to it, and close Midmari on any other phone.")
        }
        Reason::InUse => tr!("Another app is using it. Close your treadmill's app on your phone."),
        Reason::NotAsked => tr!("Midmari needs Bluetooth to find your treadmill"),
        Reason::NotAllowed => tr!("Midmari can't use Bluetooth"),
        Reason::Off => tr!("Bluetooth is off"),
        Reason::Failed => tr!("Bluetooth isn't working. Try again."),
        Reason::Lost => tr!("Connection lost"),
    }
}

/// The word on the button that helps with Bluetooth. It is empty when the app cannot help.
pub(crate) fn help(reason: Reason) -> SharedString {
    match reason {
        Reason::NotAsked => tr!("Continue"),
        Reason::NotAllowed => tr!("Open settings"),
        Reason::Off => words::name(platform::TURN_ON_BLUETOOTH.unwrap_or_default()),
        Reason::NotFound | Reason::InUse | Reason::Failed | Reason::Lost => SharedString::new(),
    }
}

/// Does what the button says. The search and the connection go on by themselves when Bluetooth works.
pub(crate) fn give_help(reason: Reason) {
    match reason {
        Reason::NotAsked => platform::ask_for_bluetooth(),
        Reason::NotAllowed => platform::open_bluetooth_settings(),
        Reason::Off => platform::turn_on_bluetooth(),
        Reason::NotFound | Reason::InUse | Reason::Failed | Reason::Lost => {}
    }
}

impl App {
    /// Looks for treadmills. A connection goes on beside it.
    pub fn seek_treadmills(&mut self) {
        let open = self.mills.search.open.take();
        let turn = self.mills.search.turn + 1;
        self.mills.search = Search {
            turn,
            open,
            runs: true,
            ..Search::default()
        };
        if self.outside {
            let app = Handle::of(self);
            let tell = move |news| app.tell(News::Search(turn, news));
            self.mills.search.worker = Some(Treadmill::search(tell));
        }
        self.show_mills();
    }

    pub fn hear_search(&mut self, turn: u32, news: MillNews) {
        if turn != self.mills.search.turn {
            return;
        }
        let search = &mut self.mills.search;
        match news {
            MillNews::Found(device) => search.found.push(device),
            MillNews::Searched(result) => {
                (search.worker, search.runs, search.over) = (None, false, true);
                search.failed = match result {
                    Err(reason) => Some(reason),
                    Ok(()) if search.found.is_empty() => Some(Reason::NotFound),
                    Ok(()) => None,
                };
            }
            MillNews::Blocked(reason) => {
                (search.runs, search.failed) = (false, Some(reason));
                // Without Bluetooth, nobody knows what is nearby. The next search finds it again.
                search.found.clear();
            }
            MillNews::Unblocked => (search.runs, search.failed) = (true, None),
            MillNews::Report(_) => {}
        }
        self.show_mills();
    }

    pub fn hear_search_for_check(&mut self, news: MillNews) {
        self.hear_search(self.mills.search.turn, news);
    }

    pub fn stop_seeking(&mut self) {
        let search = &mut self.mills.search;
        search.turn += 1;
        (search.worker, search.runs) = (None, false);
        search.found.clear();
        (search.over, search.failed) = (false, None);
        self.show_mills();
    }

    /// What the person has to do before Bluetooth works.
    fn blocked(&self) -> Option<Reason> {
        let all = [self.mills.search.failed, self.mills.link.failed()];
        all.into_iter().flatten().find(|r| r.needs_person())
    }

    /// The treadmills of the search that are not in the list yet.
    fn new_ones(&self) -> impl Iterator<Item = &Device> {
        let saved = &self.settings.treadmills;
        let found = self.mills.search.found.iter();
        found.filter(|d| saved.get(&d.id).is_none())
    }

    /// Adds a treadmill of the search, and gives its ID.
    pub fn add_treadmill(&mut self, n: usize) -> Option<String> {
        let device = self.new_ones().nth(n)?.clone();
        self.settings.treadmills.add(&device.id, &device.name);
        self.use_settings();
        Some(device.id)
    }

    /// Whether the connection can go to another treadmill now.
    fn is_free(&self) -> bool {
        self.belt.is_free(&self.session)
    }

    /// What the app knows about a treadmill now, and whether that is a problem.
    fn state_of(&self, saved: &Saved, default: bool) -> (SharedString, bool) {
        let search = &self.mills.search;
        let word =
            |alone: SharedString, of_default| (if default { of_default } else { alone }, false);
        if self.mills.link.id() == Some(&saved.id) {
            if self.belt.is_linked() {
                return word(tr!("Connected"), tr!("Default, connected"));
            } else if self.mills.link.is_connecting() {
                return word(tr!("Connecting"), tr!("Default, connecting"));
            } else if let Some(reason) = self.mills.link.failed() {
                let why = why(reason);
                let text = if default {
                    tr!("Default. {0}", why)
                } else {
                    why
                };
                return (text, reason != Reason::NotAsked);
            }
        }
        if search.found.iter().any(|d| d.id == saved.id) {
            word(tr!("Nearby"), tr!("Default, nearby"))
        } else {
            word(tr!("Not connected"), tr!("Default, not connected"))
        }
    }

    fn card_of(&self, saved: &Saved) -> MillCard {
        let default = self.settings.treadmills.is_default(&saved.id);
        let (state, bad) = self.state_of(saved, default);
        let speeds = saved.range.filter(|_| !bad);
        let speeds = speeds.map(|(low, high)| tr!("{0} to {1} km/h", decimal(low), decimal(high)));
        MillCard {
            name: words::name(&saved.name),
            note: words::list([Some(state), speeds].into_iter().flatten()),
            bad,
            chosen: self.mills.pick.as_ref().and_then(|p| p.chosen.as_ref()) == Some(&saved.id),
        }
    }

    /// Goes to a page of the treadmills: 0 for the settings, 1 for all, and 2 for one.
    pub fn turn_mills(&mut self, page: i32) {
        if page == 1 {
            self.seek_treadmills();
        } else {
            self.stop_seeking();
        }
        if let Some(w) = self.window.upgrade() {
            w.global::<MillBook>().set_page(page);
        }
        self.show_mills();
    }

    fn open_mill(&mut self, n: usize) {
        let Some(saved) = self.settings.treadmills.list().get(n) else {
            return;
        };
        let (id, name) = (saved.id.clone(), saved.name.clone());
        self.mills.search.open = Some(id);
        // Only here, so the words do not change under the hand of a person who types.
        if let Some(w) = self.window.upgrade() {
            w.global::<MillBook>().set_name(name.into());
        }
        self.turn_mills(2);
    }

    /// Does something with the treadmill that is open in the settings.
    fn with_open_mill(&mut self, change: impl FnOnce(&mut Self, &str)) {
        if let Some(id) = self.mills.search.open.clone() {
            change(self, &id);
        }
        self.show_mills();
    }

    /// Shows the list, the search, and the open treadmill.
    pub fn show_mills(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let g = w.global::<MillBook>();
        let all = &self.settings.treadmills;
        let cards: Vec<MillCard> = all.list().iter().map(|t| self.card_of(t)).collect();
        // In place, so a row keeps the keyboard.
        view::refresh(g.get_cards(), cards, |rows| g.set_cards(rows));
        g.set_main(all.the_default().map_or(
            MillCard {
                name: tr!("Treadmill"),
                note: tr!("The treadmill starts, pauses, and stops with your session"),
                ..MillCard::default()
            },
            |t| self.card_of(t),
        ));
        let search = &self.mills.search;
        let found = self.new_ones().map(|d| d.name.as_str().into());
        let found: Vec<SharedString> = found.collect();
        g.set_problem(match search.failed {
            // The app has not asked yet, so this is no problem.
            None | Some(Reason::NotFound | Reason::NotAsked) => "".into(),
            Some(reason) => why(reason),
        });
        g.set_hint(if search.failed == Some(Reason::NotAsked) {
            why(Reason::NotAsked)
        } else if search.over {
            tr!("No new treadmills found nearby. Turn yours on and close any other apps using it.")
        } else {
            tr!("Turn on your treadmill and stay close to it.")
        });
        view::refresh(g.get_found(), found, |rows| g.set_found(rows));
        self.show_pick(&w);
        g.set_seeks(search.runs);
        let blocked = self.blocked();
        g.set_blocked(blocked.is_some());
        g.set_help(blocked.map(help).unwrap_or_default());
        let Some(open) = search.open.as_deref().and_then(|id| all.get(id)) else {
            return;
        };
        let mut card = self.card_of(open);
        let mine = self.mills.link.id() == Some(&open.id);
        if !mine && !card.bad {
            card.note = tr!("Connects when a session starts");
        }
        g.set_card(card);
        g.set_is_default(all.is_default(&open.id));
        g.set_can_connect(
            !(mine && (self.belt.is_linked() || self.mills.link.is_connecting())) && self.is_free(),
        );
        g.set_can_remove(!mine || self.belt.is_still());
        let (lowest, fastest) = open.range.unwrap_or((1.0, 10.0));
        g.set_lowest(lowest as f32);
        g.set_fastest(fastest as f32);
        g.set_highest(open.highest as f32);
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let g = window.global::<MillBook>();
    on!(app, g, on_turn, |a, page| a.turn_mills(page));
    on!(app, g, on_open, |a, n| a.open_mill(n as usize));
    on!(app, g, on_seek, |a| a.seek_treadmills());
    on!(app, g, on_mark, |a, n| chooser::hear(
        a,
        Act::Mark(n as usize)
    ));
    on!(app, g, on_use, |a| chooser::hear(a, Act::Use));
    on!(app, g, on_without, |a| chooser::hear(a, Act::Without));
    on!(app, g, on_leave_pick, |a| chooser::hear(a, Act::Leave));
    on!(app, g, on_add, |a, n| {
        if a.mills.pick.is_some() {
            return chooser::hear(a, Act::Add(n as usize));
        }
        // The first connection tells the speeds of the belt.
        if let Some(id) = a.add_treadmill(n as usize)
            && a.is_free()
        {
            a.test_treadmill(id);
        }
    });
    on!(app, g, on_rename, |a, name| a.with_open_mill(|a, id| {
        a.settings.treadmills.rename(id, &name);
        a.use_settings();
    }));
    on!(app, g, on_make_default, |a| a
        .with_open_mill(|a, id| a.make_default(id)));
    on!(app, g, on_connect, |a| a.with_open_mill(|a, id| {
        if a.is_free() {
            a.test_treadmill(id.into());
        }
    }));
    on!(app, g, on_set_highest, |a, speed| a.with_open_mill(
        |a, id| {
            let speed = f64::from(speed);
            a.settings.treadmills.set_highest(id, speed);
            a.use_settings();
        }
    ));
    on!(app, g, on_remove, |a| {
        a.with_open_mill(|a, id| a.remove_treadmill(id));
        a.turn_mills(1);
    });
    on!(app, g, on_get_help, |a| if let Some(reason) = a.blocked() {
        give_help(reason);
    });
}
