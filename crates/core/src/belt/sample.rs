//! A treadmill without hardware, for the tests and for the checks by eye. It counts down before the belt
//! moves, begins at its lowest speed, and slows down before it stops.

use super::{Command, Report};

const COUNTDOWN: f64 = 4.6;
/// How fast the belt slows down to a stop, in km/h for each second. A real one needs 12 seconds from 6 km/h to zero.
const SLOWS: f64 = 0.5;
/// How fast it goes to a new speed. A real one goes from 1 to 4 km/h in less than a second.
const JUMPS: f64 = 4.0;
const LOWEST: f64 = 1.0;
const EVERY: f64 = 0.5;

#[derive(Debug, Default)]
pub struct Sample {
    pub speed: f64,
    pub target: f64,
    meters: f64,
    countdown: Option<f64>,
    until_report: f64,
    pub refuses_start: bool,
    pub refuses_speed: bool,
    /// It takes only whole and half km/h.
    pub halves: bool,
    /// The belt does not react to a start.
    pub stuck: bool,
    /// The treadmill does not hear a stop.
    pub deaf: bool,
    /// The countdown goes on after a stop.
    pub stubborn: bool,
    /// The connection is gone. The belt goes on.
    pub cut: bool,
}

impl Sample {
    pub fn connect(&mut self) -> Report {
        self.cut = false;
        Report::Connected(LOWEST..=8.0)
    }

    pub fn take(&mut self, command: Command) -> Option<Report> {
        if self.cut || (self.deaf && command == Command::Stop) {
            return None;
        }
        let accepted = match command {
            Command::Start => !self.refuses_start,
            Command::Speed(speed) => {
                let takes = !self.halves || (speed * 2.0).fract() == 0.0;
                takes && !self.refuses_speed && self.speed > 0.0
            }
            Command::Stop => true,
        };
        if accepted {
            match command {
                Command::Start if !self.stuck => self.press_start(),
                Command::Start => {}
                Command::Speed(speed) => self.target = speed,
                Command::Stop => self.press_stop(),
            }
        }
        Some(Report::Answer { command, accepted })
    }

    /// The buttons on the treadmill.
    pub fn press_start(&mut self) {
        if self.speed == 0.0 && self.countdown.is_none() {
            self.countdown = Some(COUNTDOWN);
        }
    }

    pub fn press_stop(&mut self) {
        self.target = 0.0;
        if !self.stubborn {
            self.countdown = None;
        }
    }

    pub fn press_speed(&mut self, speed: f64) {
        self.target = speed;
    }

    /// Moves the time, and gives the report that is due.
    pub fn advance(&mut self, secs: f64) -> Option<Report> {
        if let Some(left) = &mut self.countdown {
            *left -= secs;
            if *left <= 0.0 {
                self.countdown = None;
                (self.speed, self.target, self.meters) = (LOWEST, LOWEST, 0.0);
            }
        }
        let most = secs * if self.target > 0.0 { JUMPS } else { SLOWS };
        let change = (self.target - self.speed).clamp(-most, most);
        self.speed = ((self.speed + change) * 1000.0).round() / 1000.0;
        self.meters += self.speed / 3.6 * secs;
        self.until_report -= secs;
        if self.until_report > 0.0 {
            return None;
        }
        self.until_report = EVERY;
        (!self.cut).then(|| Report::Moves {
            speed: (self.speed * 10.0).round() / 10.0,
            meters: Some(self.meters.floor()),
        })
    }
}
