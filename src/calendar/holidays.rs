//! Turkey's official holidays (law 2429), eves included. The feasts follow
//! the moon, so their days are written down, up to 2035, from the list of the
//! Presidency of Religious Affairs (vakithesaplama.diyanet.gov.tr, read
//! 2026-12-23). Needs no network.

use std::sync::atomic::{AtomicBool, Ordering};

use super::dates::Day;
use super::ics::Event;
use super::words::DAY_MIN;
use crate::i18n::{tr, trf};

static ON: AtomicBool = AtomicBool::new(true);

/// `[calendar] holidays`.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The first day of each Ramadan Feast (three days) and Sacrifice Feast
/// (four): year, month, day.
const RAMADAN: [(i32, u8, u8); 11] =
    [(2026, 3, 20), (2027, 3, 9), (2028, 2, 26), (2029, 2, 14), (2030, 2, 4), (2031, 1, 24), (2032, 1, 14), (2033, 1, 2), (2033, 12, 23), (2034, 12, 12), (2035, 12, 1)];
const SACRIFICE: [(i32, u8, u8); 10] =
    [(2026, 5, 27), (2027, 5, 16), (2028, 5, 5), (2029, 4, 24), (2030, 4, 13), (2031, 4, 2), (2032, 3, 22), (2033, 3, 11), (2034, 3, 1), (2035, 2, 18)];

/// The same day every year: month, day, name, and whether it starts at 13:00.
const YEARLY: [(u8, u8, &str, bool); 8] = [
    (1, 1, k!("New Year's Day"), false),
    (4, 23, k!("National Sovereignty and Children's Day"), false),
    (5, 1, k!("Labour and Solidarity Day"), false),
    (5, 19, k!("Commemoration of Atatürk, Youth and Sports Day"), false),
    (7, 15, k!("Democracy and National Unity Day"), false),
    (8, 30, k!("Victory Day"), false),
    (10, 28, k!("Eve of Republic Day"), true),
    (10, 29, k!("Republic Day"), false),
];

/// How far ahead the next one is looked for.
const AHEAD: i64 = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Holiday {
    pub name: String,
    /// Only from 13:00 on.
    pub half: bool,
}

/// A day's holidays; two can fall on one day.
pub fn on(d: Day) -> Vec<Holiday> {
    if ON.load(Ordering::Relaxed) { of(d) } else { Vec::new() }
}

fn of(d: Day) -> Vec<Holiday> {
    let mut out = Vec::new();
    for (firsts, days, feast, eve) in [(&RAMADAN[..], 3, k!("Ramadan Feast"), k!("Eve of the Ramadan Feast")), (&SACRIFICE[..], 4, k!("Sacrifice Feast"), k!("Eve of the Sacrifice Feast"))] {
        for &(year, month, day) in firsts {
            match d.number() - (Day { year, month, day }).number() {
                -1 => out.push(Holiday { name: tr(eve).into(), half: true }),
                n if (0..days).contains(&n) => out.push(Holiday { name: trf("{}, day {}", &[&tr(feast), &(n + 1)]), half: false }),
                _ => {}
            }
        }
    }
    out.extend(YEARLY.iter().filter(|y| (y.0, y.1) == (d.month, d.day)).map(|y| Holiday { name: tr(y.2).into(), half: y.3 }));
    out
}

/// The next one after `d`.
pub fn next(d: Day) -> Option<(Day, Holiday)> {
    (1..=AHEAD).map(|n| Day::from_number(d.number() + n)).find_map(|day| on(day).into_iter().next().map(|h| (day, h)))
}

/// As lines of the day's list.
pub fn events(d: Day) -> Vec<Event> {
    let midnight = d.number() * DAY_MIN;
    let one = |h: Holiday| Event { title: h.name.into(), start: midnight + if h.half { 13 * 60 } else { 0 }, end: midnight + DAY_MIN, all_day: !h.half, join: None };
    on(d).into_iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: i32, month: u8, day: u8) -> Day {
        Day { year, month, day }
    }

    #[test]
    fn the_feasts_of_2027_and_their_eves_are_where_the_official_list_has_them() {
        let half = |day| of(day).iter().map(|h| h.half).collect::<Vec<_>>();
        assert_eq!((half(d(2027, 3, 8)), half(d(2027, 3, 9)), half(d(2027, 3, 11)), half(d(2027, 3, 12))), (vec![true], vec![false], vec![false], vec![]));
        assert_eq!((half(d(2027, 5, 14)), half(d(2027, 5, 15)), half(d(2027, 5, 18))), (vec![], vec![true], vec![false]));
        assert_eq!(of(d(2027, 5, 19)).len(), 2, "the feast's last day is Youth and Sports Day too");
    }

    #[test]
    fn every_year_written_down_has_all_its_feast_days() {
        for year in 2026..=2035 {
            let days = |from: &[(i32, u8, u8)]| from.iter().filter(|f| f.0 == year).count();
            assert!(days(&SACRIFICE) == 1 && days(&RAMADAN) == if year == 2033 { 2 } else { 1 }, "{year}");
        }
        // About a lunar year apart: no slip of the pen.
        for list in [&RAMADAN[..], &SACRIFICE[..]] {
            for two in list.windows(2) {
                let gap = d(two[1].0, two[1].1, two[1].2).number() - d(two[0].0, two[0].1, two[0].2).number();
                assert!((353..=356).contains(&gap), "{two:?}: {gap}");
            }
        }
    }

    #[test]
    fn the_next_one_after_a_day_is_found() {
        assert_eq!(next(d(2026, 12, 23)).map(|n| n.0), Some(d(2027, 1, 1)));
        assert_eq!(next(d(2027, 1, 1)).map(|n| n.0), Some(d(2027, 3, 8)));
    }

    #[test]
    fn an_eve_starts_at_one_and_a_full_day_is_all_day() {
        let e = events(d(2027, 10, 28)).remove(0);
        assert_eq!((e.all_day, e.start.rem_euclid(DAY_MIN)), (false, 780));
        assert!(events(d(2027, 10, 29))[0].all_day && events(d(2027, 10, 27)).is_empty());
    }
}
