//! The lock of the timer screen, with a pointer at the places where a person can touch by accident.

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use midmari::{Controller, Outside, SettingsPanel};
use midmari_core::session::State;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};
use std::time::Duration;

fn wait(app: &Controller, time: Duration) {
    mock_elapsed_time(time);
    // A part that a change shows is there after a picture.
    let _ = app.window.window().take_snapshot();
}

fn center(app: &Controller, label: &str) -> LogicalPosition {
    let found = ElementHandle::find_by_accessible_label(&app.window, label).next();
    let (place, size) = {
        let found = found.expect(label);
        (found.absolute_position(), found.size())
    };
    LogicalPosition::new(place.x + size.width / 2.0, place.y + size.height / 2.0)
}

fn shows(app: &Controller, label: &str) -> bool {
    let mut found = ElementHandle::find_by_accessible_label(&app.window, label);
    found.next().is_some()
}

/// Holds a finger on a place.
fn hold(app: &Controller, position: LogicalPosition, time: Duration) {
    let (window, button) = (app.window.window(), PointerEventButton::Left);
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    wait(app, time);
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    wait(app, Duration::from_millis(500));
}

fn tap(app: &Controller, position: LogicalPosition) {
    hold(app, position, Duration::from_millis(80));
}

fn press(app: &Controller, key: SharedString) {
    let window = app.window.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text: key });
    wait(app, Duration::from_millis(100));
}

fn started(width: f32, height: f32) -> Controller {
    let app = Controller::new(Outside::default()).expect("the app starts");
    app.window
        .window()
        .set_size(LogicalSize::new(width, height));
    app.window.show().expect("the window opens");
    app.load("Interval walk");
    app.window.invoke_main_action();
    wait(&app, Duration::from_secs(1));
    app
}

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_locked_screen_takes_only_a_pause_and_a_long_press() {
    i_slint_backend_testing::init_no_event_loop();
    for (width, height) in [(360.0, 780.0), (780.0, 360.0), (1080.0, 680.0)] {
        let app = started(width, height);
        let places = [
            "Previous step",
            "Skip step",
            "Add 1 minute",
            "Stop",
            "Settings",
            "My day",
            "Stats",
        ]
        .map(|label| center(&app, label));
        let pause = center(&app, "Pause");
        let steps = app.read(|s| s.steps.clone());
        tap(&app, center(&app, "Lock screen"));
        assert!(app.window.get_locked() && !shows(&app, "Skip step"));
        for place in places {
            tap(&app, place);
        }
        for key in [Key::RightArrow, Key::UpArrow, Key::Escape, Key::Back] {
            press(&app, key.into());
        }
        press(&app, ",".into());
        assert!(app.window.get_locked(), "{width} by {height}");
        assert!(!app.window.global::<SettingsPanel>().get_open());
        assert_eq!(app.window.get_screen(), 0);
        assert!(app.read(|s| s.state == State::Running && s.index == 0));
        let same = |s: &midmari_core::session::Session| {
            let secs = |x: &midmari_core::session::Step| (x.secs, x.speed);
            s.steps.iter().map(secs).eq(steps.iter().map(secs))
        };
        assert!(app.read(same), "no minute and no speed is added");

        // One tap pauses, and a second one at the same place starts nothing.
        tap(&app, pause);
        assert_eq!(app.read(|s| s.state), State::Paused);
        tap(&app, pause);
        press(&app, " ".into());
        assert_eq!(app.read(|s| s.state), State::Paused);

        let lock = center(&app, "Hold to unlock");
        hold(&app, lock, SECOND / 2);
        assert!(app.window.get_locked(), "half a second is too short");
        hold(&app, lock, SECOND + SECOND / 5);
        assert!(!app.window.get_locked() && shows(&app, "Skip step"));
        tap(&app, pause);
        assert_eq!(app.read(|s| s.state), State::Running);
    }
}

#[test]
fn a_key_ends_the_lock_only_when_a_person_holds_it() {
    i_slint_backend_testing::init_no_event_loop();
    let app = started(420.0, 760.0);
    app.window.set_locked(true);
    wait(&app, SECOND / 10);
    press(&app, Key::Tab.into());
    let window = app.window.window();
    let mut tabs = 0;
    // The pause has the focus first, or the lock.
    while app.window.get_locked() {
        tabs += 1;
        assert!(tabs < 5, "no key ends the lock");
        window.dispatch_event(WindowEvent::KeyPressed { text: "\n".into() });
        wait(&app, SECOND + SECOND / 5);
        window.dispatch_event(WindowEvent::KeyReleased { text: "\n".into() });
        wait(&app, SECOND / 10);
        press(&app, Key::Tab.into());
    }
}

#[test]
fn the_lock_ends_with_the_session_and_when_another_screen_comes() {
    i_slint_backend_testing::init_no_event_loop();
    let app = started(420.0, 760.0);
    let ends: [(&str, &dyn Fn()); 3] = [
        ("settings", &|| app.window.invoke_open_settings()),
        ("another screen", &|| app.visit(3)),
        ("the end of the session", &|| app.window.invoke_stop()),
    ];
    for (name, end) in ends {
        app.visit(0);
        app.window.global::<SettingsPanel>().invoke_leave();
        wait(&app, SECOND);
        app.window.set_locked(true);
        wait(&app, SECOND);
        assert!(app.window.get_locked(), "before {name}");
        end();
        wait(&app, SECOND);
        assert!(!app.window.get_locked(), "{name}");
    }
}

#[test]
fn not_yet_works_on_a_locked_screen_and_other_answers_wait() {
    i_slint_backend_testing::init_no_event_loop();
    let app = started(420.0, 760.0);
    app.use_sample(0.0, false);
    app.set(|s| {
        s.toggle();
        s.toggle();
    });
    app.window.set_locked(true);
    wait(&app, SECOND);
    if shows(&app, "Not yet") {
        tap(&app, center(&app, "Not yet"));
        assert!(app.window.get_locked());
        assert_ne!(app.read(|s| s.state), State::Running);
    } else {
        panic!("the notice before the belt starts is there");
    }
}
