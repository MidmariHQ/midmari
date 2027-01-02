//! What a screen reader gets from each screen, and whether a person can read the words.

mod common;

use common::{sample, walk};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, ElementRoot};
use midmari::{Controller, Outside, Theme};
use slint::{Brush, Color, ComponentHandle};
use std::collections::BTreeMap;

/// The shapes of the window: portrait, tall, wide, short, and mini.
const SIZES: [(f32, f32); 5] = [
    (420.0, 760.0),
    (800.0, 1000.0),
    (1080.0, 680.0),
    (844.0, 390.0),
    (300.0, 104.0),
];
/// The smallest side of a control that a finger or a shaking hand can hit.
const SMALLEST: f32 = 24.0;

fn controls(window: &impl ElementRoot) -> Vec<ElementHandle> {
    use AccessibleRole::*;
    let is_control = |e: &ElementHandle| {
        matches!(
            e.accessible_role(),
            Some(
                Button | Checkbox | RadioButton | Switch | Slider | TextInput | Combobox | Spinbox
            )
        )
    };
    let all = ElementQuery::from_root(window)
        .match_descendants()
        .find_all();
    all.into_iter().filter(is_control).collect()
}

/// Collects what is wrong with the controls of a window.
fn check(window: &impl ElementRoot, place: &str, wrong: &mut Vec<String>) -> usize {
    let mut names = BTreeMap::<String, Vec<(i32, i32)>>::new();
    let controls = controls(window);
    for control in &controls {
        let name = control.accessible_label().unwrap_or_default();
        let (size, at) = (control.size(), control.absolute_position());
        if name.trim().is_empty() {
            wrong.push(format!("{place}: a control at {at:?} has no name"));
        }
        if size.width.min(size.height) < SMALLEST {
            // The text input of a field is smaller than the box that takes the click.
            if control.accessible_role() != Some(AccessibleRole::TextInput) {
                wrong.push(format!("{place}: {name:?} is only {size:?}"));
            }
        }
        // The two choices of a pair have the same names in every step.
        if control.accessible_role() == Some(AccessibleRole::Button) {
            let places = names.entry(name.into()).or_default();
            let at = (at.x as i32, at.y as i32);
            if !places.contains(&at) {
                places.push(at);
            }
        }
    }
    for (name, places) in names {
        if places.len() > 1 {
            wrong.push(format!("{place}: {} buttons say {name:?}", places.len()));
        }
    }
    controls.len()
}

#[test]
fn every_control_has_a_name_of_its_own() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(sample()).expect("the app starts");
    app.window.show().expect("the window opens");
    let mut wrong = Vec::new();
    let mut seen = 0;
    walk(&app, &SIZES, |place| {
        seen += check(&app.window, place, &mut wrong);
    });
    assert!(seen > 500, "the walk saw only {seen} controls");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The light of a color, as WCAG measures it.
fn light(color: Color) -> f64 {
    let part = |value: u8| {
        let v = f64::from(value) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * part(color.red()) + 0.7152 * part(color.green()) + 0.0722 * part(color.blue())
}

fn contrast(a: Color, b: Color) -> f64 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Each color of a surface.
fn colors(brush: &Brush) -> Vec<Color> {
    match brush {
        Brush::LinearGradient(gradient) => gradient.stops().map(|stop| stop.color).collect(),
        other => vec![other.color()],
    }
}

#[test]
fn words_stand_out_in_both_themes() {
    i_slint_backend_testing::init_no_event_loop();
    let app = Controller::new(Outside::default()).expect("the app starts");
    let theme = app.window.global::<Theme>();
    let mut wrong = Vec::new();
    for is_light in [false, true] {
        theme.set_light(is_light);
        let surfaces = [
            ("the page", vec![theme.get_page()]),
            ("a card", colors(&theme.get_card())),
            ("a quiet card", vec![theme.get_low()]),
            ("a list", vec![theme.get_raised()]),
            ("a rail", vec![theme.get_rail()]),
        ];
        let words = [
            ("ink", theme.get_ink()),
            ("soft", theme.get_soft()),
            ("focus", theme.get_focus_word()),
            ("rest", theme.get_rest_word()),
            ("prepare", theme.get_prepare()),
            ("problem", theme.get_problem()),
        ];
        let mut need = |what: String, a, b, least: f64| {
            let is = contrast(a, b);
            if is < least {
                wrong.push(format!("light {is_light}: {what} has {is:.2}, not {least}"));
            }
        };
        for (surface, shades) in &surfaces {
            for shade in shades {
                for (word, color) in words {
                    need(format!("{word} on {surface}"), color, *shade, 4.5);
                }
            }
        }
        need(
            "a word on focus".into(),
            theme.get_on_focus(),
            theme.get_focus(),
            4.5,
        );
        for (name, color) in [
            ("focus", theme.get_focus()),
            ("rest", theme.get_rest()),
            ("prepare", theme.get_prepare()),
        ] {
            need(format!("{name} on the page"), color, theme.get_page(), 3.0);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_button_on_the_timer_screen_changes_the_theme() {
    i_slint_backend_testing::init_no_event_loop();
    let c = Controller::new(sample()).expect("a window");
    let press = |name: &str| {
        let mut found = ElementHandle::find_by_accessible_label(&c.window, name);
        let button = found.next().expect("the button");
        button.invoke_accessible_default_action();
    };
    let before = c.window.global::<Theme>().get_light();
    let (first, second) = match before {
        true => ("Switch to dark mode", "Switch to light mode"),
        false => ("Switch to light mode", "Switch to dark mode"),
    };
    press(first);
    assert_eq!(c.window.global::<Theme>().get_light(), !before);
    press(second);
    assert_eq!(c.window.global::<Theme>().get_light(), before);
}
