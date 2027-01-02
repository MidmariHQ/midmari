//! Who gets the keys while the settings are open.

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use midmari::{Controller, Outside, SceneBook, SettingsPanel};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalSize, SharedString};
use std::time::Duration;

#[test]
fn the_keys_stay_in_the_panel_until_it_closes() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let window = &app.window;
    window.show().expect("the window opens");
    let wait = || {
        mock_elapsed_time(Duration::from_secs(1));
        // The focus follows once the parts that a change shows are there.
        let _ = window.window().take_snapshot();
    };
    let press = |key: SharedString| {
        let window = window.window();
        window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key });
        wait();
    };
    let panel = window.global::<SettingsPanel>();
    let book = window.global::<SceneBook>();
    wait();
    window.invoke_open_settings();
    wait();
    press(" ".into());
    assert!(!window.get_running(), "Space does not reach the timer");

    // The settings hold a row of the scenes. A click chooses one.
    let find = |name: &str| ElementHandle::find_by_accessible_label(window, name).next();
    let choose = |name: &str| {
        find(name).expect(name).invoke_accessible_default_action();
        wait();
    };
    let small = window.window().size();
    window.window().set_size(LogicalSize::new(420.0, 3000.0));
    wait();
    assert_eq!(panel.get_scene(), 0);
    assert!(find("Ramadan night").is_none(), "it is out of view");
    while find("More scenes").is_some() {
        choose("More scenes");
    }
    choose("Ramadan night");
    assert_eq!(panel.get_scene(), 12);
    window.window().set_size(small);
    wait();
    // Tab brings a scene that is out of view into it.
    window.window().set_size(LogicalSize::new(420.0, 3000.0));
    wait();
    while find("Previous scenes").is_some() {
        choose("Previous scenes");
    }
    assert!(find("Ramadan night").is_none());
    let mut tabs = 0;
    while find("Ramadan night").is_none() {
        tabs += 1;
        assert!(tabs < 60, "Tab never reaches it");
        press(Key::Tab.into());
    }
    // A new scene opens its page at once, and the arrow goes back to all scenes.
    while find("More scenes").is_some() {
        choose("More scenes");
    }
    choose("New scene");
    assert_eq!(book.get_page(), 2);
    press(Key::Escape.into());
    press(Key::Escape.into());
    assert_eq!(book.get_page(), 0);
    window.window().set_size(small);
    wait();
    // The wheel scrolls the settings, also over the row.
    let wheel = |y: f32| {
        window
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(250.0, y),
                delta_x: 0.0,
                delta_y: -60.0,
            });
        wait();
    };
    let row = || find("Ramadan night").map(|scene| scene.absolute_position().y);
    while row().is_none_or(|y| y > 400.0) {
        wheel(100.0);
    }
    let before = row().unwrap();
    wheel(before + 20.0);
    assert!(row().unwrap() < before, "the page scrolls");

    // The last row opens the page about the app.
    window.window().set_size(LogicalSize::new(420.0, 3000.0));
    wait();
    let row = format!("About Midmari {}", panel.get_version());
    choose(&row);
    assert!(panel.get_about() && find(&row).is_none());
    assert!(find("© 2026 Mohamed Rekiba").is_some());
    press(Key::Escape.into());
    assert!(panel.get_open() && !panel.get_about());
    choose(&row);
    choose("Back to Settings");
    assert!(!panel.get_about() && find(&row).is_some());
    window.window().set_size(small);
    wait();

    // Escape goes back one page at a time.
    let scenes = || {
        let mut found = ElementHandle::find_by_element_type_name(window, "ScenesPage");
        found.next().expect("the scenes").absolute_position().x
    };
    book.invoke_turn(1);
    mock_elapsed_time(Duration::from_millis(16));
    let start = scenes();
    mock_elapsed_time(Duration::from_millis(100));
    let between = scenes();
    wait();
    assert!(
        start > between && between > scenes(),
        "the page slides in: {start}, {between}, {}",
        scenes()
    );
    book.invoke_open(5);
    wait();
    for page in [1, 0] {
        press(Key::Escape.into());
        assert_eq!((panel.get_open(), book.get_page()), (true, page));
    }
    press(Key::Escape.into());
    assert!(!panel.get_open());

    // Now the keys belong to the timer again.
    press(" ".into());
    assert!(window.get_running());

    // The Back button of a phone goes back one page too.
    let left = std::rc::Rc::new(std::cell::Cell::new(0));
    let leaves = left.clone();
    window.on_leave_app(move || leaves.set(leaves.get() + 1));
    window.invoke_open_settings();
    book.invoke_open(5);
    wait();
    for page in [1, 0] {
        press(Key::Back.into());
        assert_eq!((panel.get_open(), book.get_page()), (true, page));
    }
    press(Key::Back.into());
    assert!(!panel.get_open());
    window.invoke_visit(2);
    wait();
    press(Key::Back.into());
    assert_eq!((window.get_screen(), left.get()), (0, 0));
    // On the timer it leaves the app, and the session goes on.
    press(Key::Back.into());
    assert_eq!((window.get_running(), left.get()), (true, 1));

    // From the mini window, the window grows first.
    window.window().set_size(LogicalSize::new(300.0, 104.0));
    wait();
    assert!(window.get_mini());
    window.invoke_open_settings();
    wait();
    assert!(!window.get_mini() && panel.get_open());

    // A window that shrinks closes the panel, and the timer has the keys.
    window.window().set_size(LogicalSize::new(300.0, 104.0));
    wait();
    assert!(!panel.get_open());
    press(" ".into());
    assert!(!window.get_running());

    // Today waits behind a button in a large landscape window.
    window.window().set_size(LogicalSize::new(1080.0, 680.0));
    wait();
    let ring = || {
        let mut found = ElementHandle::find_by_element_id(window, "TimerWindow::ring");
        found.next().expect("the ring").absolute_position().x
    };
    let click = |name: &str| {
        let mut found = ElementHandle::find_by_accessible_label(window, name);
        let button = found.next().expect(name);
        button.invoke_accessible_default_action();
        wait();
    };
    let middle = ring();
    assert!(!window.get_today());
    click("Show today");
    assert_eq!(middle - ring(), 336.0 / 2.0, "the ring makes room");
    click("Hide today");
    assert_eq!(ring(), middle);
}

/// A tall portrait window has no room beside the ring, so today opens over the screen, as the settings do.
#[test]
fn today_opens_over_a_tall_window() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let window = &app.window;
    window.show().expect("the window opens");
    let wait = || {
        mock_elapsed_time(Duration::from_secs(1));
        let _ = window.window().take_snapshot();
    };
    let press = |key: SharedString| {
        let window = window.window();
        window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key });
        wait();
    };
    let find = |name: &str| ElementHandle::find_by_accessible_label(window, name).next();
    let click = |name: &str| {
        find(name).expect(name).invoke_accessible_default_action();
        wait();
    };
    window.window().set_size(LogicalSize::new(800.0, 1120.0));
    wait();

    click("Show today");
    press(" ".into());
    assert!(!window.get_running(), "Space does not reach the timer");
    click("Back to Midmari");
    assert!(!window.get_peeks(), "the arrow closes it");
    click("Show today");
    press(Key::Escape.into());
    assert!(!window.get_peeks(), "Escape closes it");
    assert!(
        !window.get_today(),
        "the choice for a landscape window stays"
    );
    press(" ".into());
    assert!(window.get_running(), "the timer has the keys again");

    click("Show today");
    window.window().set_size(LogicalSize::new(1080.0, 680.0));
    wait();
    assert!(!window.get_peeks(), "another shape of the window closes it");
}

/// A person who wants less motion sees a page at once.
#[test]
fn a_page_does_not_slide_with_less_motion() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let window = &app.window;
    window.show().expect("the window opens");
    app.set_settings(|s| s.less_motion = true);
    window.invoke_open_settings();
    mock_elapsed_time(Duration::from_secs(1));
    window.global::<SceneBook>().invoke_turn(1);
    mock_elapsed_time(Duration::from_millis(16));
    let page = || {
        let mut found = ElementHandle::find_by_element_type_name(window, "ScenesPage");
        found.next().expect("the scenes").absolute_position().x
    };
    let start = page();
    mock_elapsed_time(Duration::from_secs(1));
    assert_eq!(start, page());
}
