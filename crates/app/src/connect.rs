//! Connects each control of the timer screen and of the tray to its command.

use crate::controller::{App, Purpose, Shared, command};
use crate::{TimerWindow, Tray};
use midmari_adapters::platform;
use midmari_core::session::State;
use slint::{CloseRequestResponse, ComponentHandle, LogicalSize, Timer};
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

/// Runs a command for an event of a window, of the tray, or of a screen.
macro_rules! on {
    ($app:expr, $target:expr, $event:ident, |$a:ident $(, $x:ident)*| $body:expr) => {{
        let weak = std::rc::Rc::downgrade($app);
        $target.$event(move |$($x),*| {
            if let Some(app) = weak.upgrade() {
                $crate::controller::command(&app, |$a| { $body; });
            }
        });
    }};
}
pub(crate) use on;

pub(crate) fn connect(window: &TimerWindow, app: &Shared) {
    let _me = Rc::downgrade(app);
    on!(app, window, on_main_action, |a| a.toggle());
    on!(app, window, on_skip, |a| a.skip());
    on!(app, window, on_back, |a| a.back());
    on!(app, window, on_add_minute, |a| {
        a.session.add_minute();
        a.show_all();
    });
    on!(app, window, on_change_speed, |a, n| a.change_speed(n));
    on!(app, window, on_stop, |a| a.stop());
    on!(app, window, on_close_finish, |a| a.stop());
    on!(app, window, on_take_rest, |a| a.rest());
    on!(app, window, on_answer, |a, n| a.answer(n));
    on!(app, window, on_pick_routine, |a, n| {
        let routine = a.routines[n as usize].clone();
        a.pick_routine(routine);
    });
    on!(app, window, on_set_session_note, |a, note| {
        if let Some(id) = a.kept.clone() {
            a.set_record_note(&id, &note);
        }
    });
    on!(app, window, on_visit, |a, n| a.visit(n));
    on!(app, window, on_undo, |a| a.act());
    on!(app, window, on_choice_changed, |a| a.choices());
    on!(app, window, on_switch_theme, |a| a.switch_theme());
    on!(app, window, on_pick_speed, |a, n| {
        // A real belt runs in real time.
        if !a.has_real_treadmill() {
            a.speed = f64::from(n);
        }
    });
    on!(app, window, on_answer_notice, |a, n| a.answer_notice(n));
    on!(app, window, on_use_sample, |a| a.use_sample(0.0, false));
    on!(app, window, on_go_to, |a, n| {
        if n == 1 {
            a.session.index = a.session.steps.len() - 1;
        }
        a.session.state = State::Running;
        a.session.left = 4.2;
        a.show_all();
    });
    on!(app, window, on_open, |a| a.open_window());
    on!(app, window, on_open_settings, |a| a.open_settings());
    window.on_leave_app(platform::leave_screen);
    on!(app, window, on_open_about, |a| a.open_about());
    window.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    on!(app, window, on_keys_pressed, |a| a.toggle_from_outside());
    on!(app, window, on_news, |a| a.hear());
    let weak = window.as_weak();
    window.on_pick_size(move |n| {
        if let Some(w) = weak.upgrade() {
            let (x, y) = [
                (420.0, 760.0),
                (1080.0, 680.0),
                (300.0, 104.0),
                (800.0, 1000.0),
                (844.0, 390.0),
            ][n as usize];
            w.window().set_size(LogicalSize::new(x, y));
        }
    });
    let weak = Rc::downgrade(app);
    window.window().on_close_requested(move || {
        if let Some(app) = weak.upgrade() {
            command(&app, |a| a.close_settings());
            // The window still counts as visible here, so the check comes after it is hidden.
            let weak = Rc::downgrade(&app);
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(app) = weak.upgrade() {
                    command(&app, |a| a.hold_awake());
                }
            });
            if app.borrow().tray.is_none() || !platform::stays_in_tray() {
                let _ = slint::quit_event_loop();
            } else {
                platform::to_tray();
            }
        }
        CloseRequestResponse::HideWindow
    });
}

pub(crate) fn connect_tray(tray: &Tray, app: &Weak<RefCell<App>>) {
    let Some(app) = &app.upgrade() else { return };
    on!(app, tray, on_main_action, |a| a.toggle_from_outside());
    on!(app, tray, on_skip, |a| a.skip());
    on!(app, tray, on_add_minute, |a| {
        a.session.add_minute();
        a.show_all();
    });
    on!(app, tray, on_stop, |a| a.stop());
    on!(app, tray, on_start_planned, |a| a.start_next_plan());
    on!(app, tray, on_start, |a, n| {
        if let Some(k) = a.others().get(n as usize).copied() {
            let routine = a.routines[k].clone();
            a.begin(routine, Purpose::default());
        }
    });
    on!(app, tray, on_open, |a| {
        a.leave_mini();
        a.open_window();
    });
    on!(app, tray, on_mini, |a| {
        if let Some(w) = a.window.upgrade() {
            w.invoke_pick_size(2);
        }
        a.open_window();
    });
    on!(app, tray, on_switch_awake, |a| {
        a.settings.keep_awake = !a.settings.keep_awake;
        a.use_settings();
    });
    on!(app, tray, on_settings, |a| {
        a.open_window();
        a.open_settings();
    });
    tray.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
}
