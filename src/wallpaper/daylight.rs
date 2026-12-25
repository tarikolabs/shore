//! Whether it is day or night here, for the themes whose picture changes with
//! it, and how long until that changes. With a province typed for the weather
//! the sun decides, worked out on this PC; else seven in the morning and in
//! the evening do. Nothing is asked online.

use crate::calendar::dates::Day;
use crate::widgets::turkey;

const DAY_MIN: i64 = 24 * 60;
const MORNING: i64 = 7 * 60;
const EVENING: i64 = 19 * 60;

/// When the day begins and ends (minutes of the day).
fn hours(today: Day, place: &str) -> (i64, i64) {
    turkey::province(place).map_or((MORNING, EVENING), |at| {
        let times = turkey::prayers(today, at);
        // Sunrise and sunset, a few minutes to the safe side.
        (times[1], times[4])
    })
}

/// Whether it is night at `minute`, and the minutes until that changes.
fn at(minute: i64, (from, to): (i64, i64)) -> (bool, i64) {
    if (from..to).contains(&minute) {
        (false, to - minute)
    } else {
        (true, (from - minute).rem_euclid(DAY_MIN).max(1))
    }
}

/// The same for now, `place` being the weather's.
pub fn now(place: &str) -> (bool, i64) {
    let minute = crate::calendar::remind::now().rem_euclid(DAY_MIN);
    at(minute, hours(Day::today(), place))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_ends_in_the_morning_and_begins_in_the_evening() {
        let h = (MORNING, EVENING);
        assert_eq!(at(MORNING, h), (false, 12 * 60));
        assert_eq!(at(MORNING - 1, h), (true, 1));
        assert_eq!(at(EVENING - 1, h), (false, 1));
        assert_eq!(at(EVENING, h), (true, 12 * 60));
        assert_eq!(at(0, h), (true, MORNING));
    }

    #[test]
    fn the_sun_decides_where_the_province_is_known() {
        let (winter, summer) = (Day { year: 2026, month: 12, day: 24 }, Day { year: 2026, month: 6, day: 21 });
        let (a, b) = (hours(winter, "İstanbul"), hours(summer, "İstanbul"));
        assert!(a.0 > 8 * 60 && a.1 < 18 * 60, "{a:?}");
        assert!(b.0 < 6 * 60 && b.1 > 20 * 60, "{b:?}");
        assert_eq!(hours(winter, "Lizbon"), (MORNING, EVENING));
        assert_eq!(hours(winter, ""), (MORNING, EVENING));
    }
}
