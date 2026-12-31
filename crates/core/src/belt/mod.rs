//! When the belt of a treadmill may move, and what the app does when something fails.
//!
//! The session says what a step needs, the treadmill says what it does, and the rules here answer with
//! commands. Each wrong turn ends in a stop. Nothing here starts a belt that a person did not agree to.

pub mod sample;

use crate::session::{Event, Session, State};
use std::ops::RangeInclusive;

/// After this many seconds without the app, nobody watched the belt, and a walk must not go on.
pub const UNWATCHED: f64 = 10.0;
/// For this many seconds before a walk that begins by itself, a notice says so.
pub const NOTICE: f64 = 10.0;
/// The belt moves within this time after a start, also with the countdown of the treadmill.
const START: f64 = 12.0;
/// The time without an answer after which a command counts as refused, and a stop goes out again.
const ANSWER: f64 = 3.0;
const STOP_AGAIN: f64 = 1.5;
/// The speed stays at zero for this long before the belt counts as still. A stop during the countdown
/// of the treadmill waits until that countdown would be over.
const STILL: f64 = 1.0;
const STILL_AFTER_START: f64 = 6.0;
/// A belt that moves within this time after a start did not hear the stop. Later, a person started it.
const LATE: f64 = 20.0;
/// A treadmill that says nothing for this long after a connection leaves the start to a person.
const WORD: f64 = 10.0;
/// A belt that gets no slower during this many stops does not stop. A fast belt can slow down for longer than 15 seconds,
/// so the time alone says nothing.
const STOPS: u32 = 3;
/// A belt that slows down, but is not still after this time, does not stop either.
const STOP: f64 = 30.0;
/// A speed that stays the same for this long is not on its way to another one.
const SETTLED: f64 = 5.0;
/// The rules look at the time in parts of this length.
const PART: f64 = 0.25;
/// A belt can jump to a new speed at once, and a person on it stumbles. So the speed changes by this much, in km/h, at each
/// look of the rules: about 1 km/h in a second. The last change is smaller, so the belt never passes the speed of the step.
const NUDGE: f64 = 0.3;
/// A treadmill can repeat each speed of the app. The word for the last one can come this long after the next one went out.
const REPEATS: f64 = 1.0;
/// The pause before the app looks for a lost treadmill again. Each look takes a while too.
const AGAIN: f64 = 10.0;
/// A belt loses at least this much speed each second, in km/h, when it stops. A real one loses 0.5.
const SLOWS: f64 = 0.4;
/// The time for the stop to arrive, and for its answer.
const ARRIVES: f64 = 3.0;
/// A treadmill can call each stop of the app one by a person, and say so more than once. The last message comes within this
/// time after the last stop. A device that connects then hears it too, so it also counts from the connection.
const ECHO: f64 = 3.0;

/// A session that waits for the person keeps the treadmill for this long after its belt is still. Until then, they can go on
/// at once, also with the start button of the treadmill.
const RESTS: f64 = 30.0;

/// The longest time that a belt with this speed, in km/h, needs until it is at zero.
pub fn time_to_stop(speed: f64) -> f64 {
    ARRIVES + speed / SLOWS
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    /// The belt starts at its lowest speed.
    Start,
    Speed(f64),
    Stop,
}

/// What the treadmill, or the connection to it, says.
#[derive(Clone, PartialEq, Debug)]
pub enum Report {
    /// The app may send commands. The range is what the belt can do, in km/h.
    Connected(RangeInclusive<f64>),
    /// There is no connection, or no longer one.
    Gone(Reason),
    /// The speed in km/h, and the meters since the belt started, when the treadmill counts them.
    Moves {
        speed: f64,
        meters: Option<f64>,
    },
    Answer {
        command: Command,
        accepted: bool,
    },
    /// A person used the buttons of the treadmill.
    StoppedByHand,
    /// A person pulled the safety key.
    SafetyKey,
    SpeedByHand(f64),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    NotFound,
    /// Another app holds the connection.
    InUse,
    /// Nobody has said yet whether the app may use Bluetooth.
    NotAsked,
    /// The system does not let the app use Bluetooth.
    NotAllowed,
    /// Bluetooth is switched off.
    Off,
    /// Bluetooth is on, and does not do what the app asks.
    Failed,
    Lost,
}

impl Reason {
    /// Whether only the person can change it. The connection waits for that, so another try does not help.
    pub fn needs_person(self) -> bool {
        matches!(self, Self::NotAsked | Self::NotAllowed | Self::Off)
    }
}

/// A problem that a person must know about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trouble {
    /// The step needs a belt, and there is no connection.
    NoTreadmill(Reason),
    DidNotStart,
    /// The treadmill refused this speed.
    SpeedRefused(f64),
    DoesNotStop,
    /// The connection went away while the belt moved.
    Lost,
    /// The connection is back after a loss, and the belt is still.
    Back,
    TooFast,
}

/// The belt starts soon, or it starts now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Caution {
    /// The place of the step that moves the belt.
    pub step: usize,
    /// The time until the walk begins. At zero, the treadmill counts down.
    pub secs: f64,
    /// A person pressed start or resume for it.
    pub pressed: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Motion {
    Still,
    Starting {
        since: f64,
    },
    Moving,
    Stopping {
        since: f64,
        sent: f64,
        /// The stops since the belt last got slower.
        tries: u32,
        /// The speed when the last stop went out.
        from: f64,
        /// How long zero must last.
        still: f64,
    },
    /// The connection went away while the belt moved.
    Unknown,
}

#[derive(Debug)]
pub struct Belt {
    /// The app is connected to a treadmill in Settings.
    pub used: bool,
    /// The highest speed that the person allows.
    highest: f64,
    /// A lower highest speed came while the belt went faster: the speed at that moment, and until when it may take to
    /// slow down.
    eases: Option<(f64, f64)>,
    range: RangeInclusive<f64>,
    /// This session runs as a plain timer.
    alone: bool,
    link: Result<(), Reason>,
    motion: Motion,
    /// The belt moves because a person started it outside a step with a speed.
    free: bool,
    /// The first report after a connection says whether the belt moves already.
    first: bool,
    linked_at: f64,
    /// The connection went away while the belt was still, and the app looks for it.
    seeks: bool,
    /// When the next look is due.
    again: Option<f64>,
    speed: f64,
    /// Since when the speed is what it is.
    speed_since: f64,
    meters: Option<f64>,
    /// The speed that the treadmill has from the app, and since when.
    sent: Option<(f64, f64)>,
    /// The speed from the app before that one.
    passed: Option<f64>,
    /// The step that changes its speed at once, because the treadmill refused a speed on the way.
    hurries: Option<usize>,
    asked: Option<(Command, f64)>,
    /// The step and the speed that the treadmill refused.
    refused: Option<(usize, f64)>,
    /// The app connects at this moment, so a press can wait for it.
    dials: bool,
    /// A person pressed start or resume for this step.
    pressed: bool,
    /// When the last start went out that did not move the belt yet.
    launched: Option<f64>,
    /// When the last stop of the app went out.
    stopped_at: Option<f64>,
    /// The last step that moved the belt.
    walked: Option<usize>,
    trouble: Option<Trouble>,
    /// The app is off the screen, and the system can stop it at any time. So no belt starts.
    away: bool,
    /// The step that waits only because the app is away.
    later: Option<usize>,
    /// Since when a session waits for the person beside a still belt.
    rests_at: Option<f64>,
    now: f64,
    out: Vec<Command>,
}

impl Default for Belt {
    fn default() -> Self {
        Self {
            used: false,
            highest: 6.0,
            eases: None,
            range: 1.0..=10.0,
            alone: false,
            link: Err(Reason::NotFound),
            motion: Motion::Still,
            free: false,
            first: false,
            linked_at: 0.0,
            seeks: false,
            again: None,
            speed: 0.0,
            speed_since: 0.0,
            meters: None,
            sent: None,
            passed: None,
            hurries: None,
            asked: None,
            refused: None,
            dials: false,
            pressed: false,
            launched: None,
            stopped_at: None,
            walked: None,
            trouble: None,
            away: false,
            later: None,
            rests_at: None,
            now: 0.0,
            out: Vec::new(),
        }
    }
}

impl Belt {
    /// Whether the belt follows this session.
    pub fn follows(&self, s: &Session) -> bool {
        self.used && !self.alone && s.routine.treadmill
    }

    pub fn is_linked(&self) -> bool {
        self.link.is_ok()
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// The highest speed that the person allows.
    pub fn highest(&self) -> f64 {
        self.highest
    }

    /// Sets the highest speed. A belt that goes faster gets the time to slow down.
    pub fn allow(&mut self, highest: f64) {
        let lower = highest < self.highest;
        self.highest = highest;
        // The last report can be older than the last speed that went out.
        let speed = self
            .sent
            .map_or(self.speed, |(sent, _)| sent.max(self.speed));
        let over = speed - *self.speeds().end();
        if lower && over > 0.0 {
            let until = self.now + ANSWER + time_to_stop(over);
            self.eases = Some((speed, until));
        }
    }

    pub fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    /// What the belt can do, in km/h.
    pub fn range(&self) -> &RangeInclusive<f64> {
        &self.range
    }

    /// What the belt can do, from an earlier connection. A connection knows better.
    pub fn expect(&mut self, lowest: f64, fastest: f64) {
        if !self.is_linked() {
            self.range = lowest..=fastest;
        }
    }

    /// Lets the connection to this treadmill go, before one to another treadmill. Its belt is still.
    pub fn unlink(&mut self) {
        (self.link, self.dials) = (Err(Reason::NotFound), false);
        (self.seeks, self.again, self.first) = (false, None, false);
        (self.asked, self.sent, self.meters) = (None, None, None);
        self.out.clear();
    }

    /// The speeds that a step may have.
    pub fn speeds(&self) -> RangeInclusive<f64> {
        let low = *self.range.start();
        low..=self.highest.min(*self.range.end()).max(low)
    }

    /// Whether the belt is known to be still.
    pub fn is_still(&self) -> bool {
        self.motion == Motion::Still
    }

    /// Whether the belt can move because of the app, and not because a person started it at the treadmill.
    pub fn is_ours(&self) -> bool {
        !self.is_still() && !self.free
    }

    /// The app ended while it moved the belt, and nobody knows what the belt does now. The next connection stops it.
    pub fn doubt(&mut self) {
        (self.motion, self.trouble) = (Motion::Unknown, Some(Trouble::Lost));
    }

    /// Whether a session that needs the belt cannot start or go on.
    pub fn is_blocked(&self) -> bool {
        self.motion == Motion::Unknown || self.trouble == Some(Trouble::DoesNotStop)
    }

    /// The commands to send since the last call, the oldest first.
    pub fn take(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.out)
    }

    /// A new session: it may use the belt again.
    pub fn reset(&mut self) {
        self.alone = false;
        (self.pressed, self.walked, self.later) = (false, None, None);
        (self.refused, self.hurries) = (None, None);
        if !self.is_blocked() {
            self.trouble = None;
        }
    }

    /// The app connects now. The next report says how that ended.
    pub fn dial(&mut self) {
        self.dials = true;
    }

    /// A person pressed start or resume. That is an agreement for the step at which the session is now.
    pub fn press(&mut self, s: &Session) {
        self.pressed = s.state == State::Running && s.step().speed.is_some();
        self.dismiss();
    }

    /// The person read the message.
    pub fn dismiss(&mut self) {
        if !self.is_blocked() {
            self.trouble = None;
        }
    }

    /// Runs this session as a plain timer.
    pub fn run_without(&mut self) {
        self.alone = true;
        self.dismiss();
    }

    pub fn is_alone(&self) -> bool {
        self.alone
    }

    /// Forgets the treadmill, whose belt is still. A session that runs as a plain timer stays one.
    pub fn forget(&mut self) {
        *self = Self {
            alone: self.alone,
            away: self.away,
            ..Self::default()
        };
    }

    /// The person looked: the belt is still, although the connection is lost.
    pub fn trust_still(&mut self) {
        // With a connection, only the treadmill says so.
        if self.motion != Motion::Unknown {
            return;
        }
        self.motion = Motion::Still;
        self.speed = 0.0;
        self.trouble = None;
    }

    /// "Not yet": the belt stays still, and the step with a speed waits for the person.
    pub fn not_yet(&mut self, s: &mut Session) {
        self.pressed = false;
        if self.holds(s) {
            s.hold();
        } else if let Some(next) = s.steps.get_mut(s.index + 1) {
            next.waits = true;
        }
        self.rules(s);
    }

    pub fn is_away(&self) -> bool {
        self.away
    }

    /// The app leaves the screen, and the system can stop it at any time. A walk pauses, which stops the belt, and the next
    /// walk waits for the person. Says whether a walk paused.
    pub fn leave(&mut self, s: &mut Session) -> bool {
        self.away = true;
        if !self.follows(s) {
            return false;
        }
        let paused = s.step().speed.is_some() && s.pause();
        let next = s.index + 1;
        let mut ahead = s.steps.iter_mut().enumerate().skip(next);
        if let Some((place, walk)) = ahead.find(|(_, step)| step.speed.is_some())
            && !walk.waits
        {
            walk.waits = true;
            self.later = Some(place);
        }
        self.rules(s);
        paused
    }

    /// Time went by without the app. Call it before `leave`, so the wait for the belt begins now.
    pub fn miss(&mut self, secs: f64) {
        self.now += secs;
    }

    /// The app is on the screen again. Call it after the session has caught up with the time. A walk that is near still
    /// waits, because the person could miss its notice.
    pub fn come_back(&mut self, s: &mut Session) {
        self.away = false;
        if let Some(place) = self.later.take()
            && (place > s.index + 1 || (place == s.index + 1 && s.left > NOTICE))
            && let Some(walk) = s.steps.get_mut(place)
        {
            walk.waits = false;
        }
    }

    /// The notice of a start, over every screen.
    pub fn caution(&self, s: &Session) -> Option<Caution> {
        let (step, secs) = match self.motion {
            Motion::Starting { .. } => (s.index, 0.0),
            Motion::Still if self.starts_soon(s) => (s.index + 1, s.left),
            _ => return None,
        };
        Some(Caution {
            step,
            secs,
            pressed: self.pressed,
        })
    }

    /// Whether this step ends in a walk that the app can start.
    fn starts_soon(&self, s: &Session) -> bool {
        let next = s.steps.get(s.index + 1);
        let walk = next.is_some_and(|x| x.speed.is_some() && !x.waits);
        let runs = self.follows(s) && s.state == State::Running && s.step().speed.is_none();
        // Without a word from the treadmill, nobody knows whether the belt is still.
        walk && runs && s.left <= NOTICE && self.is_linked() && !self.first
    }

    /// Whether the time of the step stands still, because the belt does not move yet.
    pub fn holds(&self, s: &Session) -> bool {
        self.wish(s).is_some() && self.motion != Motion::Moving
    }

    /// What the belt does or waits for, for the log.
    pub fn why(&self, s: &Session) -> &'static str {
        match self.motion {
            Motion::Starting { .. } => "the treadmill counts down",
            Motion::Moving if self.free => "a person moves the belt",
            Motion::Moving => "the belt moves",
            Motion::Stopping { .. } => "the belt stops",
            Motion::Unknown => "nobody knows what the belt does",
            Motion::Still if !self.used => "still: the app has no treadmill",
            Motion::Still if self.alone => "still: the session runs without it",
            Motion::Still if !self.follows(s) => "still: the routine does not use it",
            Motion::Still if s.state != State::Running => "still: the session does not run",
            Motion::Still if s.step().speed.is_none() => "still: the step has no speed",
            Motion::Still if self.dials => "still: the app connects",
            Motion::Still if !self.is_linked() => "still: no connection",
            Motion::Still => "still: no word from the treadmill",
        }
    }

    /// Whether the app has to look for a treadmill that went away while its belt was still. Each yes is one try.
    pub fn wants_connection(&mut self, s: &Session) -> bool {
        let needed = self.follows(s) && s.state == State::Running && self.motion == Motion::Still;
        needed && !self.is_linked() && self.again.take_if(|at| *at <= self.now).is_some()
    }

    /// Whether the rules need to look again soon, also when no session runs.
    pub fn is_busy(&self) -> bool {
        !matches!(self.motion, Motion::Still | Motion::Unknown) || self.asked.is_some()
    }

    /// Whether the app can let the treadmill go: the belt is still, and no session that runs can move it.
    pub fn is_free(&self, s: &Session) -> bool {
        self.is_still() && !self.is_busy() && !(s.state == State::Running && self.follows(s))
    }

    /// The seconds until the app lets the treadmill go, so that other devices can use it. None as long as a session needs it.
    /// Off the screen it goes at once, because a phone can put a paused app to sleep before the time is over.
    pub fn parts_in(&self, s: &Session, on_screen: bool) -> Option<f64> {
        let rests = self.rests_at.filter(|_| on_screen);
        let left = rests.map_or(0.0, |at| (at + RESTS - self.now).max(0.0));
        self.is_free(s).then_some(left)
    }

    /// The speed that the session asks for now.
    fn wish(&self, s: &Session) -> Option<f64> {
        let runs = s.state == State::Running && self.follows(s);
        self.speed_of(s, s.index).filter(|_| runs)
    }

    /// The speed of a step. A belt that follows the session keeps to its lowest and its highest speed.
    pub fn speed_of(&self, s: &Session, step: usize) -> Option<f64> {
        let speed = s.steps.get(step)?.speed?;
        let range = self.speeds();
        Some(if self.follows(s) {
            speed.clamp(*range.start(), *range.end())
        } else {
            speed
        })
    }

    /// Moves the time of the session, and works out what the belt has to do.
    pub fn advance(&mut self, mut secs: f64, s: &mut Session) -> Vec<Event> {
        if !self.follows(s) && self.motion == Motion::Still {
            self.now += secs;
            return s.advance(secs);
        }
        let mut events = Vec::new();
        self.rules(s);
        while secs > 0.0 {
            let part = secs.min(PART);
            secs -= part;
            self.now += part;
            if self.meters.is_none() && self.is_linked() {
                self.walk(self.speed / 3.6 * part, s);
            }
            if !self.holds(s) {
                // A step ends on its own, so none of its time falls into a walk that has to wait for the belt.
                let whole = self.motion == Motion::Moving;
                let time = if whole { part } else { part.min(s.left) };
                events.extend(s.advance(time));
            }
            self.rules(s);
        }
        events
    }

    pub fn hear(&mut self, report: Report, s: &mut Session) {
        match report {
            Report::Connected(range) => {
                (self.range, self.link, self.first) = (range, Ok(()), true);
                (self.meters, self.asked) = (None, None);
                (self.linked_at, self.seeks, self.again) = (self.now, false, None);
                self.dials = false;
                if self.motion == Motion::Unknown {
                    self.stop();
                } else if matches!(self.trouble, Some(Trouble::NoTreadmill(_))) {
                    self.trouble = None;
                }
            }
            Report::Gone(reason) => {
                self.seeks = (self.seeks || self.is_linked()) && !reason.needs_person();
                self.again = self.seeks.then_some(self.now + AGAIN);
                (self.link, self.dials) = (Err(reason), false);
                (self.asked, self.sent, self.meters) = (None, None, None);
                self.out.clear();
                if matches!(self.trouble, Some(Trouble::NoTreadmill(_))) {
                    self.trouble = Some(Trouble::NoTreadmill(reason));
                }
                if self.motion != Motion::Still && self.motion != Motion::Unknown {
                    // A person who walks without a session has the buttons of the treadmill.
                    if self.free {
                        (self.motion, self.free, self.speed) = (Motion::Still, false, 0.0);
                    } else {
                        s.pause();
                        self.motion = Motion::Unknown;
                        self.trouble = Some(Trouble::Lost);
                    }
                }
            }
            Report::Moves { speed, meters } => self.moves(speed, meters, s),
            Report::Answer { command, accepted } => {
                if !self.asked.is_some_and(|(asked, _)| asked == command) {
                    return;
                }
                self.asked = None;
                if !accepted {
                    self.refuse(command, s);
                }
            }
            // The session decides. This only counts while the belt walks for it: a person does not want the belt then. At any
            // other time the belt stops or is still already, and the message is mostly about a stop of the app.
            Report::StoppedByHand => {
                let runs = matches!(self.motion, Motion::Starting { .. } | Motion::Moving);
                let last = self
                    .stopped_at
                    .map_or(self.linked_at, |at| at.max(self.linked_at));
                let echo = self.now - last < ECHO;
                if runs && !echo && self.wish(s).is_some() {
                    self.obey_person(s);
                }
            }
            Report::SafetyKey => self.obey_person(s),
            Report::SpeedByHand(speed) => self.follow_hand(speed, s),
        }
        self.rules(s);
    }

    /// A person does not want the belt to move, so the walk waits for them.
    fn obey_person(&mut self, s: &mut Session) {
        if matches!(self.motion, Motion::Starting { .. } | Motion::Moving) {
            // One more stop does no harm, and its rules wait until the belt is still.
            self.free = false;
            s.pause();
            self.stop();
        } else if self.wish(s).is_some() {
            s.pause();
            self.pressed = false;
        }
    }

    fn moves(&mut self, speed: f64, meters: Option<f64>, s: &mut Session) {
        if speed != self.speed {
            (self.speed, self.speed_since) = (speed, self.now);
        }
        let last = std::mem::replace(&mut self.meters, meters);
        if let (Some(last), Some(meters)) = (last, meters) {
            // The treadmill starts from zero again after a stop.
            let more = if meters < last { meters } else { meters - last };
            self.walk(more, s);
        }
        let first = std::mem::take(&mut self.first);
        if speed <= 0.0 {
            return;
        }
        match self.motion {
            Motion::Starting { .. } => self.begin(),
            Motion::Still if self.launched.is_some_and(|at| self.now - at < LATE) => self.stop(),
            Motion::Still => {
                // Only a person can have started this belt.
                self.begin();
                let at_walk = self.follows(s) && s.step().speed.is_some();
                let held = matches!(s.state, State::Paused | State::Waiting);
                if at_walk && held && !first && !self.away {
                    s.toggle();
                    self.trouble = None;
                }
                self.free = self.wish(s).is_none();
            }
            _ => {}
        }
        let too_fast = speed > *self.speeds().end() + 0.05;
        if !too_fast {
            self.eases = None;
        }
        let eases = |(from, until)| speed <= from + 0.05 && self.now < until;
        if too_fast && !self.eases.is_some_and(eases) && self.motion == Motion::Moving && !self.free
        {
            s.pause();
            self.stop();
            self.trouble = Some(Trouble::TooFast);
        }
    }

    fn begin(&mut self) {
        self.motion = Motion::Moving;
        self.launched = None;
        if matches!(self.asked, Some((Command::Start, _))) {
            self.asked = None;
        }
        (self.pressed, self.sent, self.free) = (false, None, false);
    }

    /// Adds the way to the step that moved the belt, also while the belt slows down after it.
    fn walk(&mut self, meters: f64, s: &mut Session) {
        if self.free || !self.follows(s) {
            return;
        }
        if s.step().speed.is_some() && s.is_live() {
            self.walked = Some(s.index);
        }
        if let Some(step) = self.walked.and_then(|k| s.steps.get_mut(k)) {
            step.meters += meters;
        }
    }

    /// A person changed the speed at the treadmill: the step takes it over.
    fn follow_hand(&mut self, speed: f64, s: &mut Session) {
        let is = |own: f64| (own - speed).abs() < 0.05;
        let ours = self.sent.is_some_and(|(sent, at)| {
            is(sent) || (self.now - at < REPEATS && self.passed.is_some_and(is))
        });
        if self.motion == Motion::Moving && self.wish(s).is_some() && !ours && speed > 0.0 {
            s.set_speed(speed);
            self.sent = Some((speed, self.now));
            self.refused = None;
        }
    }

    fn refuse(&mut self, command: Command, s: &mut Session) {
        match command {
            Command::Start => self.give_up(s),
            // Not every treadmill takes each tenth. The speed of the step itself can still be right.
            Command::Speed(speed) if self.wish(s).is_some_and(|wish| wish != speed) => {
                self.hurries = Some(s.index);
            }
            Command::Speed(speed) => {
                self.refused = Some((s.index, speed));
                self.sent = Some((self.speed, self.now));
                self.trouble = Some(Trouble::SpeedRefused(speed));
            }
            // The stop goes out again until the belt is still.
            Command::Stop => {}
        }
    }

    /// The belt does not start: a stop goes out, and the session is ready for another try.
    fn give_up(&mut self, s: &mut Session) {
        s.hold();
        self.stop();
        self.trouble = Some(Trouble::DidNotStart);
    }

    fn send(&mut self, command: Command) {
        if command == Command::Stop {
            self.stopped_at = Some(self.now);
        }
        self.out.push(command);
        self.asked = Some((command, self.now));
    }

    fn stop(&mut self) {
        let still = match self.motion {
            Motion::Starting { .. } | Motion::Unknown => STILL_AFTER_START,
            _ => STILL,
        };
        // A stop goes ahead of everything else.
        self.out.clear();
        self.motion = Motion::Stopping {
            since: self.now,
            sent: self.now,
            tries: 1,
            from: self.speed,
            still,
        };
        (self.pressed, self.sent) = (false, None);
        self.send(Command::Stop);
    }

    /// Looks at the time, the session, and the belt.
    fn rules(&mut self, s: &mut Session) {
        if !self.out.is_empty() {
            // The treadmill does not have these commands yet, so the time for its answer has not begun.
            if let Some((_, at)) = &mut self.asked {
                *at = self.now;
            }
            if let Motion::Starting { since } = &mut self.motion {
                (*since, self.launched) = (self.now, Some(self.now));
            }
        }
        if let Some((command, at)) = self.asked
            && self.now - at >= ANSWER
        {
            self.asked = None;
            self.refuse(command, s);
        }
        let wish = self.wish(s);
        if wish.is_none() {
            self.pressed = false;
        }
        self.act(wish, s);
        let waits = s.is_live() && self.follows(s) && self.is_free(s);
        self.rests_at = waits.then(|| self.rests_at.unwrap_or(self.now));
    }

    /// Does what the motion of the belt needs next.
    fn act(&mut self, wish: Option<f64>, s: &mut Session) {
        match self.motion {
            Motion::Still if wish.is_some() => self.start(s),
            Motion::Still => {}
            Motion::Starting { since } => {
                if wish.is_none() {
                    self.stop();
                } else if self.now - since >= START {
                    self.give_up(s);
                }
            }
            Motion::Moving => {
                if self.speed <= 0.0 && self.now - self.speed_since >= STILL {
                    // A person stopped it, or pulled the safety key.
                    if !self.free {
                        s.pause();
                    }
                    (self.motion, self.free, self.sent) = (Motion::Still, false, None);
                    self.asked = None;
                } else if let Some(speed) = wish {
                    self.free = false;
                    self.keep_speed(speed, s);
                } else if !self.free {
                    self.stop();
                }
            }
            Motion::Stopping {
                since,
                sent,
                tries,
                from,
                still,
            } => {
                let quiet = self.now - self.speed_since.max(since) >= still;
                // After a connection, the old speed says nothing.
                if self.speed <= 0.0 && quiet && !self.first {
                    self.motion = Motion::Still;
                    self.asked = None;
                    match self.trouble {
                        Some(Trouble::Lost) => self.trouble = Some(Trouble::Back),
                        Some(Trouble::DoesNotStop) => self.trouble = None,
                        _ => {}
                    }
                } else if self.now - sent >= STOP_AGAIN {
                    let slower = self.speed <= 0.0 || self.speed < from - 0.05;
                    if (tries >= STOPS && !slower) || self.now - since >= STOP {
                        self.trouble = Some(Trouble::DoesNotStop);
                    }
                    // The next look compares with the speed of now, also when the belt got faster for a moment.
                    let (from, tries) = (self.speed, if slower { 0 } else { tries });
                    self.motion = Motion::Stopping {
                        since,
                        sent: self.now,
                        tries: tries + 1,
                        from,
                        still,
                    };
                    self.send(Command::Stop);
                }
            }
            // Nobody knows what the belt does. Only a connection or a person can tell.
            Motion::Unknown => {
                if s.state == State::Running && self.follows(s) && s.step().speed.is_some() {
                    s.pause();
                }
            }
        }
    }

    /// Starts a still belt at once. The countdown of the treadmill is the only wait.
    fn start(&mut self, s: &mut Session) {
        if self.away {
            s.hold();
        } else if let Err(reason) = self.link {
            self.trouble = Some(Trouble::NoTreadmill(reason));
            if !self.dials {
                self.pressed = false;
                s.hold();
            }
        } else if self.pressed || !self.first {
            self.motion = Motion::Starting { since: self.now };
            self.launched = Some(self.now);
            self.send(Command::Start);
        } else if self.now - self.linked_at >= WORD {
            // Without a word from the treadmill, the belt could move already. Then only a person starts it.
            s.hold();
        }
    }

    /// The next speed on the way to another one. A belt over its highest speed goes there at once.
    fn toward(&self, wish: f64, from: f64) -> f64 {
        let range = self.speeds();
        let from = from.clamp(*range.start(), *range.end());
        let next = from + (wish - from).clamp(-NUDGE, NUDGE);
        if (wish - next).abs() < 0.05 {
            wish
        } else {
            (next * 10.0).round() / 10.0
        }
    }

    fn keep_speed(&mut self, wish: f64, s: &mut Session) {
        if self.asked.is_some() {
            return;
        }
        let sent = self.sent.map(|(speed, _)| speed);
        if sent != Some(wish) && self.refused != Some((s.index, wish)) {
            let soon = self.sent.is_some_and(|(_, at)| self.now - at < PART - 1e-6);
            if soon {
                return;
            }
            let next = if self.hurries == Some(s.index) {
                wish
            } else {
                self.toward(wish, sent.unwrap_or(self.speed))
            };
            (self.passed, self.sent) = (sent, Some((next, self.now)));
            return self.send(Command::Speed(next));
        }
        // Without a word from the treadmill, a speed that stays different is one that a person chose.
        let settled = |since: f64| self.now - since >= SETTLED;
        if let Some((sent, at)) = self.sent
            && (self.speed - sent).abs() >= 0.1 - 1e-6
            && settled(at)
            && settled(self.speed_since)
        {
            self.follow_hand(self.speed, s);
        }
    }
}

#[cfg(test)]
mod tests;
