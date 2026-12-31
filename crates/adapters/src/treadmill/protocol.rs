//! The bytes of the Fitness Machine Service. `docs/treadmill.md` lists the commands and the data.

use midmari_core::belt::Command;
use std::ops::RangeInclusive;

/// The short numbers of the service and its characteristics.
pub const SERVICE: u16 = 0x1826;
pub const DATA: u16 = 0x2ACD;
pub const SPEEDS: u16 = 0x2AD4;
pub const CONTROL: u16 = 0x2AD9;
pub const STATUS: u16 = 0x2ADA;

pub const ASK_CONTROL: &[u8] = &[0x00];
const ANSWER: u8 = 0x80;
const ACCEPTED: u8 = 0x01;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    StoppedByHand,
    SafetyKey,
    SpeedByHand(f64),
    /// Another app took the control over.
    LostControl,
}

pub fn bytes(command: Command) -> Vec<u8> {
    match command {
        Command::Start => vec![0x07],
        Command::Stop => vec![0x08, 0x01],
        Command::Speed(speed) => {
            let [low, high] = ((speed * 100.0).round() as u16).to_le_bytes();
            vec![0x02, low, high]
        }
    }
}

fn number(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// The speed in km/h, and the distance in meters when the treadmill sends it.
/// A message can come in two parts, and the second one has no speed.
pub fn data(data: &[u8]) -> Option<(f64, Option<f64>)> {
    let flags = number(data, 0)?;
    if flags & 1 != 0 {
        return None;
    }
    let speed = f64::from(number(data, 2)?) / 100.0;
    // The average speed comes before the distance.
    let at = if flags & 2 != 0 { 6 } else { 4 };
    let meters = (flags & 4 != 0)
        .then(|| data.get(at..at + 3))
        .flatten()
        .map(|b| f64::from(u32::from_le_bytes([b[0], b[1], b[2], 0])));
    Some((speed, meters))
}

/// The lowest and the highest speed in km/h.
pub fn speeds(data: &[u8]) -> Option<RangeInclusive<f64>> {
    let (low, high) = (number(data, 0)?, number(data, 2)?);
    let range = f64::from(low) / 100.0..=f64::from(high) / 100.0;
    (low > 0 && high >= low).then_some(range)
}

/// The first byte of the command that the treadmill answers, and whether it accepted it.
pub fn answer(data: &[u8]) -> Option<(u8, bool)> {
    match data {
        [ANSWER, command, result, ..] => Some((*command, *result == ACCEPTED)),
        _ => None,
    }
}

pub fn event(data: &[u8]) -> Option<Event> {
    match data {
        // A stop or a pause by a person.
        [0x02, ..] => Some(Event::StoppedByHand),
        [0x03, ..] => Some(Event::SafetyKey),
        [0x05, ..] => Some(Event::SpeedByHand(f64::from(number(data, 1)?) / 100.0)),
        [0xFF, ..] => Some(Event::LostControl),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_have_the_bytes_of_the_standard() {
        assert_eq!(bytes(Command::Start), [0x07]);
        assert_eq!(bytes(Command::Stop), [0x08, 0x01]);
        assert_eq!(bytes(Command::Speed(3.0)), [0x02, 0x2C, 0x01]);
        assert_eq!(bytes(Command::Speed(4.6)), [0x02, 0xCC, 0x01]);
    }

    #[test]
    fn the_flags_say_where_the_distance_is() {
        // Speed, distance, energy, and time, as a FitShow treadmill sends them.
        let sent = [
            0x84, 0x04, 0x2C, 0x01, 0x19, 0, 0, 1, 0, 0xFF, 0xFF, 0xFF, 30, 0,
        ];
        assert_eq!(data(&sent), Some((3.0, Some(25.0))));
        let with_average = [0x06, 0, 0x58, 0x02, 0x2C, 0x01, 0x10, 0x27, 0];
        assert_eq!(data(&with_average), Some((6.0, Some(10_000.0))));
        assert_eq!(data(&[0, 0, 0x64, 0]), Some((1.0, None)));
        assert_eq!(data(&[0x01, 0, 0x10, 0]), None, "the second part");
    }

    #[test]
    fn a_short_message_is_no_reading() {
        for part in [&[][..], &[0x84], &[0x84, 0x04, 0x2C]] {
            assert_eq!(data(part), None);
        }
        assert_eq!(data(&[0x04, 0, 0x64, 0, 1]), Some((1.0, None)));
        assert_eq!(event(&[0x05, 0x2C]), None);
        assert_eq!(answer(&[0x80, 0x07]), None);
    }

    #[test]
    fn a_range_needs_a_lowest_speed() {
        assert_eq!(speeds(&[0x64, 0, 0x20, 0x03, 0x0A, 0]), Some(1.0..=8.0));
        assert_eq!(speeds(&[0, 0, 0x20, 0x03, 0x0A, 0]), None);
        assert_eq!(speeds(&[0x20, 0x03, 0x64, 0, 0x0A, 0]), None);
    }

    #[test]
    fn answers_and_events_are_read() {
        assert_eq!(answer(&[0x80, 0x07, 0x01]), Some((0x07, true)));
        assert_eq!(answer(&[0x80, 0x02, 0x03]), Some((0x02, false)));
        assert_eq!(event(&[0x02, 0x01]), Some(Event::StoppedByHand));
        assert_eq!(event(&[0x03]), Some(Event::SafetyKey));
        assert_eq!(event(&[0x05, 0xF4, 0x01]), Some(Event::SpeedByHand(5.0)));
        assert_eq!(event(&[0x04]), None);
    }
}
