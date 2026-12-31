//! The connection to a treadmill: a real one, or one without hardware for the checks. It is at one stage at a time.

use crate::controller::{Handle, News};
use midmari_adapters::treadmill::Treadmill;
use midmari_core::belt::sample::Sample;
use midmari_core::belt::{Command, Reason, Report};
use std::time::Duration;

enum Mill {
    Real(Treadmill),
    /// Without hardware, for the checks by eye.
    Sample(Sample),
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Stage {
    #[default]
    Off,
    Connecting,
    Connected,
    /// It did not work, or it went away. The thread of the treadmill can still look for it.
    Failed(Reason),
}

#[derive(Default)]
pub(crate) struct Connection {
    mill: Option<Mill>,
    /// The ID of the treadmill.
    id: Option<String>,
    stage: Stage,
    /// A person tests it in the settings. It ends as soon as it works.
    tests: bool,
    /// Counts the connections, so a word from an old one is not taken for a new one.
    turn: u32,
}

impl Connection {
    pub fn id(&self) -> Option<&String> {
        self.id.as_ref()
    }

    pub fn turn(&self) -> u32 {
        self.turn
    }

    pub fn is_connecting(&self) -> bool {
        self.stage == Stage::Connecting
    }

    /// Whether it connects for a session, and not for a test.
    pub fn connects_for_session(&self) -> bool {
        self.is_connecting() && !self.tests
    }

    /// Why the last try failed.
    pub fn failed(&self) -> Option<Reason> {
        match self.stage {
            Stage::Failed(reason) => Some(reason),
            _ => None,
        }
    }

    pub fn is_real(&self) -> bool {
        matches!(self.mill, Some(Mill::Real(_)))
    }

    pub fn is_sample(&self) -> bool {
        matches!(self.mill, Some(Mill::Sample(_)))
    }

    /// Begins a connection to this treadmill. The one before it ends.
    pub fn dial(&mut self, id: String, tests: bool) {
        self.end();
        (self.id, self.stage, self.tests) = (Some(id), Stage::Connecting, tests);
    }

    /// The same with a real treadmill. One whose belt can still move gets another chance until it answers.
    pub fn open(&mut self, id: String, tests: bool, can_move: bool, app: Handle) {
        self.dial(id.clone(), tests);
        let turn = self.turn;
        let tell = move |news| app.tell(News::Mill(turn, news));
        self.mill = Some(Mill::Real(if can_move {
            Treadmill::find_again(id, tell)
        } else {
            Treadmill::connect(id, tell)
        }));
    }

    /// Uses a treadmill without hardware, and gives its first word.
    pub fn use_sample(&mut self, mut sample: Sample) -> Report {
        let report = sample.connect();
        self.mill = Some(Mill::Sample(sample));
        report
    }

    /// Connects the treadmill without hardware again.
    pub fn connect_sample(&mut self) -> Option<Report> {
        match &mut self.mill {
            Some(Mill::Sample(sample)) => Some(sample.connect()),
            _ => None,
        }
    }

    /// It works now. Says whether this was a test, which is over then.
    pub fn connected(&mut self) -> bool {
        self.stage = Stage::Connected;
        std::mem::take(&mut self.tests)
    }

    /// It failed, or went away. Says whether it was connecting. A test goes on after the person made Bluetooth work.
    pub fn gone(&mut self, reason: Reason) -> bool {
        let tried = self.is_connecting();
        self.stage = Stage::Failed(reason);
        self.tests &= reason.needs_person();
        tried
    }

    /// Bluetooth works again, and the thread goes on by itself.
    pub fn goes_on(&mut self) {
        self.stage = Stage::Connecting;
    }

    /// Ends the connection to a real treadmill, whose belt is still. Says whether there was one.
    pub fn end(&mut self) -> bool {
        self.turn += 1;
        (self.id, self.stage, self.tests) = (None, Stage::Off, false);
        self.mill.take_if(|m| matches!(m, Mill::Real(_))).is_some()
    }

    /// Ends every connection, also the one without hardware.
    pub fn forget(&mut self) {
        self.end();
        self.mill = None;
    }

    /// Sends a command. A treadmill without hardware answers at once.
    pub fn send(&mut self, command: Command) -> Option<Report> {
        match self.mill.as_mut()? {
            Mill::Real(mill) => {
                mill.send(command);
                None
            }
            Mill::Sample(sample) => sample.take(command),
        }
    }

    /// Moves the time of a treadmill without hardware.
    pub fn advance_sample(&mut self, secs: f64) -> Option<Report> {
        match self.mill.as_mut()? {
            Mill::Real(_) => None,
            Mill::Sample(sample) => sample.advance(secs),
        }
    }

    /// Waits until the commands so far are with the treadmill.
    pub fn flush(&self, longest: Duration) {
        if let Some(Mill::Real(mill)) = &self.mill {
            mill.flush(longest);
        }
    }

    /// Ends the connection, and waits until a belt that the app moves is still. Says whether it stopped one.
    pub fn close(self) -> bool {
        match self.mill {
            Some(Mill::Real(mill)) => mill.close(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialed(tests: bool) -> Connection {
        let mut c = Connection::default();
        c.dial("1".into(), tests);
        c
    }

    #[test]
    fn it_is_at_one_stage_at_a_time() {
        let mut c = dialed(false);
        assert!(c.is_connecting() && c.connects_for_session() && c.failed().is_none());
        assert!(!c.connected(), "it was no test");
        assert!(!c.is_connecting());
        assert!(!c.gone(Reason::Lost), "it was connected already");
        assert_eq!(c.failed(), Some(Reason::Lost));
        c.dial("1".into(), false);
        assert_eq!(c.failed(), None, "a new try begins");
        c.end();
        assert!(!c.is_connecting() && c.id().is_none());
    }

    #[test]
    fn a_test_waits_for_bluetooth_and_ends_with_any_other_failure() {
        let mut c = dialed(true);
        assert!(!c.connects_for_session());
        assert!(c.gone(Reason::Off));
        c.goes_on();
        assert!(c.is_connecting() && !c.connects_for_session());
        assert!(c.connected(), "the test is over");
        let mut c = dialed(true);
        c.gone(Reason::NotFound);
        assert!(!c.connected());
    }

    #[test]
    fn each_connection_has_a_number_of_its_own() {
        let mut c = dialed(false);
        let first = c.turn();
        c.dial("1".into(), false);
        assert!(c.turn() != first);
        let second = c.turn();
        c.end();
        assert!(c.turn() != second, "a late word counts for nothing");
    }

    #[test]
    fn a_treadmill_without_hardware_stays_after_a_session() {
        let mut c = Connection::default();
        c.use_sample(Sample::default());
        assert!(!c.end() && c.is_sample());
        c.forget();
        assert!(!c.is_sample());
    }
}
