//! When the welcome screen shows.

use midmari::{Controller, Outside};
use slint::ComponentHandle;

#[test]
fn the_welcome_ends_with_a_start_and_comes_back_after_all_data_is_deleted() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let window = &app.window;
    assert!(!window.get_welcome(), "without a settings file");
    app.greet(1);
    assert!(window.get_welcome());
    // As the shortcut or the tray icon does.
    window.invoke_keys_pressed();
    assert!(!window.get_welcome());
    assert!(window.get_running());
    window.invoke_stop();
    window.invoke_open_settings();
    let settings = window.global::<midmari::SettingsPanel>();
    assert!(settings.get_open());
    settings.invoke_delete_all();
    assert!(!settings.get_open(), "the welcome screen is free");
    assert!(window.get_welcome());
    let screen = window.global::<midmari::Welcome>();
    screen.invoke_pick_category(1);
    screen.invoke_pick(1);
    screen.invoke_start();
    let book = window.global::<midmari::MillBook>();
    assert!(book.get_picks(), "the routine needs a treadmill");
    assert!(!window.get_running(), "nothing starts behind the question");
    book.invoke_without();
    assert_eq!(window.get_routine(), "Work and walk");
    assert!(window.get_running() && !window.get_welcome());
}
