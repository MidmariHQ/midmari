//! What only the window of a computer tells: whether it has the focus, and which key a person pressed by
//! its place on the keyboard.

use crate::TimerWindow;
use crate::controller::{Shared, command};
use midmari_core::shortcut::Shortcut;
use slint::ComponentHandle;
use slint::winit_030::winit::event::{ElementState, WindowEvent};
use slint::winit_030::winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use slint::winit_030::{EventResult, WinitWindowAccessor};
use std::cell::Cell;
use std::rc::Rc;

/// Whether a person sees the window, and it gets the keys.
pub(crate) fn is_in_front(w: &TimerWindow) -> bool {
    let has_focus = w.window().with_winit_window(|w| w.has_focus());
    w.window().is_visible() && has_focus == Some(true)
}

/// The keys of an event, with the name of the key by its place on the keyboard.
fn shortcut(held: ModifiersState, key: KeyCode) -> Shortcut {
    Shortcut {
        control: held.control_key(),
        option: held.alt_key(),
        shift: held.shift_key(),
        command: held.super_key(),
        key: format!("{key:?}"),
    }
}

fn is_modifier(key: KeyCode) -> bool {
    use KeyCode::*;
    matches!(
        key,
        ControlLeft
            | ControlRight
            | AltLeft
            | AltRight
            | ShiftLeft
            | ShiftRight
            | SuperLeft
            | SuperRight
            | CapsLock
            | Fn
    )
}

/// Takes the next keys for the shortcut while the settings ask for them.
pub(crate) fn listen(window: &TimerWindow, app: &Shared) {
    let shared = Rc::downgrade(app);
    let held = Cell::new(ModifiersState::empty());
    window.window().on_winit_window_event(move |_, event| {
        if let WindowEvent::ModifiersChanged(now) = event {
            held.set(now.state());
        }
        let Some(app) = shared.upgrade() else {
            return EventResult::Propagate;
        };
        // The window can also change in the middle of a command, and then no key was pressed.
        let keying = app.try_borrow().is_ok_and(|a| a.general.keying);
        match event {
            WindowEvent::Focused(false) if keying => {
                command(&app, |a| a.leave_keys());
                EventResult::Propagate
            }
            WindowEvent::KeyboardInput {
                event: press,
                is_synthetic: false,
                ..
            } if keying && press.state == ElementState::Pressed => {
                let PhysicalKey::Code(key) = press.physical_key else {
                    return EventResult::PreventDefault;
                };
                // Tab goes on to the Cancel button.
                if is_modifier(key) || key == KeyCode::Tab {
                    return EventResult::Propagate;
                }
                let keys = shortcut(held.get(), key);
                // Return and Space press the button that has the focus.
                let bare = held.get().is_empty();
                if bare && matches!(key, KeyCode::Space | KeyCode::Enter) {
                    return EventResult::Propagate;
                }
                command(&app, |a| {
                    if key == KeyCode::Escape {
                        a.leave_keys();
                    } else if !press.repeat {
                        a.take_keys(&keys);
                    }
                });
                EventResult::PreventDefault
            }
            _ => EventResult::Propagate,
        }
    });
}
