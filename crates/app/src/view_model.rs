//! Turns a session into the plain values that the window shows.

use crate::words::{self, decimal, name, tr};
use crate::{ArcData, Blocks, DayBlock, HourMark, Pose, RingPaths, Role};
use midmari_adapters::platform::{Live, Round};
use midmari_core::belt::Belt;
use midmari_core::planner::{Gap, Taken};
use midmari_core::routine::{Category, Kind};
use midmari_core::session::{Session, State, Step};
use slint::{Model, ModelRc, SharedString, VecModel};
use std::fmt::Write;

/// Room for the round ends of two arcs, and a gap between them.
const GAP: f64 = 6.0;
const MIN_ARC: f64 = 5.7;

pub struct RingView {
    pub arcs: Vec<ArcData>,
    pub dot: f64,
    pub dot_from: f64,
    pub dot_to: f64,
}

pub fn role(kind: Kind) -> Role {
    match kind {
        Kind::Prepare => Role::Prepare,
        Kind::Focus => Role::Focus,
        Kind::Rest => Role::Rest,
    }
}

/// The fastest walk, in km/h. Above it, Hexa runs.
const WALK_TO: f64 = 5.0;

/// Hexa does what the person does: it works, studies, trains, or rests. In a step with a speed, it walks or runs.
pub fn pose(s: &Session, speed: Option<f64>) -> Pose {
    match (s.state, s.step().kind, s.routine.category) {
        (State::Finished, ..) => Pose::Cheers,
        (State::Ready | State::Waiting, ..) | (_, Kind::Prepare, _) => Pose::Waves,
        _ if speed.is_some_and(|speed| speed > WALK_TO) => Pose::Runs,
        _ if speed.is_some() => Pose::Walks,
        (_, Kind::Rest, _) => Pose::Rests,
        (_, Kind::Focus, Category::Work) => Pose::Works,
        (_, Kind::Focus, Category::Study) => Pose::Studies,
        (_, Kind::Focus, Category::Training) => Pose::Trains,
    }
}

/// More dots than this in a row are too small to see.
const MOST_DOTS: usize = 24;

/// The dots for the rounds, one for each. None stand for one round, or for too many.
pub fn dots(s: &Session) -> usize {
    let rounds = s.routine.rounds;
    if (2..=MOST_DOTS).contains(&rounds) {
        rounds
    } else {
        0
    }
}

/// The start and the end of an arc for each length, in degrees from the top.
fn arcs(secs: &[f64], gap: f64) -> Vec<(f64, f64)> {
    let gap = if secs.len() > 1 { gap } else { 0.0 };
    let free = 360.0 - gap * secs.len() as f64;
    let sum: f64 = secs.iter().sum();
    let wide: Vec<f64> = secs.iter().map(|s| (s / sum * free).max(MIN_ARC)).collect();
    let fit = free / wide.iter().sum::<f64>();
    let mut from = gap / 2.0;
    wide.into_iter()
        .map(|width| {
            let arc = (from, (from + width * fit).min(359.99));
            from = arc.1 + gap;
            arc
        })
        .collect()
}

/// One arc for each step of the current round. The dots show the rounds.
pub fn ring(s: &Session) -> RingView {
    let shown: Vec<usize> = (0..s.steps.len())
        .filter(|&k| s.steps[k].round == s.step().round)
        .collect();
    let secs: Vec<f64> = shown.iter().map(|&k| s.steps[k].secs).collect();
    let mut out = RingView {
        arcs: Vec::new(),
        dot: 0.0,
        dot_from: 0.0,
        dot_to: 0.0,
    };
    for (&k, (from, to)) in shown.iter().zip(arcs(&secs, GAP)) {
        if k == s.index {
            out.dot = from + (to - from) * (1.0 - s.left / s.steps[k].secs);
            (out.dot_from, out.dot_to) = (from, to);
        }
        out.arcs.push(ArcData {
            from: from as f32,
            to: to as f32,
            role: role(s.steps[k].kind),
            done: k < s.index,
            current: k == s.index,
        });
    }
    out
}

/// The round that ran last, as a small ring. A step that starts after `done` seconds did not run.
pub fn paths(steps: &[Step], done: f64) -> RingPaths {
    let mut start = 0.0;
    let mut shown: Vec<(&Step, bool)> = Vec::new();
    for step in steps {
        let ran = start < done;
        if ran
            && shown
                .last()
                .is_some_and(|(last, _)| last.round != step.round)
        {
            shown.clear();
        }
        if shown
            .last()
            .is_none_or(|(last, _)| last.round == step.round)
        {
            shown.push((step, ran));
        }
        start += step.secs;
    }
    let secs: Vec<f64> = shown.iter().map(|(s, _)| s.secs).collect();
    let mut out = [const { String::new() }; 4];
    for ((step, ran), (from, to)) in shown.into_iter().zip(arcs(&secs, 3.0)) {
        let at = |degrees: f64| {
            let a = (degrees - 90.0).to_radians();
            (50.0 + 44.0 * a.cos(), 50.0 + 44.0 * a.sin())
        };
        let path = &mut out[match (ran, step.kind) {
            (false, _) => 3,
            (true, Kind::Focus) => 0,
            (true, Kind::Rest) => 1,
            (true, Kind::Prepare) => 2,
        }];
        let ((x1, y1), (x2, y2)) = (at(from), at(to));
        let long = u8::from(to - from > 180.0);
        let _ = write!(path, "M{x1:.2} {y1:.2}A44 44 0 {long} 1 {x2:.2} {y2:.2}");
    }
    let [focus, rest, prepare, open] = out.map(SharedString::from);
    RingPaths {
        focus,
        rest,
        prepare,
        open,
    }
}

/// Three closed lines around the ring. The drift is slow, so a few pictures a second look smooth.
pub fn waves(phase: f64) -> [String; 3] {
    [0.0, 1.0, 2.0].map(|line| {
        let mut path = String::with_capacity(900);
        for k in 0..72 {
            let a = f64::from(k) * std::f64::consts::TAU / 72.0;
            let wave = 0.012 * (a * 2.0 + phase + line * 1.7).sin()
                + 0.009 * (a * 3.0 - phase * 1.4 + line).sin();
            let r = 42.5 * (1.05 + line * 0.024 + wave);
            let (x, y) = (50.0 + a.cos() * r, 50.0 + a.sin() * r);
            let _ = write!(path, "{}{x:.2} {y:.2}", if k == 0 { 'M' } else { 'L' });
        }
        path + "Z"
    })
}

const LAP: f64 = 400.0;

/// A place on the track, in a drawing of 212 by 100. Meter 0 is at the end of the lower straight.
fn on_track(meters: f64) -> (f64, f64) {
    const BEND: f64 = 44.0;
    const HALF: f64 = 56.0;
    let bend = std::f64::consts::PI * BEND;
    let mut q = meters.rem_euclid(LAP) / LAP * (4.0 * HALF + 2.0 * bend);
    if q < bend {
        let t = std::f64::consts::FRAC_PI_2 - q / BEND;
        return (106.0 + HALF + BEND * t.cos(), 50.0 + BEND * t.sin());
    }
    q -= bend;
    if q < 2.0 * HALF {
        return (106.0 + HALF - q, 50.0 - BEND);
    }
    q -= 2.0 * HALF;
    if q < bend {
        let t = -std::f64::consts::FRAC_PI_2 - q / BEND;
        return (106.0 - HALF + BEND * t.cos(), 50.0 + BEND * t.sin());
    }
    (106.0 - HALF + q - bend, 50.0 + BEND)
}

/// Adds the marks between two places of a lap. There is one mark for each 10 m, with a gap of 4 m.
fn add_marks(path: &mut String, from: f64, to: f64) {
    for k in 0..40 {
        let start = f64::from(k) * 10.0 + 2.0;
        let (a, b) = (start.max(from), (start + 6.0).min(to));
        if b - a > 0.05 {
            let ((x1, y1), (x2, y2)) = (on_track(a), on_track(b));
            let _ = write!(path, "M{x1:.1} {y1:.1}L{x2:.1} {y2:.1}");
        }
    }
}

/// Every mark of a lap.
pub fn marks() -> String {
    let mut path = String::new();
    add_marks(&mut path, 0.0, LAP);
    path
}

/// The marks behind you in this lap, as one path for focus and one for rest.
pub fn lap(walked: impl IntoIterator<Item = (Kind, f64)> + Clone) -> [String; 2] {
    let total: f64 = walked.clone().into_iter().map(|w| w.1).sum();
    let start = (total / LAP).floor() * LAP;
    let mut paths = [String::new(), String::new()];
    let mut from = 0.0;
    for (kind, meters) in walked {
        let to = from + meters;
        let path = &mut paths[usize::from(kind == Kind::Rest)];
        add_marks(path, from - start, to - start);
        from = to;
    }
    paths
}

pub fn digits(secs: f64) -> [String; 4] {
    let t = (secs - 1e-6).ceil().max(0.0) as u64;
    [t / 600, t / 60 % 10, t % 60 / 10, t % 10].map(|d| d.to_string())
}

pub fn short(secs: f64) -> String {
    let [a, b, c, d] = digits(secs);
    format!("{a}{b}:{c}{d}")
}

pub fn span(secs: f64) -> SharedString {
    match (secs / 60.0).round() as u64 {
        _ if secs < 60.0 => tr!("{0} s", secs.round()),
        m if m < 60 => tr!("{0} min", m),
        m if m % 60 == 0 => tr!("{0} h", m / 60),
        m => tr!("{0} h {1} min", m / 60, m % 60),
    }
}

/// A length with its seconds, when it is short enough for them to matter.
pub fn exact(secs: f64) -> SharedString {
    if secs % 60.0 == 0.0 || secs >= 3600.0 {
        return span(secs);
    }
    tr!("{0} min", short(secs).trim_start_matches('0'))
}

pub fn distance(meters: f64) -> SharedString {
    if meters < 1000.0 {
        tr!("{0} m", format!("{meters:.0}"))
    } else {
        tr!("{0} km", decimal(meters / 1000.0))
    }
}

/// Reads minutes, or minutes and seconds, such as "2" or "2:30".
pub fn parse_length(text: &str) -> Option<f64> {
    let (minutes, secs) = text.trim().split_once(':').unwrap_or((text.trim(), "0"));
    let (minutes, secs): (u32, u32) = (minutes.parse().ok()?, secs.parse().ok()?);
    (minutes < 1000 && secs < 60).then(|| f64::from(minutes * 60 + secs))
}

/// Changes only the rows that differ, so a control keeps the focus while its row changes.
pub fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    while model.row_count() > rows.len() {
        model.remove(model.row_count() - 1);
    }
    for (k, row) in rows.into_iter().enumerate() {
        match model.row_data(k) {
            None => model.push(row),
            Some(old) if old != row => model.set_row_data(k, row),
            Some(_) => {}
        }
    }
}

/// Shows rows in the model that the window has already, so a control in a row keeps the focus.
pub fn refresh<T: Clone + PartialEq + 'static>(
    old: ModelRc<T>,
    rows: Vec<T>,
    set: impl FnOnce(ModelRc<T>),
) {
    match old.as_any().downcast_ref::<VecModel<T>>() {
        Some(model) => sync(model, rows),
        None => set(ModelRc::new(VecModel::from(rows))),
    }
}

/// A length of time in words, for a dialog.
pub fn length(secs: f64) -> SharedString {
    match (secs / 60.0).round() as u64 {
        0 => words::seconds(secs.round() as usize),
        m if m < 60 => words::minutes(m as usize),
        m => span(m as f64 * 60.0),
    }
}

/// What comes after the step that runs.
pub fn next_of(s: &Session, belt: &Belt) -> SharedString {
    let Some(n) = s.steps.get(s.index + 1) else {
        return tr!("Last step");
    };
    let (name, time) = (name(&n.name), short(n.secs));
    match belt.speed_of(s, s.index + 1) {
        Some(speed) => tr!("Next: {0}, {1} at {2} km/h", name, time, decimal(speed)),
        None => tr!("Next: {0}, {1}", name, time),
    }
}

/// Where the session is, for the notification that stays. Nothing without a session.
pub fn live(s: &Session, belt: &Belt) -> Option<Live> {
    // A treadmill can follow the session, and then the time can wait for the belt.
    let (walks, holds) = (belt.follows(s), belt.holds(s));
    let step = s.step();
    let next = next_of(s, belt);
    let long = match s.routine.rounds {
        1 => next.clone(),
        rounds => tr!("Round {0} of {1}. {2}", step.round, rounds, next),
    };
    let (button, beside) = match s.state {
        State::Running if holds => (tr!("Pause"), tr!("Waiting for the treadmill")),
        State::Running => (tr!("Pause"), next),
        State::Paused => (tr!("Resume"), tr!("Paused, {0} left", short(s.left))),
        State::Waiting => (tr!("Start"), tr!("Waiting for you")),
        State::Ready | State::Finished => return None,
    };
    let counts = s.state == State::Running && !holds;
    // The same steps as in the ring.
    let is_shown = |x: &&Step| x.round == step.round;
    let bar = s.steps.iter().filter(is_shown).map(|x| (x.secs, x.kind));
    let before = s.steps[..s.index].iter().filter(is_shown);
    let before = before.map(|x| x.secs).sum::<f64>() + 0.0;
    let until = before + step.secs;
    Some(Live {
        routine: name(&s.routine.name).into(),
        title: match belt.speed_of(s, s.index).filter(|_| walks) {
            Some(speed) => tr!("{0}, {1} km/h", name(&step.name), decimal(speed)).into(),
            None => name(&step.name).into(),
        },
        text: if counts { long } else { beside.clone() }.into(),
        beside: beside.into(),
        round: (s.routine.rounds > 1).then(|| Round {
            text: tr!("Round {0} of {1}", step.round, s.routine.rounds).into(),
            now: step.round,
            dots: dots(s),
        }),
        done: if counts {
            before
        } else {
            (until - s.left).max(before)
        },
        until,
        left: counts.then_some(s.left),
        runs: s.state == State::Running,
        button: button.into(),
        bar: bar.collect(),
    })
}

/// A belt that still moves after the end of its session.
pub fn live_belt(s: &Session) -> Live {
    Live {
        routine: name(&s.routine.name).into(),
        title: tr!("Stopping the treadmill").into(),
        text: tr!("Wait until it stops").into(),
        beside: tr!("Wait until it stops").into(),
        round: None,
        done: 0.0,
        until: 0.0,
        left: None,
        runs: false,
        button: String::new(),
        bar: Vec::new(),
    }
}

/// Where the session is, for a dialog.
pub fn place_of(s: &Session) -> SharedString {
    let (left, step) = (short(s.left), name(&s.step().name));
    match s.routine.rounds {
        1 => tr!("{0} left in {1}", left, step),
        rounds => tr!(
            "{0} left in {1}, round {2} of {3}",
            left,
            step,
            s.step().round,
            rounds
        ),
    }
}

pub fn clock(minutes: f64) -> String {
    let m = (minutes.round() as i64).rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Reads a time such as "14:45".
pub fn parse_clock(text: &str) -> Option<f64> {
    let (hours, minutes) = text.trim().split_once(':')?;
    let (hours, minutes): (u32, u32) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then(|| f64::from(hours * 60 + minutes))
}

/// The minutes that Today shows, and how many of them come before the session.
const DAY: f64 = 330.0;
const BEFORE: f64 = 50.0;

/// The place of a time in Today, from 0 to 1.
pub fn in_day(minutes: f64, start: f64) -> f64 {
    (minutes - start + BEFORE) / DAY
}

/// The number of a value in its list. One that is not there counts as the first.
pub fn position<T: PartialEq>(list: &[T], value: &T) -> i32 {
    list.iter().position(|x| x == value).unwrap_or(0) as i32
}

pub fn category_name(category: Category) -> SharedString {
    match category {
        Category::Training => tr!("Training"),
        Category::Work => tr!("Work"),
        Category::Study => tr!("Study"),
    }
}

/// The part of the day around a session, which starts and ends at these minutes.
pub struct Today {
    pub blocks: Vec<DayBlock>,
    pub hours: Vec<HourMark>,
    pub warning: String,
}

/// `free` is a gap after the session, with the name of a routine that fits.
pub fn today(
    name: &str,
    start: f64,
    end: f64,
    others: &[Taken],
    free: Option<(Gap, &str)>,
) -> Today {
    let block = |from: f64, to: f64, text: &str, kind| {
        // Only the part inside the picture is drawn.
        let from = in_day(from, start).max(0.0);
        DayBlock {
            top: from as f32,
            size: (in_day(to, start).min(1.0) - from) as f32,
            text: text.into(),
            note: "".into(),
            kind,
            free: 1.0,
        }
    };
    let clash = |m: &Taken| m.from < end && m.to > start;
    let first = others.iter().find(|m| clash(m));
    let mut session = block(start, end, name, Blocks::Session);
    if let Some(m) = first {
        session.free = ((m.from - start) / (end - start)).max(0.0) as f32;
    }
    let mut blocks = vec![session];
    let shown = |m: &&Taken| in_day(m.to, start) > 0.0 && in_day(m.from, start) < 1.0;
    blocks.extend(others.iter().filter(shown).map(|m| {
        block(
            m.from,
            m.to,
            &words::name(m.name),
            if clash(m) {
                Blocks::Clash
            } else {
                Blocks::Other
            },
        )
    }));
    if let Some((gap, routine)) = free.filter(|(gap, _)| in_day(gap.from, start) < 0.9) {
        let mut gap = block(gap.from, gap.to, &tr!("Free time"), Blocks::Gap);
        gap.note = tr!("{0} fits here", routine);
        blocks.push(gap);
    }
    let first_hour = ((start - BEFORE) / 60.0).ceil() as i32;
    let hours = (first_hour..first_hour + 6)
        .map(|hour| f64::from(hour) * 60.0)
        .map(|m| (m, in_day(m, start)))
        .filter(|(_, at)| (0.03..0.97).contains(at))
        .map(|(m, at)| HourMark {
            at: at as f32,
            text: clock(m).into(),
        })
        .collect();
    let warning = first.map(|m| {
        tr!(
            "This overlaps with {0} at {1}.",
            words::name(m.name),
            clock(m.from)
        )
        .into()
    });
    Today {
        blocks,
        hours,
        warning: warning.unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use midmari_core::routine::presets;

    fn session(name: &str) -> Session {
        let mut all = presets().into_iter();
        Session::new(all.find(|r| r.name == name).expect("the preset exists"))
    }

    #[test]
    fn hexa_does_what_the_person_does() {
        let mut s = session("Training");
        assert_eq!(pose(&s, None), Pose::Waves);
        s.state = State::Running;
        assert_eq!(pose(&s, None), Pose::Trains);
        assert_eq!(pose(&s, Some(WALK_TO)), Pose::Walks);
        assert_eq!(pose(&s, Some(WALK_TO + 0.1)), Pose::Runs);
        s.index += 1;
        assert_eq!(pose(&s, None), Pose::Rests);
        s.state = State::Finished;
        assert_eq!(pose(&s, Some(4.0)), Pose::Cheers);
    }

    #[test]
    fn the_ring_shows_the_steps_of_one_round() {
        let r = ring(&session("Training"));
        assert_eq!(r.arcs.len(), 2);
        let size = r.arcs[0].to - r.arcs[0].from;
        assert!(r.arcs.iter().all(|a| (a.to - a.from - size).abs() < 0.01));
    }

    #[test]
    fn the_number_of_rounds_changes_only_the_dots() {
        for routine in presets() {
            let at = |rounds| {
                let mut routine = routine.clone();
                routine.rounds = rounds;
                Session::new(routine)
            };
            let arcs = |s: &Session| {
                ring(s)
                    .arcs
                    .iter()
                    .map(|a| (a.from, a.to))
                    .collect::<Vec<_>>()
            };
            for rounds in [2, 4, 20, 24] {
                assert_eq!(arcs(&at(rounds)), arcs(&at(2)), "{}", routine.name);
                assert_eq!(dots(&at(rounds)), rounds);
            }
            assert_eq!((dots(&at(1)), dots(&at(25))), (0, 0));
        }
    }

    #[test]
    fn many_rounds_have_the_same_ring() {
        assert_eq!(ring(&session("Stretching")).arcs.len(), 2);
    }

    #[test]
    fn the_track_closes_and_turns_left() {
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1) < 0.6;
        assert!(near(on_track(0.0), (162.0, 94.0)));
        assert!(near(on_track(399.9), on_track(0.0)));
        // Counterclockwise from above: up through the right bend first.
        assert!(on_track(50.0).0 > 162.0 && on_track(50.0).1 < 94.0);
    }

    #[test]
    fn a_new_lap_starts_with_an_empty_track() {
        assert_eq!(lap([(Kind::Focus, 400.0)]), ["", ""]);
        let [focus, rest] = lap([(Kind::Focus, 300.0), (Kind::Rest, 150.0)]);
        assert!(focus.is_empty());
        assert_eq!(rest.matches('M').count(), 5);
    }

    #[test]
    fn a_mark_grows_and_keeps_the_color_of_its_step() {
        assert_eq!(marks().matches('M').count(), 40);
        assert_eq!(lap([(Kind::Focus, 2.0)]), ["", ""]);
        // The step changes at 25 m, in the middle of the third mark, so each step has a part of it.
        let [focus, rest] = lap([(Kind::Focus, 25.0), (Kind::Rest, 10.0)]);
        assert_eq!(focus.matches('M').count(), 3);
        assert_eq!(rest.matches('M').count(), 2);
    }

    fn review() -> [Taken<'static>; 1] {
        [Taken {
            from: 660.0,
            to: 705.0,
            name: "Design review",
            id: "1",
        }]
    }

    #[test]
    fn the_name_of_a_session_ends_where_a_meeting_starts() {
        // The session takes 90 minutes, and the meeting starts after 55.
        let day = today("Study", 605.0, 695.0, &review(), None);
        assert!((day.blocks[0].free - 55.0 / 90.0).abs() < 0.001);
        assert_eq!(day.warning, "This overlaps with Design review at 11:00.");
        let short = today("Training", 605.0, 621.0, &review(), None);
        assert_eq!((short.blocks[0].free, short.warning.as_str()), (1.0, ""));
    }

    #[test]
    fn today_shows_a_free_gap_only_when_it_is_near() {
        let gap = |from| Gap { from, to: 835.0 };
        let near = today(
            "Study",
            605.0,
            635.0,
            &review(),
            Some((gap(710.0), "Writing")),
        );
        let last = near.blocks.last().unwrap();
        assert_eq!(
            (last.kind, last.note.as_str()),
            (Blocks::Gap, "Writing fits here")
        );
        let far = today(
            "Study",
            300.0,
            330.0,
            &review(),
            Some((gap(710.0), "Writing")),
        );
        assert!(far.blocks.iter().all(|b| b.kind != Blocks::Gap));
    }

    #[test]
    fn a_time_of_the_clock_can_be_typed() {
        assert_eq!(
            ["14:45", " 9:05 "].map(parse_clock),
            [Some(885.0), Some(545.0)]
        );
        assert_eq!(["24:00", "9", "9:60", "x:1"].map(parse_clock), [None; 4]);
    }

    #[test]
    fn today_shows_full_hours_also_over_midnight() {
        let day = today("Training", 23.0 * 60.0, 23.5 * 60.0, &review(), None);
        let hours: Vec<_> = day.hours.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(hours, ["23:00", "00:00", "01:00", "02:00", "03:00"]);
        assert_eq!(day.blocks.len(), 1, "a meeting of the morning is not near");
    }

    #[test]
    fn a_length_uses_the_unit_that_fits() {
        let _window = crate::words::tests::english();
        assert_eq!([span(10.0), span(960.0)], ["10 s", "16 min"]);
        assert_eq!([span(7200.0), span(5400.0)], ["2 h", "1 h 30 min"]);
        assert_eq!([length(720.0), length(60.0)], ["12 minutes", "1 minute"]);
    }

    #[test]
    fn a_length_can_be_typed() {
        assert_eq!(
            ["2:30", " 25 ", "0:05"].map(parse_length),
            [Some(150.0), Some(1500.0), Some(5.0)]
        );
        assert_eq!(
            ["", "2:75", "-3", "1:2:3", "long"].map(parse_length),
            [None; 5]
        );
        assert_eq!(
            [exact(880.0), exact(960.0), exact(9540.0)],
            ["14:40 min", "16 min", "2 h 39 min"]
        );
    }

    #[test]
    fn a_small_ring_dims_what_did_not_run() {
        let s = session("Training");
        let marks = |p: &str| p.matches('M').count();
        let all = paths(&s.steps, f64::INFINITY);
        assert_eq!(
            (marks(&all.focus), marks(&all.rest), marks(&all.open)),
            (1, 1, 0)
        );
        let part = paths(&s.steps, 250.0);
        assert_eq!(
            (marks(&part.focus), marks(&part.rest), marks(&part.open)),
            (1, 0, 1)
        );
    }

    #[test]
    fn a_second_counts_until_it_is_over() {
        assert_eq!(short(119.2), "02:00");
        assert_eq!(short(119.0), "01:59");
        assert_eq!(short(5400.0), "90:00");
    }
}
