//! What the lasting notification of an iPhone shows, for its Swift part. iOS can stop the app off the screen, so the
//! notification gets steps ahead of time, and each one appears by itself.

use super::{Alert, Live, Round};
use crate::phrases::phrases;
use midmari_core::routine::Kind;
use serde_json::{Value, json};

/// iOS takes 4096 bytes. The rest is for the names that iOS adds.
const ROOM: usize = 3500;

/// The steps that one drawing holds. iOS draws all of them at once, and a phone needs seconds of work for a long routine.
const MOST_STEPS: usize = 8;

/// With fewer steps than this left in the drawing, it gets new ones, if the app still runs.
const FEW_STEPS: usize = 3;

/// The seconds that the clock of the phone can differ from the one of the session.
const CLOSE: f64 = 0.5;

#[derive(Clone, PartialEq)]
struct Step {
    title: String,
    text: String,
    round: Option<Round>,
    button: String,
    kind: Kind,
    /// The steps of its round, and its place among them. The end of the session has the place after the last one.
    bar: Vec<(f64, Kind)>,
    at: usize,
    /// The seconds of the step that are over, when it stands still.
    over: f64,
    from: Option<f64>,
    to: Option<f64>,
}

/// What the notification got, with its times in seconds since 1970.
#[derive(Clone)]
pub struct State {
    routine: String,
    steps: Vec<Step>,
    /// There are more steps than the ones here.
    is_cut: bool,
    /// Whether the first button pauses now.
    runs: bool,
}

fn close(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < CLOSE,
        (a, b) => a == b,
    }
}

impl State {
    /// `now` is in seconds since 1970.
    pub fn new(live: &Live, next: &[Alert], now: f64) -> Self {
        let mut steps = vec![Step::new(live, None, now)];
        for alert in next.iter().filter(|_| live.left.is_some()) {
            let from = now + alert.after;
            let bar = steps.last().map_or(Vec::new(), |last| last.bar.clone());
            steps.push(match &alert.live {
                Some(then) => Step::new(then, Some(from), from),
                None => Step {
                    title: alert.title.clone(),
                    text: alert.text.clone(),
                    round: None,
                    button: String::new(),
                    kind: Kind::Focus,
                    at: bar.len(),
                    bar,
                    over: 0.0,
                    from: Some(from),
                    to: None,
                },
            });
        }
        let mut state = Self {
            routine: live.routine.clone(),
            steps,
            is_cut: false,
            runs: live.runs,
        };
        let words = phrases();
        // The end of the session is one more.
        let mut most = MOST_STEPS + 1;
        while state.steps.len() > most || (state.json().len() > ROOM && state.steps.len() > 2) {
            most = most.min(state.steps.len() - 1);
            state.steps.truncate(most);
            state.is_cut = true;
            // The last one stays until the app draws again.
            if let Some(last) = state.steps.last_mut() {
                last.title.clone_from(&words.goes_on);
                last.text.clone_from(&words.open_app);
                last.round = None;
                last.to = None;
            }
        }
        state
    }

    /// Whether the notification, as it got this state, shows the same as `new` now and for some steps more. A new drawing is
    /// a lot of work for the phone, so nobody asks for one that changes nothing.
    pub fn covers(&self, new: &Self, now: f64) -> bool {
        let is_over = |step: &&Step| step.from.is_none_or(|from| from < now + CLOSE);
        let at = self.steps.iter().take_while(is_over).count().max(1) - 1;
        let real = |state: &Self| state.steps.len() - usize::from(state.is_cut);
        let left = real(self).saturating_sub(at);
        if self.is_cut && left < FEW_STEPS || !self.is_cut && left != real(new) {
            return false;
        }
        // A state that stands still has no times to compare.
        self.steps[0].to.is_some()
            && new.steps[0].to.is_some()
            && self.routine == new.routine
            && self.steps[at..]
                .iter()
                .take(left)
                .zip(new.steps.iter().take(real(new)))
                .enumerate()
                .all(|(n, (old, new))| {
                    (n == 0 || close(old.from, new.from))
                        && close(old.to, new.to)
                        && (&old.bar, old.at) == (&new.bar, new.at)
                        && (&old.title, &old.text, &old.round, &old.button, old.kind)
                            == (&new.title, &new.text, &new.round, &new.button, new.kind)
                })
    }

    /// The text that Swift reads.
    pub fn json(&self) -> String {
        // Most rounds are alike, so each bar is here once.
        let mut bars: Vec<&[(f64, Kind)]> = Vec::new();
        let mut steps = Vec::new();
        for step in &self.steps {
            let known = bars.iter().position(|bar| *bar == step.bar);
            steps.push(step.json(known.unwrap_or(bars.len())));
            if known.is_none() {
                bars.push(&step.bar);
            }
        }
        let bars = bars.iter().map(|bar| {
            let parts = bar.iter().map(|&(secs, kind)| json!([secs, number(kind)]));
            Value::Array(parts.collect())
        });
        let words = phrases();
        json!({
            "routine": self.routine,
            "bars": bars.collect::<Vec<_>>(),
            "steps": steps,
            "runs": self.runs,
            "skip": words.skip,
            "mirrored": words.mirrored,
            "stop": words.stop,
        })
        .to_string()
    }
}

impl Step {
    /// `now` is when it starts, or the moment in it.
    fn new(live: &Live, from: Option<f64>, now: f64) -> Self {
        let mut end = 0.0;
        let at = live.bar.iter().position(|(secs, _)| {
            end += secs;
            end + CLOSE > live.until
        });
        let part = at.and_then(|at| live.bar.get(at));
        Self {
            title: live.title.clone(),
            text: live.beside.clone(),
            round: live.round.clone(),
            button: live.button.clone(),
            kind: part.map_or(Kind::Rest, |&(_, kind)| kind),
            bar: live.bar.clone(),
            at: at.unwrap_or(0),
            over: match (live.left, part) {
                (None, Some((secs, _))) => (live.done - live.until + secs).clamp(0.0, *secs),
                _ => 0.0,
            },
            from,
            to: live.left.map(|left| now + left),
        }
    }

    fn json(&self, bar: usize) -> Value {
        json!({
            "title": self.title,
            "text": self.text,
            "round": self.round.as_ref().map(|r| json!({ "text": r.text, "now": r.now, "dots": r.dots })),
            "button": self.button,
            "kind": number(self.kind),
            "bar": bar,
            "at": self.at,
            "over": self.over,
            "from": self.from,
            "to": self.to,
        })
    }
}

fn number(kind: Kind) -> u8 {
    match kind {
        Kind::Prepare => 0,
        Kind::Focus => 1,
        Kind::Rest => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(title: &str, done: f64, left: Option<f64>) -> Live {
        Live {
            routine: "Training".into(),
            title: title.into(),
            text: "Round 1 of 4. Next".into(),
            beside: "Next".into(),
            round: Some(Round {
                text: "Round 1 of 4".into(),
                now: 1,
                dots: 4,
            }),
            done,
            until: done + 120.0,
            left,
            runs: left.is_some(),
            button: "Pause".into(),
            bar: vec![(120.0, Kind::Focus), (120.0, Kind::Rest)],
        }
    }

    fn alert(after: f64, title: &str, live: Option<Live>) -> Alert {
        let text = "Text".into();
        Alert {
            after,
            title: title.into(),
            text,
            live,
        }
    }

    fn json(live: &Live, next: &[Alert], now: f64) -> String {
        State::new(live, next, now).json()
    }

    #[test]
    fn each_step_has_its_time_and_the_end_comes_last() {
        let next = [
            alert(20.0, "Rest", Some(live("Rest", 120.0, Some(120.0)))),
            alert(140.0, "Session finished", None),
        ];
        let text = json(&live("Train", 0.0, Some(20.0)), &next, 1000.0);
        let all: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            all["bars"],
            json!([[[120.0, 1], [120.0, 2]]]),
            "once for all"
        );
        let steps = all["steps"].as_array().unwrap();
        let times: Vec<_> = steps
            .iter()
            .map(|s| {
                (
                    s["title"].as_str().unwrap(),
                    &s["from"],
                    &s["to"],
                    &s["kind"],
                )
            })
            .collect();
        assert_eq!(times[0], ("Train", &Value::Null, &json!(1020.0), &json!(1)));
        assert_eq!(
            times[1],
            ("Rest", &json!(1020.0), &json!(1140.0), &json!(2))
        );
        assert_eq!(
            times[2],
            ("Session finished", &json!(1140.0), &Value::Null, &json!(1))
        );
        assert_eq!(steps[2]["button"], "", "nothing is left to pause");
        assert_eq!(
            (&steps[1]["text"], &steps[1]["round"]["dots"]),
            (&json!("Next"), &json!(4))
        );
        let places: Vec<_> = steps.iter().map(|s| &s["at"]).collect();
        assert_eq!(places, [0, 1, 2], "the end is after the last step");
        assert_eq!(steps[2]["round"], Value::Null, "the end has no round");
    }

    #[test]
    fn a_pause_plans_nothing() {
        let next = [alert(20.0, "Rest", None)];
        let mut paused = live("Train", 100.0, None);
        paused.until = 120.0;
        let text = json(&paused, &next, 1000.0);
        let all: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(all["steps"].as_array().unwrap().len(), 1);
        let step = &all["steps"][0];
        assert_eq!((&step["at"], &step["over"]), (&json!(0), &json!(100.0)));
    }

    #[test]
    fn a_long_session_fits_and_says_that_the_app_knows_more() {
        let next: Vec<_> = (0..200)
            .map(|n| {
                let after = f64::from(n) * 30.0;
                alert(after, "Rest", Some(live("Rest", 120.0, Some(30.0))))
            })
            .collect();
        let text = json(&live("Train", 0.0, Some(20.0)), &next, 1.8e9);
        assert!(text.len() <= ROOM, "{}", text.len());
        let all: Value = serde_json::from_str(&text).unwrap();
        let steps = all["steps"].as_array().unwrap();
        assert_eq!(steps.len(), MOST_STEPS + 1);
        let last = steps.last().unwrap();
        assert_eq!(last["text"], "Open Midmari to see the step");
        assert_eq!(last["to"], Value::Null);
        assert_ne!(steps[steps.len() - 2]["text"], last["text"]);
    }

    /// A session of `count` steps of 20 s, `passed` seconds after its start at 1000.
    fn session(count: u32, passed: f64) -> State {
        let step = |n: u32, left: f64| {
            let mut live = live(&format!("Step {n}"), 0.0, Some(left));
            live.until = 20.0;
            live.done = 20.0 - left;
            let kind = if n.is_multiple_of(2) {
                Kind::Focus
            } else {
                Kind::Rest
            };
            live.bar = vec![(20.0, kind)];
            live
        };
        let at = (passed / 20.0) as u32;
        let next: Vec<_> = (at + 1..=count)
            .map(|n| {
                let after = f64::from(n) * 20.0 - passed;
                let then = (n < count).then(|| step(n, 20.0));
                alert(after, "Step", then)
            })
            .collect();
        let left = f64::from(at + 1) * 20.0 - passed;
        State::new(&step(at, left), &next, 1000.0 + passed)
    }

    #[test]
    fn the_notification_needs_no_new_drawing_until_few_steps_are_left() {
        let first = session(16, 0.0);
        let holds = |passed: f64| first.covers(&session(16, passed), 1000.0 + passed);
        assert!(holds(5.0) && holds(20.1) && holds(100.1));
        assert!(!holds(120.1), "two steps are left of eight");
        assert!(!holds(200.0));
        let short = session(8, 0.0);
        for n in 0..8 {
            let passed = f64::from(n) * 20.0 + 0.1;
            let new = session(8, passed);
            assert!(short.covers(&new, 1000.0 + passed), "step {n} of all eight");
        }
    }

    #[test]
    fn a_change_of_the_session_needs_a_new_drawing() {
        let first = session(16, 0.0);
        // A skip at 5 s starts the second step.
        assert!(!first.covers(&session(16, 20.0), 1005.0));
        // The clock of the phone changed.
        assert!(!first.covers(&session(16, 5.0), 1065.0));
        let mut pause = session(16, 5.0);
        pause.steps.truncate(1);
        pause.steps[0].to = None;
        assert!(!first.covers(&pause, 1005.0));
        assert!(!pause.covers(&pause, 1005.0));
        let mut faster = session(16, 5.0);
        faster.steps[1].text = "Another speed".into();
        assert!(!first.covers(&faster, 1005.0));
    }
}
