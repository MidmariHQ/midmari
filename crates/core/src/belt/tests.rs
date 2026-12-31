use super::sample::Sample;
use super::*;
use crate::routine::presets;

/// A session, the rules, and a treadmill, with commands and reports between them.
struct World {
    s: Session,
    belt: Belt,
    mill: Sample,
    sent: Vec<Command>,
    /// The highest speed so far, and the one of the last look.
    fastest: f64,
}

impl World {
    fn new(name: &str) -> Self {
        let mut all = presets().into_iter();
        let mut routine = all.find(|r| r.name == name).expect("the preset exists");
        // Faster than the preset, because a fast belt needs longer to change and to stop.
        for step in routine.steps.iter_mut().filter(|step| step.name == "Fast") {
            step.speed = Some(6.0);
        }
        let mut world = Self {
            s: Session::new(routine),
            belt: Belt {
                used: true,
                ..Belt::default()
            },
            mill: Sample::default(),
            sent: Vec::new(),
            fastest: 0.0,
        };
        let report = world.mill.connect();
        world.hear(report);
        world.run(1.0);
        world
    }

    fn hear(&mut self, report: Report) {
        self.belt.hear(report, &mut self.s);
        self.pass_on();
    }

    fn pass_on(&mut self) {
        loop {
            let commands = self.belt.take();
            if commands.is_empty() {
                return;
            }
            for command in commands {
                self.sent.push(command);
                if let Some(answer) = self.mill.take(command) {
                    self.belt.hear(answer, &mut self.s);
                }
            }
        }
    }

    fn run(&mut self, secs: f64) {
        for _ in 0..(secs * 10.0).round() as u32 {
            if let Some(report) = self.mill.advance(0.1) {
                self.hear(report);
            }
            self.belt.advance(0.1, &mut self.s);
            self.pass_on();
            self.fastest = self.fastest.max(self.mill.speed);
        }
    }

    /// The button of the timer screen.
    fn press(&mut self) {
        self.s.toggle();
        self.belt.press(&self.s);
        self.belt.advance(0.0, &mut self.s);
        self.pass_on();
    }

    fn walking(name: &str) -> Self {
        let mut world = Self::new(name);
        world.press();
        world.run(20.0);
        assert!(world.mill.speed > 0.0);
        world
    }

    fn starts(&self) -> usize {
        self.sent.iter().filter(|c| **c == Command::Start).count()
    }
}

#[test]
fn the_time_of_a_step_begins_when_the_belt_moves() {
    let mut w = World::new("Interval walk");
    w.press();
    w.run(4.0);
    assert!(w.belt.holds(&w.s));
    assert_eq!((w.mill.speed, w.s.left), (0.0, 120.0));
    w.run(20.0);
    assert_eq!(w.mill.speed, 6.0);
    assert!(w.s.left < 110.0);
    assert_eq!(w.sent[..2], [Command::Start, Command::Speed(1.3)]);
    assert_eq!(w.sent.last(), Some(&Command::Speed(6.0)));
    assert_eq!(w.starts(), 1);
}

/// Runs the belt, and gives the biggest change of its speed within a second.
fn biggest_change(w: &mut World, secs: u32) -> f64 {
    let mut speeds = vec![w.mill.speed];
    for _ in 0..secs * 10 {
        w.run(0.1);
        speeds.push(w.mill.speed);
    }
    let changes = speeds.windows(11).map(|s| (s[10] - s[0]).abs());
    changes.fold(0.0, f64::max)
}

#[test]
fn the_speed_changes_little_by_little() {
    let mut w = World::new("Interval walk");
    w.press();
    while w.mill.speed == 0.0 {
        w.run(0.1);
    }
    let faster = biggest_change(&mut w, 25);
    assert!((0.8..=1.25).contains(&faster), "{faster} km/h in a second");
    assert_eq!(w.mill.speed, 6.0);
    w.run(90.0);
    let slower = biggest_change(&mut w, 25);
    assert!((0.8..=1.25).contains(&slower), "{slower} km/h in a second");
    assert_eq!((w.s.index, w.mill.speed), (1, 3.0));
}

#[test]
fn the_belt_comes_to_exactly_the_speed_of_the_step_and_never_passes_it() {
    for tenths in 11..=60 {
        let speed = f64::from(tenths) / 10.0;
        let mut w = World::new("Interval walk");
        w.s.set_speed(speed);
        w.press();
        w.run(20.0);
        assert!(w.fastest <= speed, "{} is over {speed}", w.fastest);
        assert_eq!(w.mill.speed, speed);
        assert_eq!(w.sent.last(), Some(&Command::Speed(speed)));
        // The next step is at 3 km/h, from above or from below.
        let first = w.sent.len();
        w.run(120.0);
        assert_eq!((w.s.index, w.mill.speed), (1, 3.0));
        let between = speed.min(3.0)..=speed.max(3.0);
        for command in &w.sent[first..] {
            assert!(matches!(command, Command::Speed(s) if between.contains(s)));
        }
    }
}

#[test]
fn a_stop_does_not_wait_for_a_speed_on_its_way() {
    let mut w = World::new("Interval walk");
    w.press();
    w.run(6.5);
    assert!((1.1..5.0).contains(&w.mill.speed));
    w.press();
    assert_eq!(w.sent.last(), Some(&Command::Stop));
    w.run(20.0);
    assert!(w.belt.is_still());
    assert_eq!(w.sent.last(), Some(&Command::Stop));
}

#[test]
fn a_press_changes_the_speed_at_once() {
    let mut w = World::walking("Interval walk");
    w.s.change_speed(-1, &w.belt.speeds());
    w.belt.advance(0.0, &mut w.s);
    w.pass_on();
    assert_eq!(w.sent.last(), Some(&Command::Speed(5.9)));
}

/// Some treadmills take only halves, so the speeds on the way fail and the speed of the step does not.
#[test]
fn a_treadmill_that_refuses_a_speed_on_the_way_gets_the_speed_of_the_step() {
    let mut w = World::walking("Interval walk");
    w.mill.halves = true;
    w.run(120.0);
    assert_eq!((w.s.index, w.mill.speed), (1, 3.0));
    assert_eq!((w.belt.trouble(), w.s.step().speed), (None, Some(3.0)));
}

#[test]
fn a_treadmill_that_repeats_the_speeds_of_the_app_changes_no_step() {
    let mut w = World::new("Interval walk");
    w.press();
    let (mut told, mut last) = (0, None);
    for _ in 0..300 {
        w.run(0.1);
        // The word for a speed comes when the next one is out already.
        let late = w.sent.len().saturating_sub(1);
        if late > told {
            told = late;
            if let Command::Speed(speed) = w.sent[late - 1] {
                w.hear(Report::SpeedByHand(speed));
                last = Some(speed);
            }
        }
    }
    assert!(last.is_some_and(|speed| speed < 6.0));
    assert_eq!((w.s.step().speed, w.mill.speed), (Some(6.0), 6.0));
}

#[test]
fn a_person_at_the_treadmill_ends_a_change_of_the_speed() {
    let mut w = World::new("Interval walk");
    w.press();
    w.run(6.5);
    w.mill.press_speed(1.5);
    w.hear(Report::SpeedByHand(1.5));
    w.run(20.0);
    assert_eq!((w.s.step().speed, w.mill.speed), (Some(1.5), 1.5));
}

#[test]
fn a_step_after_a_walk_changes_the_speed_without_a_warning() {
    let mut w = World::walking("Interval walk");
    w.run(100.0);
    assert_eq!(w.belt.caution(&w.s), None);
    w.run(20.0);
    assert_eq!((w.s.index, w.mill.speed), (1, 3.0));
    assert_eq!(w.starts(), 1);
}

#[test]
fn a_walk_ends_with_a_still_belt_and_its_distance() {
    let mut w = World::walking("Interval walk");
    w.run(970.0);
    assert_eq!((w.s.state, w.mill.speed), (State::Finished, 0.0));
    assert!(w.belt.is_still());
    let meters = w.s.meters();
    assert!((1100.0..1210.0).contains(&meters), "{meters} m");
}

#[test]
fn a_walk_adds_up_and_each_step_keeps_its_part() {
    let mut w = World::walking("Interval walk");
    w.run(180.0);
    let (fast, slow) = (w.s.steps[0].meters, w.s.steps[1].meters);
    assert!((180.0..=200.0).contains(&fast) && slow > 50.0);
    assert_eq!(w.s.meters(), fast + slow);
}

#[test]
fn a_notice_comes_ten_seconds_before_a_walk_that_begins_by_itself() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(1489.0);
    assert_eq!(w.belt.caution(&w.s), None);
    w.run(2.0);
    let caution = w.belt.caution(&w.s).expect("a notice");
    assert!(caution.step == 1 && !caution.pressed && (8.5..10.0).contains(&caution.secs));
    assert_eq!(w.starts(), 0);
    w.run(10.0);
    assert_eq!((w.s.index, w.starts()), (1, 1));
    w.run(600.0);
    assert!(
        w.mill.speed > 0.0,
        "the countdown does not count as the walk"
    );
    w.run(20.0);
    assert_eq!((w.s.index, w.mill.speed), (2, 0.0));
}

#[test]
fn a_skip_to_a_walk_waits_only_for_the_countdown_of_the_treadmill() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(5.0);
    w.s.skip();
    w.run(0.1);
    assert_eq!(w.starts(), 1);
    w.run(4.0);
    assert_eq!((w.mill.speed, w.s.left), (0.0, 600.0));
    let now = w.belt.caution(&w.s).map(|c| (c.step, c.secs));
    assert_eq!(now, Some((1, 0.0)));
    w.run(2.0);
    assert!(w.mill.speed > 0.0 && w.s.left < 600.0);
    assert_eq!((w.starts(), w.belt.caution(&w.s)), (1, None));
}

#[test]
fn not_yet_after_a_skip_stops_the_countdown() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(5.0);
    w.s.skip();
    w.run(2.0);
    w.belt.not_yet(&mut w.s);
    w.pass_on();
    w.run(20.0);
    let end = (w.s.state, w.s.left, w.fastest);
    assert_eq!(end, (State::Waiting, 600.0, 0.0));
}

#[test]
fn not_yet_keeps_the_belt_still() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(1495.0);
    w.belt.not_yet(&mut w.s);
    w.run(60.0);
    assert_eq!((w.s.index, w.s.state, w.starts()), (1, State::Waiting, 0));
    w.press();
    w.run(1.0);
    assert_eq!(w.starts(), 1, "your start needs no notice");
}

#[test]
fn not_yet_also_works_while_the_belt_starts() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(1502.0);
    assert_eq!(w.starts(), 1);
    w.belt.not_yet(&mut w.s);
    w.pass_on();
    w.run(20.0);
    assert_eq!((w.s.state, w.fastest), (State::Waiting, 0.0));
}

#[test]
fn a_pause_stops_the_belt_and_resume_starts_it() {
    let mut w = World::walking("Interval walk");
    let left = w.s.left;
    w.press();
    assert_eq!(w.sent.last(), Some(&Command::Stop));
    w.run(20.0);
    assert_eq!((w.mill.speed, w.s.left), (0.0, left));
    w.press();
    w.run(20.0);
    assert_eq!((w.mill.speed, w.starts()), (6.0, 2));
}

#[test]
fn a_quick_pause_and_resume_waits_for_a_still_belt() {
    let mut w = World::walking("Interval walk");
    w.press();
    w.run(0.5);
    w.press();
    w.run(2.0);
    assert_eq!(w.starts(), 1);
    w.run(20.0);
    assert_eq!((w.starts(), w.s.state), (2, State::Running));
    assert!(w.mill.speed > 0.0);
}

#[test]
fn a_pause_during_the_countdown_keeps_the_belt_still() {
    let mut w = World::new("Interval walk");
    w.press();
    w.run(2.0);
    w.press();
    w.run(20.0);
    assert_eq!(w.fastest, 0.0);
}

#[test]
fn only_a_routine_with_the_treadmill_moves_it() {
    let mut w = World::new("Training");
    w.press();
    w.run(300.0);
    assert!(w.sent.is_empty());
}

#[test]
fn a_plain_timer_keeps_its_speeds_and_moves_nothing() {
    let mut w = World::new("Interval walk");
    w.belt.run_without();
    w.press();
    w.run(130.0);
    assert!(w.sent.is_empty());
    assert_eq!((w.s.index, w.s.step().speed), (1, Some(3.0)));
}

#[test]
fn a_person_can_walk_without_a_session() {
    let mut w = World::new("Interval walk");
    w.mill.press_start();
    w.run(30.0);
    assert!(w.mill.speed > 0.0 && w.sent.is_empty());
    assert_eq!((w.s.state, w.s.meters()), (State::Ready, 0.0));
}

#[test]
fn a_belt_that_moves_at_the_connection_resumes_nothing() {
    let mut w = World::walking("Interval walk");
    w.press();
    w.run(20.0);
    w.mill.speed = 3.0;
    w.mill.target = 3.0;
    let report = w.mill.connect();
    w.hear(report);
    w.run(5.0);
    assert_eq!(w.s.state, State::Paused);
}

// The rows of "Failures" in docs/treadmill.md.

#[test]
fn without_a_connection_a_walk_does_not_start() {
    for reason in [
        Reason::NotFound,
        Reason::NotAsked,
        Reason::NotAllowed,
        Reason::Off,
        Reason::InUse,
    ] {
        let mut w = World::new("Interval walk");
        w.hear(Report::Gone(reason));
        w.press();
        assert_eq!(w.belt.trouble(), Some(Trouble::NoTreadmill(reason)));
        assert_eq!(w.s.state, State::Ready);
        w.belt.run_without();
        w.press();
        w.run(10.0);
        assert!(w.s.left < 111.0 && w.sent.is_empty());
    }
}

#[test]
fn a_refused_start_keeps_the_session_ready() {
    let mut w = World::new("Interval walk");
    w.mill.refuses_start = true;
    w.press();
    w.run(1.0);
    assert_eq!(w.belt.trouble(), Some(Trouble::DidNotStart));
    assert_eq!(w.sent, [Command::Start, Command::Stop]);
    assert_eq!(w.s.state, State::Ready);
}

#[test]
fn a_belt_that_does_not_move_gets_a_stop() {
    let mut w = World::new("Interval walk");
    w.mill.stuck = true;
    w.press();
    w.run(11.0);
    assert_eq!(w.belt.trouble(), None);
    w.run(2.0);
    assert_eq!(w.belt.trouble(), Some(Trouble::DidNotStart));
    assert_eq!(w.sent[1], Command::Stop);
}

#[test]
fn a_refused_speed_waits_for_the_next_step() {
    let mut w = World::walking("Interval walk");
    w.mill.refuses_speed = true;
    w.run(110.0);
    assert_eq!(w.belt.trouble(), Some(Trouble::SpeedRefused(3.0)));
    let tries = w.sent.len();
    w.mill.refuses_speed = false;
    w.run(20.0);
    assert_eq!((w.sent.len(), w.mill.speed), (tries, 6.0));
    assert_eq!(w.s.steps[3].speed, Some(3.0), "a later round tries again");
    w.run(230.0);
    assert_eq!((w.s.index, w.mill.speed), (3, 3.0));
}

#[test]
fn a_stop_repeats_until_the_belt_is_still() {
    let mut w = World::walking("Interval walk");
    w.mill.deaf = true;
    w.press();
    w.run(10.0);
    assert_eq!(w.belt.trouble(), Some(Trouble::DoesNotStop));
    assert!(w.belt.is_blocked());
    let stops = w.sent.iter().filter(|c| **c == Command::Stop).count();
    assert!(stops >= 6, "{stops} stops");
    w.mill.deaf = false;
    w.run(15.0);
    assert_eq!((w.mill.speed, w.belt.trouble()), (0.0, None));
}

/// Walks at 8 km/h, the highest speed of the sample.
fn at_full_speed() -> World {
    let mut w = World::new("Interval walk");
    w.belt.allow(8.0);
    w.s.set_speed(8.0);
    w.press();
    w.run(30.0);
    assert_eq!(w.mill.speed, 8.0);
    w
}

#[test]
fn a_fast_belt_that_slows_down_is_no_trouble() {
    let mut w = at_full_speed();
    w.press();
    for _ in 0..200 {
        w.run(0.1);
        assert_eq!(w.belt.trouble(), None, "at {} km/h", w.mill.speed);
    }
    assert!(w.belt.is_still());
}

/// A belt can still get faster for a moment when the stop goes out.
#[test]
fn a_belt_that_gets_faster_and_then_slows_down_is_no_trouble() {
    let mut w = at_full_speed();
    // The last report before the stop is an old one.
    w.belt.speed = 1.0;
    w.press();
    for _ in 0..200 {
        w.run(0.1);
        assert_eq!(w.belt.trouble(), None, "at {} km/h", w.mill.speed);
    }
    assert!(w.belt.is_still());
}

#[test]
fn a_belt_that_slows_down_and_then_goes_on_is_trouble() {
    let mut w = at_full_speed();
    w.press();
    w.run(6.0);
    assert_eq!(w.belt.trouble(), None);
    w.mill.target = w.mill.speed;
    w.mill.deaf = true;
    w.run(7.0);
    assert!(w.mill.speed > 0.0);
    assert_eq!(w.belt.trouble(), Some(Trouble::DoesNotStop));
}

#[test]
fn a_lost_connection_pauses_then_stops_the_belt() {
    let mut w = World::walking("Interval walk");
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::Lost));
    assert_eq!(w.s.state, State::Paused);
    assert_eq!(w.belt.trouble(), Some(Trouble::Lost));
    w.press();
    w.run(5.0);
    assert_eq!(w.s.state, State::Paused, "nobody knows what the belt does");
    let report = w.mill.connect();
    w.hear(report);
    assert_eq!(w.sent.last(), Some(&Command::Stop));
    w.run(20.0);
    assert_eq!((w.mill.speed, w.starts()), (0.0, 1));
    assert_eq!(w.belt.trouble(), Some(Trouble::Back));
    w.press();
    w.run(10.0);
    assert_eq!(w.starts(), 2);
}

#[test]
fn a_person_can_say_that_the_belt_is_still() {
    let mut w = World::walking("Interval walk");
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::Lost));
    w.belt.trust_still();
    w.belt.run_without();
    w.press();
    let left = w.s.left;
    w.run(10.0);
    assert!(w.s.left < left - 9.0);
}

#[test]
fn a_speed_from_the_treadmill_holds_for_later_rounds() {
    for says_so in [true, false] {
        let mut w = World::walking("Interval walk");
        w.mill.press_speed(5.0);
        if says_so {
            w.hear(Report::SpeedByHand(5.0));
        }
        w.run(10.0);
        assert_eq!((w.mill.speed, w.s.step().speed), (5.0, Some(5.0)));
        assert_eq!(
            (w.s.steps[1].speed, w.s.steps[2].speed),
            (Some(3.0), Some(5.0))
        );
        assert_eq!(w.s.routine.steps[0].speed, Some(6.0));
    }
}

#[test]
fn a_stop_at_the_treadmill_pauses_and_a_start_there_resumes() {
    for says_so in [true, false] {
        let mut w = World::walking("Interval walk");
        w.mill.press_stop();
        if says_so {
            w.hear(Report::StoppedByHand);
        }
        w.run(20.0);
        assert_eq!(
            (w.s.state, w.mill.speed, w.starts()),
            (State::Paused, 0.0, 1)
        );
        w.mill.press_start();
        w.run(25.0);
        assert_eq!((w.s.state, w.starts()), (State::Running, 1));
        assert_eq!(w.mill.speed, 6.0);
    }
}

#[test]
fn a_lower_highest_speed_slows_the_belt_and_the_walk_goes_on() {
    let mut w = World::walking("Interval walk");
    for highest in [5.5, 5.0, 4.0] {
        w.belt.allow(highest);
        w.run(0.5);
    }
    w.run(20.0);
    assert_eq!((w.s.state, w.belt.trouble()), (State::Running, None));
    assert!((w.mill.speed - 4.0).abs() < 0.05);
}

#[test]
fn a_lower_highest_speed_while_the_belt_gets_faster_does_not_end_the_walk() {
    let mut w = World::new("Interval walk");
    w.press();
    w.run(8.0);
    assert!(w.mill.speed > 2.0 && w.mill.speed < 6.0);
    w.belt.allow(2.0);
    w.run(10.0);
    assert_eq!((w.s.state, w.belt.trouble()), (State::Running, None));
    assert_eq!(w.mill.speed, 2.0);
}

#[test]
fn a_step_shows_the_speed_that_the_belt_takes() {
    let mut w = World::walking("Interval walk");
    w.belt.allow(4.0);
    assert_eq!(w.belt.speed_of(&w.s, 0), Some(4.0));
    assert_eq!(w.belt.speed_of(&w.s, 1), Some(3.0));
    let speeds = w.belt.speeds();
    assert!(w.s.change_speed(-1, &speeds));
    assert_eq!(w.belt.speed_of(&w.s, 0), Some(3.9), "one press changes it");
    w.belt.run_without();
    assert_eq!(w.belt.speed_of(&w.s, 2), Some(3.9));
}

#[test]
fn a_belt_that_does_not_slow_down_to_a_lower_highest_speed_gets_a_stop() {
    let mut w = World::walking("Interval walk");
    w.belt.allow(4.0);
    for _ in 0..24 {
        w.belt.hear(
            Report::Moves {
                speed: 6.0,
                meters: None,
            },
            &mut w.s,
        );
        w.belt.advance(0.5, &mut w.s);
    }
    assert_eq!(w.belt.trouble(), Some(Trouble::TooFast));
    assert_eq!(w.s.state, State::Paused);
    assert!(w.belt.take().contains(&Command::Stop));
}

#[test]
fn a_belt_over_the_highest_speed_gets_a_stop() {
    let mut w = World::walking("Interval walk");
    w.mill.press_speed(7.0);
    w.run(20.0);
    assert_eq!(w.belt.trouble(), Some(Trouble::TooFast));
    assert_eq!((w.s.state, w.mill.speed), (State::Paused, 0.0));
}

#[test]
fn your_highest_speed_limits_each_step() {
    let mut w = World::new("Interval walk");
    w.belt.allow(4.0);
    w.press();
    w.run(300.0);
    assert_eq!(w.fastest, 4.0);
}

#[test]
fn a_treadmill_without_a_distance_still_gives_one() {
    let mut w = World::new("Interval walk");
    w.press();
    for _ in 0..400 {
        if let Some(Report::Moves { speed, .. }) = w.mill.advance(0.1) {
            w.hear(Report::Moves {
                speed,
                meters: None,
            });
        }
        w.belt.advance(0.1, &mut w.s);
        w.pass_on();
    }
    let meters = w.s.meters();
    assert!((40.0..60.0).contains(&meters), "{meters} m");
}

#[test]
fn a_new_failure_replaces_the_reason_of_the_last_one() {
    let mut w = World::new("Interval walk");
    w.hear(Report::Gone(Reason::NotFound));
    w.press();
    w.hear(Report::Gone(Reason::InUse));
    assert_eq!(w.belt.trouble(), Some(Trouble::NoTreadmill(Reason::InUse)));
}

#[test]
fn a_belt_that_moves_after_its_stop_is_stopped_and_not_followed() {
    // The treadmill counts down for longer than the rules wait for a still belt.
    let mut w = World::new("Interval walk");
    w.press();
    w.run(1.0);
    w.press();
    w.run(8.0);
    assert!(w.belt.is_still());
    w.mill.press_start();
    w.run(6.0);
    assert_eq!(w.sent.last(), Some(&Command::Stop));
    w.run(10.0);
    assert_eq!((w.s.state, w.mill.speed), (State::Paused, 0.0));
    assert!(w.fastest <= 1.0, "it reached {} km/h", w.fastest);
}

#[test]
fn a_connection_that_returns_during_the_countdown_stops_the_belt() {
    let mut w = World::new("Interval walk");
    w.mill.stubborn = true;
    w.press();
    w.run(1.0);
    w.hear(Report::Gone(Reason::Lost));
    let report = w.mill.connect();
    w.hear(report);
    w.run(20.0);
    assert_eq!((w.s.state, w.mill.speed), (State::Paused, 0.0));
    assert!(w.fastest <= 1.0, "it reached {} km/h", w.fastest);
}

#[test]
fn a_belt_that_still_moves_cannot_be_called_still_after_the_connection_returns() {
    let mut w = World::walking("Interval walk");
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::Lost));
    let report = w.mill.connect();
    w.hear(report);
    w.run(1.0);
    w.belt.trust_still();
    assert!(!w.belt.is_still());
    w.run(20.0);
    assert_eq!((w.s.state, w.mill.speed), (State::Paused, 0.0));
}

/// The belt stops already, so the message changes nothing. The session decides, at every speed.
#[test]
fn a_stopped_message_while_the_app_stops_the_belt_changes_nothing() {
    for wait in [0.0, 4.0, 9.0] {
        let mut w = World::walking("Interval walk");
        w.press();
        w.run(0.5);
        w.press();
        w.run(wait);
        w.hear(Report::StoppedByHand);
        w.run(30.0);
        assert_eq!((w.s.state, w.starts()), (State::Running, 2));
        assert!(w.mill.speed > 0.0);
    }
}

/// A person walks beside their work, and ends that at the treadmill.
#[test]
fn a_stop_at_the_treadmill_does_not_pause_the_work() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(5.0);
    w.mill.press_start();
    w.run(10.0);
    assert!(w.mill.speed > 0.0);
    w.mill.press_stop();
    w.hear(Report::StoppedByHand);
    w.run(20.0);
    assert_eq!((w.s.state, w.mill.speed), (State::Running, 0.0));
}

#[test]
fn an_echo_of_our_stop_does_not_pause_the_work_after_a_walk() {
    let mut w = World::walking("Interval walk");
    w.s.steps[1].speed = None;
    w.run(106.0);
    assert_eq!((w.s.index, w.sent.last()), (1, Some(&Command::Stop)));
    w.hear(Report::StoppedByHand);
    assert_eq!(w.s.state, State::Running);
}

#[test]
fn a_skip_from_a_pause_to_a_walk_starts_the_belt_at_once() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(5.0);
    w.press();
    w.s.skip();
    w.run(1.0);
    assert_eq!((w.s.state, w.starts()), (State::Running, 1));
}

#[test]
fn a_skip_starts_no_walk_while_nobody_knows_what_the_belt_does() {
    let mut w = World::walking("Interval walk");
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::Lost));
    w.s.skip();
    w.run(30.0);
    assert_eq!((w.s.state, w.starts()), (State::Paused, 1));
}

/// A walk, and two skips while the belt still slows down after it. The next step is a walk again.
fn skipped_to_the_next_walk() -> World {
    let mut w = World::new("Work and walk");
    w.press();
    w.s.skip();
    w.run(30.0);
    assert!(w.mill.speed > 0.0);
    w.s.skip();
    w.run(1.0);
    assert_eq!(w.sent.last(), Some(&Command::Stop));
    w.s.skip();
    w.run(1.0);
    w
}

#[test]
fn an_echo_of_our_stop_does_not_pause_the_next_walk() {
    let mut w = skipped_to_the_next_walk();
    w.hear(Report::StoppedByHand);
    assert_eq!((w.s.state, w.starts()), (State::Running, 1));
    w.run(30.0);
    assert_eq!((w.starts(), w.s.state), (2, State::Running));
    assert!(w.mill.speed > 0.0);
}

/// Runs until the belt gets another start.
fn run_to_the_next_start(w: &mut World) {
    for _ in 0..200 {
        if w.starts() < 2 {
            w.run(0.1);
        }
    }
    assert_eq!((w.starts(), w.s.state), (2, State::Running));
}

/// A real treadmill calls one stop of the app a stop by a person up to three times, a second apart. The last one can come
/// when the belt counts down again.
#[test]
fn a_treadmill_that_repeats_the_echo_does_not_pause_the_next_walk() {
    let mut w = skipped_to_the_next_walk();
    while w.belt.speed() > 0.1 {
        w.run(0.1);
    }
    w.hear(Report::StoppedByHand);
    w.run(0.9);
    w.hear(Report::StoppedByHand);
    assert_eq!(w.s.state, State::Running);
    run_to_the_next_start(&mut w);
    w.hear(Report::StoppedByHand);
    w.run(20.0);
    assert_eq!((w.s.state, w.starts()), (State::Running, 2));
    assert!(w.mill.speed > 0.0);
}

/// A person who presses start while the app connects.
fn started_before_the_connection() -> World {
    let mut w = World::new("Interval walk");
    w.belt.unlink();
    w.belt.dial();
    w.s.toggle();
    w.belt.press(&w.s);
    let report = w.mill.connect();
    w.hear(report);
    assert_eq!((w.s.state, w.starts()), (State::Running, 1));
    w
}

/// The treadmill repeats the stop of the phone that had it before to the one that connects next.
#[test]
fn an_echo_of_a_stop_from_another_device_does_not_pause_the_walk() {
    let mut w = started_before_the_connection();
    w.hear(Report::StoppedByHand);
    w.run(1.5);
    w.hear(Report::StoppedByHand);
    w.run(20.0);
    assert_eq!((w.s.state, w.starts()), (State::Running, 1));
    assert!(w.mill.speed > 0.0);
}

#[test]
fn a_stop_at_the_treadmill_right_after_the_connection_keeps_the_belt_still() {
    let mut w = started_before_the_connection();
    w.run(1.0);
    w.mill.press_stop();
    w.hear(Report::StoppedByHand);
    w.run(30.0);
    assert!(w.s.state != State::Running && w.belt.is_still());
    assert_eq!((w.mill.speed, w.starts()), (0.0, 1));
}

#[test]
fn a_stop_at_the_treadmill_pauses_the_next_walk_when_the_echo_is_over() {
    let mut w = skipped_to_the_next_walk();
    run_to_the_next_start(&mut w);
    w.run(3.5);
    assert_eq!(w.mill.speed, 0.0, "the treadmill counts down");
    w.hear(Report::StoppedByHand);
    w.run(30.0);
    assert_eq!((w.s.state, w.starts()), (State::Paused, 2));
    assert_eq!(w.mill.speed, 0.0);
}

#[test]
fn the_safety_key_pauses_the_next_walk_also_during_the_echo() {
    let mut w = skipped_to_the_next_walk();
    run_to_the_next_start(&mut w);
    w.hear(Report::SafetyKey);
    w.run(30.0);
    assert_eq!((w.s.state, w.mill.speed), (State::Paused, 0.0));
}

#[test]
fn a_late_look_does_not_count_as_a_failed_start() {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(1495.0);
    w.belt.advance(12.0, &mut w.s);
    w.pass_on();
    assert_eq!((w.s.index, w.starts(), w.belt.trouble()), (1, 1, None));
    assert_eq!((w.mill.speed, w.s.left), (0.0, 600.0));
    assert!(w.belt.caution(&w.s).is_some());
    w.run(10.0);
    assert!(w.mill.speed > 0.0);
}

#[test]
fn after_a_connection_only_a_report_says_that_the_belt_is_still() {
    let mut w = World::new("Interval walk");
    w.press();
    w.run(1.0);
    w.hear(Report::Gone(Reason::Lost));
    w.hear(Report::Connected(1.0..=8.0));
    // No report arrives.
    for _ in 0..100 {
        w.belt.advance(0.1, &mut w.s);
    }
    assert!(!w.belt.is_still());
    assert_eq!(w.belt.trouble(), Some(Trouble::Lost));
}

#[test]
fn a_lost_connection_adds_no_distance_and_keeps_its_warning() {
    let mut w = World::walking("Interval walk");
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::Lost));
    let meters = w.s.meters();
    w.run(60.0);
    assert_eq!(w.s.meters(), meters);
    w.belt.run_without();
    assert_eq!(w.belt.trouble(), Some(Trouble::Lost));
}

#[test]
fn sleep_during_a_walk_waits_for_the_person() {
    let mut w = World::walking("Interval walk");
    w.s.pause();
    w.belt.advance(0.0, &mut w.s);
    w.pass_on();
    // An hour passes, and the computer is awake for a while before anyone answers.
    w.belt.advance(3600.0, &mut w.s);
    w.run(60.0);
    assert_eq!((w.s.state, w.starts()), (State::Paused, 1));
}

/// Work for 25 minutes, and a connection that goes away while the belt is still.
fn lost_during_work(left: f64) -> World {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(1500.0 - left);
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::Lost));
    assert_eq!((w.s.state, w.belt.trouble()), (State::Running, None));
    w
}

fn connect(w: &mut World) {
    let report = w.mill.connect();
    w.hear(report);
}

#[test]
fn a_connection_that_returns_during_work_leads_to_the_next_walk() {
    let mut w = lost_during_work(60.0);
    w.run(20.0);
    connect(&mut w);
    w.run(29.0);
    assert_eq!(w.belt.caution(&w.s), None);
    w.run(10.0);
    assert!(w.belt.caution(&w.s).is_some());
    assert_eq!(w.starts(), 0);
    w.run(20.0);
    assert_eq!((w.s.index, w.s.state, w.starts()), (1, State::Running, 1));
}

#[test]
fn a_connection_that_returns_late_does_not_delay_the_walk() {
    let mut w = lost_during_work(8.0);
    w.run(4.0);
    connect(&mut w);
    w.run(3.0);
    assert_eq!((w.s.index, w.starts()), (0, 0));
    w.run(2.0);
    assert_eq!((w.s.index, w.starts()), (1, 1));
}

#[test]
fn a_treadmill_that_says_nothing_after_the_connection_waits_for_the_person() {
    let mut w = lost_during_work(30.0);
    w.hear(Report::Connected(1.0..=8.0));
    w.run(60.0);
    assert_eq!((w.s.index, w.s.state, w.starts()), (1, State::Waiting, 0));
    assert_eq!(w.belt.caution(&w.s), None);
}

#[test]
fn a_connection_that_returns_after_the_walk_began_waits_for_the_person() {
    let mut w = lost_during_work(5.0);
    w.run(10.0);
    assert_eq!((w.s.index, w.s.state), (1, State::Waiting));
    connect(&mut w);
    w.run(60.0);
    assert_eq!((w.s.state, w.starts()), (State::Waiting, 0));
}

#[test]
fn a_belt_that_a_person_started_meanwhile_gets_no_start() {
    let mut w = lost_during_work(30.0);
    w.mill.press_start();
    w.run(10.0);
    connect(&mut w);
    w.run(60.0);
    assert_eq!((w.s.index, w.starts()), (1, 0));
}

#[test]
fn the_app_connects_again_while_a_session_works_with_a_still_belt() {
    let mut w = lost_during_work(600.0);
    assert!(!w.belt.wants_connection(&w.s), "not at once");
    w.run(10.0);
    assert!(w.belt.wants_connection(&w.s));
    assert!(!w.belt.wants_connection(&w.s), "one try at a time");
    w.run(20.0);
    w.hear(Report::Gone(Reason::NotFound));
    w.run(10.0);
    assert!(
        w.belt.wants_connection(&w.s),
        "each failure leads to a new try"
    );
    connect(&mut w);
    w.run(60.0);
    assert!(!w.belt.wants_connection(&w.s));
}

#[test]
fn the_app_does_not_look_for_a_treadmill_that_nobody_needs() {
    let tried = |change: fn(&mut World)| {
        let mut w = lost_during_work(600.0);
        change(&mut w);
        w.run(20.0);
        w.belt.wants_connection(&w.s)
    };
    assert!(!tried(|w| w.press()), "a pause");
    assert!(!tried(|w| w.belt.run_without()), "a plain timer");
    assert!(!tried(|w| w.hear(Report::Gone(Reason::NotAllowed))));
    assert!(!tried(|w| w.hear(Report::Gone(Reason::Off))));
    let mut w = World::walking("Interval walk");
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::Lost));
    w.run(20.0);
    assert!(
        !w.belt.wants_connection(&w.s),
        "its own connection looks for a belt that moved"
    );
}

/// The app of a person who chose a walk and pressed start before the treadmill was connected.
fn pressed_before_the_connection() -> World {
    let mut w = World::new("Interval walk");
    w.mill.cut = true;
    w.hear(Report::Gone(Reason::NotFound));
    w.belt.dial();
    w.press();
    w
}

#[test]
fn one_press_is_enough_while_the_app_still_connects() {
    let mut w = pressed_before_the_connection();
    w.run(5.0);
    assert_eq!((w.s.state, w.s.left), (State::Running, 120.0));
    assert!(matches!(w.belt.trouble(), Some(Trouble::NoTreadmill(_))));
    connect(&mut w);
    w.run(10.0);
    assert_eq!((w.starts(), w.belt.trouble()), (1, None));
    assert!(w.mill.speed > 0.0);
}

#[test]
fn a_connection_that_takes_long_starts_the_belt_too() {
    let mut w = pressed_before_the_connection();
    w.run(15.0);
    connect(&mut w);
    w.run(2.0);
    assert!(w.belt.caution(&w.s).is_some_and(|c| c.pressed));
    assert_eq!((w.starts(), w.s.left), (1, 120.0));
}

#[test]
fn a_connection_that_fails_gives_the_start_back() {
    let mut w = pressed_before_the_connection();
    w.run(5.0);
    w.hear(Report::Gone(Reason::InUse));
    assert_eq!(w.s.state, State::Ready);
    assert_eq!(w.belt.trouble(), Some(Trouble::NoTreadmill(Reason::InUse)));
    connect(&mut w);
    w.run(20.0);
    assert_eq!(w.starts(), 0, "a failed start needs a new press");
}

#[test]
fn a_pause_while_the_app_connects_takes_the_start_back() {
    let mut w = pressed_before_the_connection();
    w.press();
    connect(&mut w);
    w.run(20.0);
    assert_eq!((w.s.state, w.starts()), (State::Paused, 0));
}

/// A pause, a resume while the belt slows down, and the moment before the belt is still.
fn resumed_while_the_belt_slows_down() -> World {
    let mut w = World::walking("Interval walk");
    w.press();
    w.run(3.0);
    w.press();
    while w.belt.speed() > 0.3 {
        w.run(0.1);
    }
    w
}

#[test]
fn an_echo_of_our_stop_does_not_take_a_resume_back() {
    let mut w = resumed_while_the_belt_slows_down();
    w.hear(Report::StoppedByHand);
    w.run(20.0);
    assert_eq!((w.s.state, w.starts()), (State::Running, 2));
    assert!(w.mill.speed > 0.0);
}

#[test]
fn a_repeated_echo_does_not_take_a_resume_back() {
    let mut w = resumed_while_the_belt_slows_down();
    w.hear(Report::StoppedByHand);
    w.run(0.9);
    w.hear(Report::StoppedByHand);
    w.run(20.0);
    assert_eq!((w.s.state, w.starts()), (State::Running, 2));
}

#[test]
fn the_safety_key_always_takes_a_resume_back() {
    let mut w = resumed_while_the_belt_slows_down();
    w.hear(Report::SafetyKey);
    w.run(20.0);
    assert_eq!((w.s.state, w.starts()), (State::Paused, 1));
}

#[test]
fn one_resume_is_enough_after_a_stop_at_the_treadmill() {
    let mut w = World::walking("Interval walk");
    w.mill.press_stop();
    while w.belt.speed() > 0.3 {
        w.run(0.1);
    }
    w.hear(Report::StoppedByHand);
    assert_eq!(w.s.state, State::Paused);
    w.press();
    // The treadmill calls the stop of the app one by a person too.
    w.hear(Report::StoppedByHand);
    w.run(20.0);
    assert_eq!((w.s.state, w.starts()), (State::Running, 2));
}

#[test]
fn a_walk_pauses_when_the_app_leaves_the_screen() {
    let mut w = World::walking("Interval walk");
    let left = w.s.left;
    assert!(w.belt.leave(&mut w.s));
    w.pass_on();
    assert_eq!(w.sent.last(), Some(&Command::Stop));
    w.run(600.0);
    assert_eq!((w.mill.speed, w.starts()), (0.0, 1));
    w.belt.come_back(&mut w.s);
    w.run(60.0);
    assert_eq!((w.s.state, w.s.left), (State::Paused, left));
    assert_eq!((w.mill.speed, w.starts()), (0.0, 1));
    w.press();
    w.run(20.0);
    assert_eq!((w.mill.speed, w.starts()), (6.0, 2));
}

#[test]
fn a_belt_that_nobody_watched_for_a_while_stops_without_a_warning() {
    let mut w = World::walking("Interval walk");
    // The system held the app, so the time comes at once, and the belt went on.
    w.belt.miss(45.0);
    assert!(w.belt.leave(&mut w.s));
    w.belt.advance(0.0, &mut w.s);
    w.pass_on();
    assert_eq!(w.sent.last(), Some(&Command::Stop));
    w.run(20.0);
    assert_eq!((w.mill.speed, w.belt.trouble()), (0.0, None));
    assert_eq!(w.s.state, State::Paused);
}

#[test]
fn a_belt_that_counts_down_stays_still_when_the_app_leaves() {
    let mut w = World::new("Interval walk");
    w.press();
    w.run(2.0);
    w.belt.leave(&mut w.s);
    w.pass_on();
    w.run(60.0);
    assert_eq!((w.fastest, w.s.state), (0.0, State::Paused));
}

/// Runs "Work and walk" into the work before its first walk, and gives the place of that walk.
fn before_a_walk() -> (World, usize) {
    let mut w = World::new("Work and walk");
    w.press();
    w.run(1.0);
    while w.s.steps[w.s.index + 1].speed.is_none() {
        w.s.skip();
    }
    assert!(w.s.step().speed.is_none() && w.s.state == State::Running);
    let walk = w.s.index + 1;
    (w, walk)
}

/// Android can hold the app for the whole time, and then all of it comes at once.
#[test]
fn a_walk_waits_when_its_time_comes_while_the_app_is_away() {
    for at_once in [false, true] {
        let (mut w, walk) = before_a_walk();
        assert!(!w.belt.leave(&mut w.s), "the work goes on");
        let long = w.s.left + 600.0;
        if at_once {
            w.belt.advance(long, &mut w.s);
            w.pass_on();
        } else {
            w.run(long);
        }
        w.belt.come_back(&mut w.s);
        w.run(60.0);
        assert_eq!((w.s.index, w.s.state), (walk, State::Waiting));
        assert_eq!((w.fastest, w.starts()), (0.0, 0));
        w.press();
        w.run(20.0);
        assert!(w.mill.speed > 0.0);
    }
}

#[test]
fn a_walk_begins_by_itself_only_when_the_person_sees_its_notice() {
    for (left, waits) in [(60.0, false), (5.0, true)] {
        let (mut w, walk) = before_a_walk();
        w.belt.leave(&mut w.s);
        w.run(w.s.left - left);
        w.belt.come_back(&mut w.s);
        assert_eq!(w.s.steps[walk].waits, waits);
        w.run(left + 20.0);
        assert_eq!(w.mill.speed > 0.0, !waits);
    }
}

#[test]
fn a_start_at_the_treadmill_resumes_nothing_while_the_app_is_away() {
    let mut w = World::walking("Interval walk");
    w.belt.leave(&mut w.s);
    w.pass_on();
    w.run(30.0);
    for speed in [1.0, 2.0] {
        w.hear(Report::Moves {
            speed,
            meters: None,
        });
    }
    assert_eq!((w.s.state, w.starts()), (State::Paused, 1));
}

#[test]
fn a_belt_that_the_app_left_moving_gets_a_stop_before_anything_else() {
    let mut w = World::new("Interval walk");
    w.belt = Belt {
        used: true,
        ..Belt::default()
    };
    (w.mill.speed, w.mill.target) = (3.0, 3.0);
    w.belt.doubt();
    w.press();
    w.run(5.0);
    assert!(w.belt.is_blocked() && w.starts() == 0);
    let report = w.mill.connect();
    w.hear(report);
    assert_eq!(w.sent, [Command::Stop]);
    w.run(20.0);
    assert_eq!((w.mill.speed, w.starts()), (0.0, 0));
    assert!(w.belt.is_still());
    assert_eq!(w.belt.trouble(), Some(Trouble::Back));
    assert_eq!(w.s.state, State::Paused);
}

#[test]
fn a_belt_is_still_within_its_time_to_stop() {
    for speed in [1.0, 3.0, 6.0, 8.0] {
        let mut mill = Sample::default();
        (mill.speed, mill.target) = (speed, speed);
        mill.take(Command::Stop);
        mill.advance(time_to_stop(speed));
        assert_eq!(mill.speed, 0.0, "from {speed} km/h");
    }
}
