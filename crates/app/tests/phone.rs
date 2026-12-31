//! The timer screen and My day in the sizes of a phone, as a person uses them.

mod common;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use midmari::{Controller, MyDay, Outside, Routines, SettingsPanel, Stats};
use midmari_core::language::Language;
use midmari_core::session::State;
use slint::{ComponentHandle, LogicalSize, Model};

/// Small and usual phones, on their side and upright.
const PHONES: [(f32, f32); 7] = [
    (568.0, 320.0),
    (640.0, 360.0),
    (780.0, 360.0),
    (932.0, 430.0),
    (320.0, 568.0),
    (360.0, 780.0),
    (430.0, 932.0),
];

/// The place of each button: its name, then left, top, right, and bottom.
fn buttons(app: &Controller) -> Vec<(String, [f32; 4])> {
    let all = ElementQuery::from_root(&app.window)
        .match_descendants()
        .find_all();
    all.iter()
        .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
        .map(|e| {
            let (at, size) = (e.absolute_position(), e.size());
            let name = e.accessible_label().unwrap_or_default().to_string();
            (name, [at.x, at.y, at.x + size.width, at.y + size.height])
        })
        .collect()
}

/// Chooses a language as the settings do. The first choice of the list is the language of the system.
fn speak(app: &Controller, language: Language) {
    let place = Language::ALL.iter().position(|l| *l == language);
    let panel = app.window.global::<SettingsPanel>();
    panel.set_language(place.expect("a language") as i32 + 1);
    panel.invoke_changed_by_hand();
}

#[test]
fn no_button_of_the_timer_covers_another_one() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    app.window.show().expect("the window opens");
    let mut wrong = Vec::new();
    for language in Language::ALL {
        speak(&app, language);
        for (width, height) in PHONES {
            app.window
                .window()
                .set_size(LogicalSize::new(width, height));
            for state in [State::Ready, State::Running, State::Paused, State::Waiting] {
                app.set(|s| s.state = state);
                // The items beside the button slide to their places.
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
                let place = format!("{language:?}, {width} by {height}, {state:?}");
                let all = buttons(&app);
                assert!(all.len() >= 3, "{place}: only {} buttons", all.len());
                for (n, (name, [left, top, right, bottom])) in all.iter().enumerate() {
                    if *left < 0.0 || *top < 0.0 || *right > width || *bottom > height {
                        wrong.push(format!("{place}: {name:?} leaves the window"));
                    }
                    for (other, [l, t, r, b]) in &all[n + 1..] {
                        let across = right.min(*r) - left.max(*l);
                        let down = bottom.min(*b) - top.max(*t);
                        // The parts of one button have its name too.
                        if name != other && across > 1.0 && down > 1.0 {
                            wrong.push(format!("{place}: {name:?} covers {other:?}"));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_button_of_a_screen_leaves_the_window_at_its_side() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    app.window.show().expect("the window opens");
    let mut wrong = Vec::new();
    for language in Language::ALL {
        speak(&app, language);
        for (width, height) in PHONES.into_iter().chain([(700.0, 900.0)]) {
            let size = LogicalSize::new(width, height);
            app.window.window().set_size(size);
            for screen in ["My day", "Entry", "Routine", "Stats", "Goal"] {
                match screen {
                    "My day" => app.visit(1),
                    "Entry" => app.window.global::<MyDay>().invoke_create(0),
                    "Routine" => {
                        app.visit(2);
                        app.window
                            .global::<Routines>()
                            .invoke_open("preset-interval-walk".into());
                    }
                    "Stats" => app.visit(3),
                    _ => {
                        // As with a history: without one, the screen has no goals.
                        app.window.global::<Stats>().invoke_new_goal();
                        app.window.global::<Stats>().set_state(0);
                    }
                }
                let place = format!("{language:?}, {width} by {height}, {screen}");
                // A sign that a parent cuts off is not in the list of buttons, so each pair counts too.
                for stepper in ElementHandle::find_by_element_type_name(&app.window, "Stepper") {
                    let signs = stepper.query_descendants().match_inherits("SignButton");
                    let (signs, left) = (signs.find_all().len(), stepper.absolute_position().x);
                    if signs != 2 || left < 0.0 || left + stepper.size().width > width {
                        wrong.push(format!("{place}: a stepper shows {signs} signs"));
                    }
                }
                for (name, [left, _, right, _]) in buttons(&app) {
                    if left < 0.0 || right > width {
                        wrong.push(format!("{place}: {name:?} leaves the window"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn my_day_follows_a_pause_at_once() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    app.window.show().expect("the window opens");
    let press = |name: &str| {
        let button = ElementHandle::find_by_accessible_label(&app.window, name).next();
        button.expect(name).invoke_accessible_default_action();
    };
    let live = || {
        let items = app.window.global::<MyDay>().get_items();
        let live = items.iter().find(|item| item.id == "live");
        live.map(|item| item.about.to_string())
    };
    press("Start");
    app.visit(1);
    assert!(live().expect("the session").starts_with("Running until"));
    press("Pause");
    assert_eq!(live().as_deref(), Some("Paused"));
    press("Resume");
    assert!(live().expect("the session").starts_with("Running until"));
    app.window.invoke_stop();
    assert_eq!(live(), None);
}

#[test]
fn the_rows_of_my_day_follow_each_other_and_mark_the_time_once() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    app.window.show().expect("the window opens");
    let rows = || -> Vec<_> { app.window.global::<MyDay>().get_items().iter().collect() };
    let check = || {
        for pair in rows().windows(2) {
            let end = pair[0].y + pair[0].size;
            assert!(end < pair[1].y, "{} covers {}", pair[0].id, pair[1].id);
        }
    };
    app.visit(1);
    check();
    assert_eq!(rows().iter().filter(|row| row.id == "now").count(), 1);
    app.visit(0);
    let start = ElementHandle::find_by_accessible_label(&app.window, "Start").next();
    start.expect("Start").invoke_accessible_default_action();
    app.visit(1);
    check();
    // The session has the mark now, so the row of its own is gone.
    assert!(rows().iter().all(|row| row.id != "now"));
    let live = rows().into_iter().find(|row| row.id == "live");
    assert!((0.0..1.0).contains(&live.expect("the session").now));
}

#[test]
fn the_summary_counts_only_what_ran() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let finish = |ran: f64| {
        app.set(|s| {
            for step in &mut s.steps {
                step.ran = step.secs * ran;
            }
            s.state = State::Finished;
        });
        let w = &app.window;
        let time = format!("{}{}:{}{}", w.get_m1(), w.get_m2(), w.get_s1(), w.get_s2());
        (time, w.get_line1().to_string())
    };
    assert_eq!(finish(1.0), ("16:00".into(), "8 min of focus".into()));
    assert_eq!(finish(0.25), ("04:00".into(), "2 min of focus".into()));
    // Every step skipped after 0.4 s: 3.2 s in all.
    assert_eq!(finish(0.4 / 120.0), ("00:03".into(), "2 s of focus".into()));
}

/// A sample day on which a planned routine runs into a meeting, so My day asks what to do.
fn asking() -> Outside {
    let mut day = common::sample();
    let mut meeting = day.meetings[0].clone();
    (meeting.id, meeting.name) = ("late".into(), "Planning".into());
    (meeting.from, meeting.to) = (960.0, 990.0);
    day.meetings.push(meeting);
    day.plans[0].routine = "preset-pomodoro".into();
    day
}

#[test]
fn a_question_leaves_room_for_the_first_task() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(asking()).expect("the app starts");
    app.window.show().expect("the window opens");
    app.window.window().set_size(LogicalSize::new(780.0, 360.0));
    app.visit(1);
    let first = |kind| {
        let all = ElementQuery::from_root(&app.window)
            .match_inherits(kind)
            .find_all();
        all.into_iter().next().expect(kind)
    };
    for language in Language::ALL {
        speak(&app, language);
        let message = app.window.global::<MyDay>().get_message();
        assert!(!message.is_empty(), "{language:?}: no question");
        let (tick, bar) = (first("Tick"), first("NavBar"));
        let end = tick.absolute_position().y + tick.size().height;
        assert!(
            end <= bar.absolute_position().y,
            "{language:?}: the bar covers the first task"
        );
    }
}

#[test]
fn the_plan_for_a_day_keeps_its_buttons_in_the_window() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(common::sample()).expect("the app starts");
    app.window.show().expect("the window opens");
    app.visit(1);
    app.window.global::<MyDay>().invoke_propose();
    assert!(app.window.global::<MyDay>().get_proposes());
    let mut wrong = Vec::new();
    for language in Language::ALL {
        speak(&app, language);
        for (width, height) in PHONES {
            app.window
                .window()
                .set_size(LogicalSize::new(width, height));
            for (name, [left, _, right, _]) in buttons(&app) {
                if left < 0.0 || right > width {
                    wrong.push(format!("{language:?}, {width} by {height}: {name:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
