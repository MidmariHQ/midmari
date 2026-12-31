//! The question before a walk: which treadmill, or none. It comes each time a person picks a routine with a treadmill.

use crate::controller::{App, Purpose};
use crate::words::{self, tr};
use crate::{MillBook, TimerWindow};
use midmari_core::routine::Routine;
use slint::ComponentHandle;

/// A routine that waits for a treadmill.
pub(crate) struct Pick {
    routine: Routine,
    /// A person pressed Run, so the session is for this. Without it, the routine only goes on the timer.
    runs: Option<Purpose>,
    /// The ID of the treadmill that has the mark.
    pub chosen: Option<String>,
}

impl App {
    /// Asks for a treadmill when the routine needs one. Otherwise it gives the routine back.
    pub fn ask_for_treadmill(
        &mut self,
        routine: Routine,
        runs: Option<Purpose>,
    ) -> Option<(Routine, Option<Purpose>)> {
        if !routine.treadmill || self.mills.link.is_sample() {
            return Some((routine, runs));
        }
        let chosen = if self.belt.is_still() {
            self.settings.treadmills.the_default().map(|t| t.id.clone())
        } else {
            self.mills.link.id().cloned()
        };
        self.mills.pick = Some(Pick {
            routine,
            runs,
            chosen,
        });
        self.leave_mini();
        if self.is_hidden() {
            self.open_window();
        }
        self.seek_treadmills();
        None
    }

    /// Whether the session can use the treadmill with the mark. A belt that moves keeps its connection.
    pub fn can_use_pick(&self) -> bool {
        let chosen = self.mills.pick.as_ref().and_then(|p| p.chosen.as_ref());
        chosen.is_some() && (self.belt.is_still() || self.mills.link.id() == chosen)
    }

    fn mark(&mut self, n: usize) {
        let id = self.settings.treadmills.list().get(n).map(|t| t.id.clone());
        if let Some(pick) = &mut self.mills.pick {
            pick.chosen = id;
        }
        self.show_mills();
    }

    /// Adds a new treadmill, and gives it the mark.
    fn add_and_mark(&mut self, n: usize) {
        let id = self.add_treadmill(n);
        if let (Some(pick), true) = (&mut self.mills.pick, id.is_some()) {
            pick.chosen = id;
        }
        self.show_mills();
    }

    /// Puts the routine on the timer with the treadmill that has the mark. The person starts it beside the belt.
    fn use_pick(&mut self) {
        if !self.can_use_pick() {
            return;
        }
        let Some(pick) = self.mills.pick.take() else {
            return;
        };
        self.stop_seeking();
        (self.mills.chosen, self.mills.without) = (pick.chosen, false);
        if self.belt.is_still() {
            self.set_belt();
        }
        let ended = self.take_routine(pick.routine, pick.runs.unwrap_or_default());
        self.visit(0);
        self.say(tr!("Press Start when you're standing beside the belt."));
        self.tell_end(ended);
    }

    /// The same steps as a plain timer. After Run, they begin at once.
    fn walk_without(&mut self) {
        let Some(pick) = self.mills.pick.take() else {
            return;
        };
        self.stop_seeking();
        // The treadmill of now stays the one to stop.
        (self.mills.chosen, self.mills.without) = (self.mills.link.id().cloned(), true);
        let runs = pick.runs.is_some();
        let ended = self.take_routine(pick.routine, pick.runs.unwrap_or_default());
        self.visit(0);
        if runs {
            self.toggle();
        }
        self.after_belt();
        self.tell_end(ended);
    }

    /// Changes nothing: a session that runs goes on.
    fn leave_pick(&mut self) {
        self.mills.pick = None;
        self.stop_seeking();
    }

    pub fn show_pick(&self, w: &TimerWindow) {
        let g = w.global::<MillBook>();
        let pick = self.mills.pick.as_ref();
        g.set_picks(pick.is_some());
        let Some(pick) = pick else { return };
        g.set_can_use(self.can_use_pick());
        g.set_why(if !self.belt.is_still() {
            tr!("The treadmill is still moving. You can switch to another one when it stops.")
        } else if pick.chosen.is_none() {
            tr!(
                "{0} can control a treadmill. Add yours or walk without one.",
                words::name(&pick.routine.name)
            )
        } else {
            tr!(
                "{0} controls the treadmill during each step.",
                words::name(&pick.routine.name)
            )
        });
    }
}

/// What the person does in the question.
pub(crate) fn hear(a: &mut App, act: Act) {
    match act {
        Act::Mark(n) => a.mark(n),
        Act::Add(n) => a.add_and_mark(n),
        Act::Use => a.use_pick(),
        Act::Without => a.walk_without(),
        Act::Leave => a.leave_pick(),
    }
}

pub(crate) enum Act {
    Mark(usize),
    Add(usize),
    Use,
    Without,
    Leave,
}
