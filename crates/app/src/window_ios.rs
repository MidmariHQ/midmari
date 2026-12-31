//! The window of an iPhone. It fills the screen, and its free part changes when a person turns the phone.

use crate::TimerWindow;
use crate::controller::Shared;
use midmari_adapters::platform;
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::winit::platform::ios::WindowExtIOS;
use slint::winit_030::winit::window::Window;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// Slint reads the edges at the start of a turn, when iOS still has the old ones. So the app reads them again, this many times.
const LOOKS: u32 = 10;
const LOOK: Duration = Duration::from_millis(100);

/// Whether a person sees the app.
pub(crate) fn is_in_front(w: &TimerWindow) -> bool {
    w.window().is_visible()
}

/// Follows the edges that iOS draws over.
pub(crate) fn listen(window: &TimerWindow, _: &Shared) {
    let weak = window.as_weak();
    let timer = Rc::new(Timer::default());
    let side = Rc::new(Cell::new(None));
    window.window().on_winit_window_event(move |_, event| {
        if let WindowEvent::Resized(size) = event {
            // Other apps show no clock on a phone on its side either.
            let on_its_side = size.width > size.height;
            let (weak, mut left) = (weak.clone(), LOOKS);
            let again = Rc::downgrade(&timer);
            let side = side.clone();
            timer.start(TimerMode::Repeated, LOOK, move || {
                left = left.saturating_sub(1);
                if let Some(w) = weak.upgrade() {
                    w.window().with_winit_window(|window| {
                        // The keyboard sends the event too, and it closes when the window gets its content again.
                        if side.replace(Some(on_its_side)) != Some(on_its_side) {
                            window.set_prefers_status_bar_hidden(on_its_side);
                            platform::turned();
                        }
                        use_edges(&w, window);
                    });
                }
                if left == 0
                    && let Some(timer) = again.upgrade()
                {
                    timer.stop();
                }
            });
        }
        EventResult::Propagate
    });
}

fn use_edges(w: &TimerWindow, window: &Window) {
    let (Ok(outer), Ok(inner)) = (window.outer_position(), window.inner_position()) else {
        return;
    };
    let (all, free) = (window.outer_size(), window.inner_size());
    let (left, top) = (inner.x - outer.x, inner.y - outer.y);
    let right = all.width as i32 - free.width as i32 - left;
    let bottom = all.height as i32 - free.height as i32 - top;
    let points = |pixels: i32| pixels.max(0) as f32 / window.scale_factor() as f32;
    w.set_safe_top(points(top));
    w.set_safe_bottom(points(bottom));
    w.set_safe_left(points(left));
    w.set_safe_right(points(right));
}
