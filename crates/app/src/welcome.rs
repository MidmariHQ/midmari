//! The welcome screen: a category, and a first routine with its ring.

use crate::controller::{App, Purpose, Shared, command};
use crate::editor::CATEGORIES;
use crate::words::{self, tr};
use crate::{FirstRow, TimerWindow, Welcome, editor, view_model as view};
use midmari_core::routine::{Routine, original};
use midmari_core::session::Session;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;

/// The category and the routine that a person looks at.
#[derive(Clone, Copy, Default)]
pub(crate) struct Choice {
    category: usize,
    row: usize,
}

impl App {
    /// The presets of the category.
    fn first_routines(&self) -> Vec<&Routine> {
        let category = CATEGORIES[self.welcome.category];
        let all = self.routines.iter();
        all.filter(|r| original(&r.id).is_some() && r.category == category)
            .collect()
    }

    /// Shows the welcome screen, or takes it away.
    pub fn show_welcome(&self) {
        let Some(w) = self.window.upgrade() else {
            return;
        };
        let shows = !self.settings.welcomed && !self.session.is_live();
        w.set_welcome(shows);
        if !shows {
            return;
        }
        let first = self.first_routines();
        let Some(chosen) = first.get(self.welcome.row) else {
            return;
        };
        let session = Session::new((*chosen).clone());
        let screen = w.global::<Welcome>();
        let rows = first.iter().map(|r| FirstRow {
            name: words::name(&r.name),
            about: editor::about(r),
        });
        view::refresh(screen.get_rows(), rows.collect(), |rows| {
            screen.set_rows(rows)
        });
        screen.set_category(self.welcome.category as i32);
        screen.set_chosen(self.welcome.row as i32);
        screen.set_arcs(ModelRc::new(VecModel::from(view::ring(&session).arcs)));
        screen.set_total(view::span(session.total()));
        let focus: f64 = session
            .steps
            .iter()
            .filter(|s| s.kind == midmari_core::routine::Kind::Focus)
            .map(|s| s.secs)
            .sum();
        screen.set_in_focus(tr!("{0} focus", view::span(focus)));
        screen.set_intro_count(screen.get_intro_count() + 1);
    }

    fn look_at(&mut self, look: Choice) {
        self.welcome = look;
        self.show_welcome();
    }

    /// Opens the timer with the routine of the welcome screen.
    fn take_first(&mut self) {
        if let Some(first) = self.first_routines().get(self.welcome.row) {
            let first = (*first).clone();
            self.pick_routine(first);
        }
        self.visit(0);
    }

    /// A start from anywhere ends the welcome.
    pub fn leave_welcome(&mut self) {
        if !self.settings.welcomed {
            self.settings.welcomed = true;
            self.use_settings();
        }
        self.show_welcome();
    }
}

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let screen = window.global::<Welcome>();
    let shared = Rc::downgrade(app);
    screen.on_pick_category(move |n| {
        if let Some(app) = shared.upgrade() {
            let category = n as usize;
            command(&app, |a| a.look_at(Choice { category, row: 0 }));
        }
    });
    let shared = Rc::downgrade(app);
    screen.on_pick(move |n| {
        if let Some(app) = shared.upgrade() {
            command(&app, |a| {
                a.look_at(Choice {
                    row: n as usize,
                    ..a.welcome
                });
            });
        }
    });
    let shared = Rc::downgrade(app);
    screen.on_start(move || {
        if let Some(app) = shared.upgrade() {
            command(&app, |a| {
                if let Some(first) = a.first_routines().get(a.welcome.row) {
                    let first = (*first).clone();
                    // It asks for a treadmill first when the routine needs one.
                    a.begin(first, Purpose::default());
                }
            });
        }
    });
    let shared = Rc::downgrade(app);
    screen.on_skip(move || {
        if let Some(app) = shared.upgrade() {
            command(&app, |a| a.take_first());
        }
    });
}
