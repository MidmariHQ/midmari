//! The tray icon: a small ring in one color, so its shape tells the state.

use crate::words::tr;
use midmari_core::routine::Kind;
use midmari_core::session::{Session, State};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer, SharedString};

const SIZE: u32 = 40;

/// Focus fills the ring, rest empties it, and a pause shows two bars.
pub fn mark(s: &Session, white: bool) -> Image {
    let part = s.done() / s.total();
    let filled = match (s.is_live(), s.step().kind) {
        (false, _) => 0.0,
        (true, Kind::Rest) => 1.0 - part,
        (true, _) => part,
    };
    let bars = matches!(s.state, State::Paused | State::Waiting);
    let color = if white { 255 } else { 0 };
    let mut picture = SharedPixelBuffer::<Rgba8Pixel>::new(SIZE, SIZE);
    for (k, pixel) in picture.make_mut_slice().iter_mut().enumerate() {
        let k = k as u32;
        let ink = ink(
            f64::from(k % SIZE) + 0.5,
            f64::from(k / SIZE) + 0.5,
            filled,
            bars,
        );
        *pixel = Rgba8Pixel::new(color, color, color, (ink * 255.0) as u8);
    }
    Image::from_rgba8(picture)
}

/// How much color a point of the picture has, from 0 to 1.
fn ink(x: f64, y: f64, filled: f64, bars: bool) -> f64 {
    let middle = f64::from(SIZE) / 2.0;
    let (dx, dy) = (x - middle, y - middle);
    // The part of a pixel that a shape covers, from the distance to its edge.
    let cover = |outside: f64| (0.5 - outside).clamp(0.0, 1.0);
    let ring = cover((dx.hypot(dy) - 14.0).abs() - 2.6);
    let turn = (dx.atan2(-dy) / std::f64::consts::TAU).rem_euclid(1.0);
    let bar = cover((dx.abs() - 3.6).abs() - 1.6).min(cover(dy.abs() - 5.0));
    let lit = if turn < filled { 1.0 } else { 0.4 };
    (ring * lit).max(if bars { bar } else { 0.0 })
}

/// The time left in words that change once a minute, because each change builds the menu again.
pub fn left(s: &Session) -> SharedString {
    match (s.left / 60.0).ceil() as u64 {
        _ if s.left < 60.0 => tr!("less than 1 min left"),
        minutes => tr!("{0} min left", minutes),
    }
}

/// The time beside the icon, in whole minutes.
///
/// The system draws its whole bar again for each new text, so a text that changes
/// each second costs more than everything else the hidden app does.
pub fn time(s: &Session) -> SharedString {
    if !s.is_live() {
        SharedString::new()
    } else if s.left < 60.0 {
        tr!("< 1 min")
    } else {
        tr!("{0} min", (s.left / 60.0).ceil())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_fills_clockwise_from_the_top() {
        let (right, left) = ((34.0, 20.0), (6.0, 20.0));
        assert_eq!(ink(right.0, right.1, 0.5, false), 1.0);
        assert_eq!(ink(left.0, left.1, 0.5, false), 0.4);
        assert_eq!(ink(20.0, 20.0, 1.0, false), 0.0);
        assert!(ink(23.6, 20.0, 1.0, true) > 0.9, "a pause has two bars");
    }

    #[test]
    fn the_time_changes_once_a_minute() {
        let training = midmari_core::routine::presets().remove(0);
        let mut s = Session::new(training);
        assert_eq!(time(&s), "", "nothing runs");
        s.toggle();
        for (left, text) in [
            (119.0, "2 min"),
            (60.0, "1 min"),
            (59.4, "< 1 min"),
            (8.2, "< 1 min"),
        ] {
            s.left = left;
            assert_eq!(time(&s), text);
        }
    }
}
