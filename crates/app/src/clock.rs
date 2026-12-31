//! The clock on the wall, in the time zone of the system.

use crate::words::{list, tr};
use jiff::civil::{Date, Weekday};
use jiff::{Span, Timestamp};
use midmari_adapters::platform::zone;
use slint::SharedString;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Moment {
    /// Seconds since 1970, in UTC.
    pub unix: i64,
    /// Days since 1970-01-01, where you are.
    pub day: i32,
    /// Minutes after midnight, where you are.
    pub minute: f64,
}

impl Moment {
    pub fn now() -> Self {
        let now = Timestamp::now().to_zoned_datetime(zone());
        Self::at(now.timestamp().as_second(), now.offset().seconds())
    }

    fn at(unix: i64, offset: i32) -> Self {
        let local = unix + i64::from(offset);
        Self {
            unix,
            day: local.div_euclid(86_400) as i32,
            minute: local.rem_euclid(86_400) as f64 / 60.0,
        }
    }
}

fn date(day: i32) -> Date {
    let start = Date::constant(1970, 1, 1);
    start.checked_add(Span::new().days(day)).unwrap_or(start)
}

/// The first moment of a day and of the next one, in seconds since 1970.
pub fn bounds(day: i32) -> (i64, i64) {
    let midnight = |day: i32| {
        let start = date(day).to_zoned_datetime(zone());
        start.map_or(i64::from(day) * 86_400, |z| z.timestamp().as_second())
    };
    (midnight(day), midnight(day + 1))
}

/// A moment on the clock of a day, in minutes after its midnight. One of another day gives an end of this one.
pub fn on_clock(unix: i64, day: i32) -> f64 {
    let there = Timestamp::from_second(unix).unwrap_or_default();
    let offset = zone().to_offset(there).seconds();
    let moment = Moment::at(unix, offset);
    (f64::from(moment.day - day) * 1440.0 + moment.minute).clamp(0.0, 1440.0)
}

/// The moment at a minute of a day.
pub fn moment(day: i32, minute: f64) -> i64 {
    let clock = date(day).at(0, 0, 0, 0);
    let clock = clock.checked_add(Span::new().minutes(minute.round() as i64));
    let there = clock.and_then(|clock| clock.to_zoned_datetime(zone()));
    there.map_or(bounds(day).0, |z| z.timestamp().as_second())
}

/// Such as "Monday".
pub fn weekday(day: i32) -> SharedString {
    match date(day).weekday() {
        Weekday::Monday => tr!("Monday"),
        Weekday::Tuesday => tr!("Tuesday"),
        Weekday::Wednesday => tr!("Wednesday"),
        Weekday::Thursday => tr!("Thursday"),
        Weekday::Friday => tr!("Friday"),
        Weekday::Saturday => tr!("Saturday"),
        Weekday::Sunday => tr!("Sunday"),
    }
}

/// Such as "every Monday". The word for "every" can depend on the day.
pub fn every(day: i32) -> SharedString {
    match date(day).weekday() {
        Weekday::Monday => tr!("Every Monday"),
        Weekday::Tuesday => tr!("Every Tuesday"),
        Weekday::Wednesday => tr!("Every Wednesday"),
        Weekday::Thursday => tr!("Every Thursday"),
        Weekday::Friday => tr!("Every Friday"),
        Weekday::Saturday => tr!("Every Saturday"),
        Weekday::Sunday => tr!("Every Sunday"),
    }
}

/// "Today", "Yesterday", or a name such as "Monday, 28 December".
pub fn day_name(day: i32, today: i32) -> SharedString {
    match today - day {
        0 => tr!("Today"),
        1 => tr!("Yesterday"),
        _ => {
            let n = date(day).day();
            let date = match date(day).month() {
                1 => tr!("{0} January", n),
                2 => tr!("{0} February", n),
                3 => tr!("{0} March", n),
                4 => tr!("{0} April", n),
                5 => tr!("{0} May", n),
                6 => tr!("{0} June", n),
                7 => tr!("{0} July", n),
                8 => tr!("{0} August", n),
                9 => tr!("{0} September", n),
                10 => tr!("{0} October", n),
                11 => tr!("{0} November", n),
                _ => tr!("{0} December", n),
            };
            list([weekday(day), date])
        }
    }
}

/// The next day with this number in its month, from today on.
pub fn next_with(number: i8, today: i32) -> Option<i32> {
    // Each number comes at least once in two months.
    (today..today + 62).find(|day| date(*day).day() == number)
}

/// The last day with this number in its month, up to today.
pub fn last_with(number: i8, today: i32) -> Option<i32> {
    let mut days = (today - 61..=today).rev();
    days.find(|day| date(*day).day() == number)
}

/// Such as "2026-12-28", for the name of a file.
pub fn file_date(day: i32) -> String {
    date(day).to_string()
}

/// Such as "Mon".
pub fn weekday_name(day: i32) -> SharedString {
    match date(day).weekday() {
        Weekday::Monday => tr!("Mon"),
        Weekday::Tuesday => tr!("Tue"),
        Weekday::Wednesday => tr!("Wed"),
        Weekday::Thursday => tr!("Thu"),
        Weekday::Friday => tr!("Fri"),
        Weekday::Saturday => tr!("Sat"),
        Weekday::Sunday => tr!("Sun"),
    }
}

/// Such as "28 Dec".
pub fn short_date(day: i32) -> SharedString {
    let n = date(day).day();
    match date(day).month() {
        1 => tr!("{0} Jan", n),
        2 => tr!("{0} Feb", n),
        3 => tr!("{0} Mar", n),
        4 => tr!("{0} Apr", n),
        5 => tr!("{0} May", n),
        6 => tr!("{0} Jun", n),
        7 => tr!("{0} Jul", n),
        8 => tr!("{0} Aug", n),
        9 => tr!("{0} Sep", n),
        10 => tr!("{0} Oct", n),
        11 => tr!("{0} Nov", n),
        _ => tr!("{0} Dec", n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_starts_at_midnight_where_you_are() {
        // 2026-12-28, 23:30 in UTC, which is 02:30 of the next day three hours to the east.
        let unix = 1_798_500_600;
        let here = Moment::at(unix, 3 * 3600);
        assert_eq!((here.day, here.minute), (20_816, 150.0));
        assert_eq!(Moment::at(unix, 0).day, 20_815);
    }

    #[test]
    fn a_day_is_as_long_as_its_bounds() {
        let (from, to) = bounds(20_816);
        assert_eq!(to - from, 86_400);
        assert_eq!(
            (on_clock(from, 20_816), on_clock(to, 20_816)),
            (0.0, 1440.0)
        );
        assert_eq!(on_clock(from + 34_200, 20_816), 570.0);
        assert_eq!(on_clock(from - 60, 20_816), 0.0);
        assert_eq!(moment(20_816, 570.0), from + 34_200);
        assert_eq!(moment(20_816, 1440.0), to);
    }

    #[test]
    fn a_number_is_the_next_day_with_it() {
        // Today is 28 December 2026.
        let next = |n| next_with(n, 20_815).map(short_date);
        assert_eq!(next(28), Some("28 Dec".into()));
        assert_eq!(next(4), Some("4 Jan".into()));
        assert_eq!(next(0), None);
        assert_eq!(next(32), None);
        // 1 February 2027. That month has no day 31.
        assert_eq!(next_with(31, 20_850).map(short_date), Some("31 Mar".into()));
    }

    #[test]
    fn a_number_is_the_last_day_with_it() {
        let last = |n| last_with(n, 20_815).map(short_date);
        assert_eq!(last(28), Some("28 Dec".into()));
        assert_eq!(last(30), Some("30 Nov".into()));
        assert_eq!(last(32), None);
        // 1 March 2027. February has no day 31.
        assert_eq!(last_with(31, 20_878).map(short_date), Some("31 Jan".into()));
    }

    #[test]
    fn a_day_has_its_name() {
        assert_eq!(day_name(20_815, 20_817), "Monday, 28 December");
        assert_eq!(day_name(20_816, 20_817), "Yesterday");
        assert_eq!(
            (weekday_name(20_815), short_date(20_815)),
            ("Mon".into(), "28 Dec".into())
        );
    }
}
