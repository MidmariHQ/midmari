//! The pages of the treadmills, from the first search to the last one that goes.

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use midmari::{Controller, MillBook, Outside, Routines};
use midmari_adapters::treadmill::News;
use midmari_core::belt::Reason;
use slint::{ComponentHandle, LogicalSize, Model};
use std::time::Duration;

const WALK: &str = "preset-interval-walk";

#[test]
fn a_person_adds_names_and_removes_treadmills() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let window = &app.window;
    window.show().expect("the window opens");
    window.window().set_size(LogicalSize::new(420.0, 3000.0));
    let wait = || {
        mock_elapsed_time(Duration::from_secs(1));
        let _ = window.window().take_snapshot();
    };
    let find = |name: &str| ElementHandle::find_by_accessible_label(window, name).next();
    let click = |name: &str| {
        find(name).expect(name).invoke_accessible_default_action();
        wait();
    };
    let book = window.global::<MillBook>();
    let notes = || -> Vec<String> {
        let cards = book.get_cards();
        cards
            .iter()
            .map(|c| format!("{}: {}", c.name, c.note))
            .collect()
    };
    wait();
    window.invoke_open_settings();
    wait();

    // Bluetooth needs the person first. When it works, the search goes on by itself.
    click("Add treadmill");
    app.hear_search(News::Blocked(Reason::NotAsked));
    wait();
    assert!(!book.get_seeks() && book.get_problem().is_empty());
    let ask = "Continue, Midmari needs Bluetooth to find your treadmill";
    assert!(find(ask).is_some() && find("Search again").is_none());
    app.hear_search(News::Blocked(Reason::Off));
    wait();
    assert_eq!(book.get_problem(), "Bluetooth is off");
    assert!(find(ask).is_none() && find("Search again").is_none());
    app.hear_search(News::Unblocked);
    wait();
    assert!(!book.get_blocked() && book.get_problem().is_empty());

    // A search that broke does not claim that no treadmill is there, and can run again.
    app.hear_search(News::Searched(Err(Reason::Failed)));
    wait();
    assert_eq!(book.get_problem(), "Bluetooth isn't working. Try again.");
    assert!(!book.get_blocked());
    click("Search again");

    // The first one is the default, and the search goes on for the next one.
    assert!(book.get_page() == 1 && book.get_seeks());
    app.find_treadmill("a", "FS-1");
    app.find_treadmill("b", "Runner 5");
    wait();
    click("Add FS-1");
    assert_eq!(notes(), ["FS-1: Default, nearby"]);
    assert!(find("Add FS-1").is_none(), "a saved one is not new");
    click("Add Runner 5");
    assert_eq!(notes(), ["FS-1: Default, nearby", "Runner 5: Nearby"]);

    // The other one gets a name of its own, and becomes the default.
    click("Runner 5, Nearby");
    assert_eq!((book.get_page(), book.get_is_default()), (2, false));
    book.invoke_rename("Office".into());
    book.invoke_set_highest(3.5);
    wait();
    assert_eq!(
        (book.get_card().name.as_str(), book.get_highest()),
        ("Office", 3.5)
    );
    click("Set Office as default");
    assert!(book.get_is_default());
    assert_eq!(book.get_main().name, "Office");

    // It asks before one goes, and the other one takes its place.
    click("Remove this treadmill");
    click("Keep treadmill");
    assert_eq!(book.get_cards().row_count(), 2);
    click("Remove this treadmill");
    click("Yes, remove treadmill");
    assert_eq!(
        (book.get_page(), notes()),
        (1, vec!["FS-1: Default, not connected".into()])
    );
    click("FS-1, Default, not connected");
    click("Remove this treadmill");
    click("Yes, remove treadmill");
    assert_eq!(book.get_cards().row_count(), 0);
    click("Back to Settings");
    assert!(find("Add treadmill").is_some());
}

#[test]
fn a_person_chooses_a_treadmill_before_each_walk() {
    use midmari_core::session::State;
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let window = &app.window;
    window.show().expect("the window opens");
    window.window().set_size(LogicalSize::new(420.0, 900.0));
    app.set_settings(|s| {
        s.welcomed = true;
        s.treadmills.add("a", "Home");
        s.treadmills.add("b", "Office");
    });
    let wait = || {
        mock_elapsed_time(Duration::from_secs(1));
        let _ = window.window().take_snapshot();
    };
    let find = |name: &str| ElementHandle::find_by_accessible_label(window, name).next();
    let click = |name: &str| {
        find(name).expect(name).invoke_accessible_default_action();
        wait();
    };
    let press = |key: slint::platform::Key| {
        let text: slint::SharedString = key.into();
        let w = window.window();
        w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
        wait();
    };
    let book = window.global::<MillBook>();
    let marked = || -> Vec<bool> { book.get_cards().iter().map(|c| c.chosen).collect() };
    let now = || app.read(|s| (s.routine.name.clone(), s.state));
    let run = |id: &str| {
        window.global::<Routines>().invoke_run(id.into());
        wait();
    };
    wait();

    // A routine without a treadmill does not ask, and a session that runs goes on during the question.
    run("preset-pomodoro");
    assert!(!book.get_picks());
    run(WALK);
    assert!(book.get_picks() && book.get_seeks());
    assert_eq!(marked(), [true, false], "the default has the mark");
    assert_eq!(now(), ("Pomodoro".into(), State::Running));
    press(slint::platform::Key::Escape);
    assert!(!book.get_picks() && !book.get_seeks());
    assert_eq!(now(), ("Pomodoro".into(), State::Running));

    // The other treadmill is for this walk only. The walk waits for a start beside the belt.
    run(WALK);
    click("Office, Not connected");
    assert_eq!(marked(), [false, true]);
    click("Use this treadmill");
    assert_eq!(now(), ("Interval walk".into(), State::Ready));
    assert_eq!(app.treadmill_now().as_deref(), Some("b"));
    window.invoke_stop();
    assert_eq!(
        app.treadmill_now().as_deref(),
        Some("b"),
        "the same walk again"
    );
    run(WALK);
    assert_eq!(marked(), [true, false]);

    // A new one goes into the list, with the mark.
    app.find_treadmill("c", "Runner 5");
    wait();
    click("Add Runner 5");
    assert_eq!(marked(), [false, false, true]);
    press(slint::platform::Key::Return);
    assert_eq!(app.treadmill_now().as_deref(), Some("c"));

    // Without a treadmill, the same steps begin at once, and Stop does not bring the belt back.
    run(WALK);
    click("Walk without a treadmill");
    assert_eq!(now(), ("Interval walk".into(), State::Running));
    assert_eq!(app.treadmill_now(), None);
    assert_eq!(window.get_notice().title, "");
    window.invoke_stop();
    window.invoke_main_action();
    assert_eq!(app.treadmill_now(), None);
    assert_eq!(window.get_notice().title, "");
}
