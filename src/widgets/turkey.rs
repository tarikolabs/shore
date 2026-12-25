//! For people in Turkey: the central bank's exchange rates, and prayer times
//! worked out here for the province the weather is for. Both start off.

use std::sync::Mutex;

use crate::calendar::dates::Day;
use crate::events::{AppEvent, EventSender};
use crate::log;
use crate::net::Net;
use crate::search::fold;

/// Set once each working day at 15:30.
const RATES: &str = "https://www.tcmb.gov.tr/kurlar/today.xml";

/// What a dollar and a euro cost in lira (the bank's selling rate).
#[derive(Clone, Debug, PartialEq)]
pub struct Rates {
    /// The day they are of, as "22.12".
    pub day: String,
    pub usd: f32,
    pub eur: f32,
}

/// What is between `<tag…>` and `</tag>` in `xml`.
fn inside<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let rest = &xml[xml.find(&format!("<{tag}>"))? + tag.len() + 2..];
    Some(&rest[..rest.find('<')?])
}

fn read_rates(xml: &str) -> Option<Rates> {
    let one = |code: &str| -> Option<f32> {
        let from = &xml[xml.find(&format!("CurrencyCode=\"{code}\""))?..];
        let currency = &from[..from.find("</Currency>")?];
        let v: f32 = inside(currency, "ForexSelling")?.trim().parse().ok()?;
        (v.is_finite() && v > 0.0).then_some(v)
    };
    let from = &xml[xml.find("Tarih=\"")? + 7..];
    let day = from.get(..5).filter(|d| d.chars().all(|c| c.is_ascii_digit() || c == '.'))?;
    Some(Rates { day: day.into(), usd: one("USD")?, eur: one("EUR")? })
}

/// The newest rates, for the sums in Search.
static KEPT: Mutex<Option<Rates>> = Mutex::new(None);

pub fn kept() -> Option<Rates> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Asks the central bank; comes as `AppEvent::Rates`. Nothing is sent.
pub fn fetch_rates(tx: EventSender) {
    crate::net::spawn("rates", move || {
        let got = Net::new().and_then(|n| n.bytes(RATES)).inspect_err(|e| log::debug(&format!("rates failed: {e}"))).ok().flatten();
        let got = got.and_then(|b| read_rates(&String::from_utf8_lossy(&b)));
        if got.is_some() {
            *KEPT.lock().unwrap_or_else(|e| e.into_inner()) = got.clone();
        }
        tx.send(AppEvent::Rates(got));
    });
}

/// "51,47", as written in Turkey.
pub fn money(v: f32) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// The middle of every province: name, latitude, longitude.
const PROVINCES: [(&str, f64, f64); 81] = [
    ("adana", 37.00, 35.32), ("adiyaman", 37.76, 38.28), ("afyonkarahisar", 38.76, 30.54), ("agri", 39.72, 43.05), ("aksaray", 38.37, 34.03),
    ("amasya", 40.65, 35.83), ("ankara", 39.93, 32.86), ("antalya", 36.89, 30.70), ("ardahan", 41.11, 42.70), ("artvin", 41.18, 41.82),
    ("aydin", 37.85, 27.85), ("balikesir", 39.65, 27.88), ("bartin", 41.64, 32.34), ("batman", 37.88, 41.13), ("bayburt", 40.26, 40.23),
    ("bilecik", 40.14, 29.98), ("bingol", 38.88, 40.50), ("bitlis", 38.40, 42.11), ("bolu", 40.74, 31.61), ("burdur", 37.72, 30.29),
    ("bursa", 40.18, 29.07), ("canakkale", 40.15, 26.41), ("cankiri", 40.60, 33.62), ("corum", 40.55, 34.95), ("denizli", 37.78, 29.09),
    ("diyarbakir", 37.91, 40.23), ("duzce", 40.84, 31.16), ("edirne", 41.68, 26.56), ("elazig", 38.67, 39.22), ("erzincan", 39.75, 39.49),
    ("erzurum", 39.90, 41.27), ("eskisehir", 39.78, 30.52), ("gaziantep", 37.07, 37.38), ("giresun", 40.91, 38.39), ("gumushane", 40.46, 39.48),
    ("hakkari", 37.57, 43.74), ("hatay", 36.20, 36.16), ("igdir", 39.92, 44.05), ("isparta", 37.76, 30.55), ("istanbul", 41.01, 28.98),
    ("izmir", 38.42, 27.14), ("kahramanmaras", 37.58, 36.93), ("karabuk", 41.20, 32.62), ("karaman", 37.18, 33.22), ("kars", 40.60, 43.10),
    ("kastamonu", 41.38, 33.78), ("kayseri", 38.73, 35.49), ("kirikkale", 39.85, 33.52), ("kirklareli", 41.74, 27.22), ("kirsehir", 39.15, 34.16),
    ("kilis", 36.72, 37.12), ("kocaeli", 40.77, 29.92), ("konya", 37.87, 32.48), ("kutahya", 39.42, 29.98), ("malatya", 38.35, 38.31),
    ("manisa", 38.61, 27.43), ("mardin", 37.31, 40.74), ("mersin", 36.80, 34.63), ("mugla", 37.22, 28.36), ("mus", 38.73, 41.49),
    ("nevsehir", 38.62, 34.71), ("nigde", 37.97, 34.68), ("ordu", 40.98, 37.88), ("osmaniye", 37.07, 36.25), ("rize", 41.02, 40.52),
    ("sakarya", 40.77, 30.40), ("samsun", 41.29, 36.33), ("siirt", 37.93, 41.95), ("sinop", 42.03, 35.15), ("sivas", 39.75, 37.02),
    ("sanliurfa", 37.16, 38.79), ("sirnak", 37.52, 42.46), ("tekirdag", 40.98, 27.51), ("tokat", 40.31, 36.55), ("trabzon", 41.00, 39.72),
    ("tunceli", 39.11, 39.55), ("usak", 38.68, 29.41), ("van", 38.49, 43.38), ("yalova", 40.65, 29.27), ("yozgat", 39.82, 34.81),
    ("zonguldak", 41.45, 31.79),
];

/// Where the province named in `place` is ("Çankaya, Ankara" too).
pub fn province(place: &str) -> Option<(f64, f64)> {
    let place = fold(place);
    place.split(|c: char| !c.is_alphanumeric()).find_map(|w| PROVINCES.iter().find(|p| p.0 == w)).map(|p| (p.1, p.2))
}

/// The six times' names, in their order (in English: `tr` where shown).
pub const NAMES: [&str; 6] = [k!("Fajr"), k!("Sunrise"), k!("Dhuhr"), k!("Asr"), k!("Maghrib"), k!("Isha")];

/// Turkey's clocks are three hours ahead all year.
const ZONE: f64 = 3.0;

/// The sun's declination (radians) and the equation of time (hours).
fn sun(julian: f64) -> (f64, f64) {
    let d = julian - 2_451_545.0;
    let g = (357.529 + 0.985_600_28 * d).to_radians();
    let q = (280.459 + 0.985_647_36 * d).rem_euclid(360.0);
    let l = (q + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let e = (23.439 - 0.000_000_36 * d).to_radians();
    let ascension = (e.cos() * l.sin()).atan2(l.cos()).to_degrees() / 15.0;
    let off = q / 15.0 - ascension;
    ((e.sin() * l.sin()).asin(), off - 24.0 * (off / 24.0).round())
}

/// The six times (minutes of the day) at a place in Turkey, by the angles
/// and margins of the Presidency of Religious Affairs. Its own tables may
/// differ by a minute or two, more in far districts.
pub fn prayers(d: Day, (lat, lon): (f64, f64)) -> [i64; 6] {
    // Midnight UTC of that day.
    let julian = d.number() as f64 + 2_440_587.5;
    let lat = lat.to_radians();
    let at = |hour: f64| sun(julian + (hour - ZONE) / 24.0);
    let noon = |hour: f64| 12.0 + ZONE - lon / 15.0 - at(hour).1;
    // When the sun is `angle` degrees below the horizon, near `hour`.
    let below = |angle: f64, hour: f64, side: f64| {
        let dec = at(hour).0;
        let c = (-angle.to_radians().sin() - lat.sin() * dec.sin()) / (lat.cos() * dec.cos());
        noon(hour) + side * c.clamp(-1.0, 1.0).acos().to_degrees() / 15.0
    };
    // A shadow as long as its thing, and what it was at noon.
    let height = (1.0 / (1.0 + (lat - at(15.5).0).abs().tan())).atan().to_degrees();
    let hours = [
        below(18.0, 5.0, -1.0),
        below(0.833, 7.0, -1.0) - 7.0 / 60.0,
        noon(12.0) + 5.0 / 60.0,
        below(-height, 15.5, 1.0) + 4.0 / 60.0,
        below(0.833, 18.0, 1.0) + 7.0 / 60.0,
        below(17.0, 19.5, 1.0),
    ];
    hours.map(|h| (h * 60.0).round() as i64)
}

/// The times to show at `minute` of `today`, and which comes next. After
/// the last one they are tomorrow's.
pub fn shown(today: Day, minute: i64, at: (f64, f64)) -> ([i64; 6], usize) {
    let now = prayers(today, at);
    match now.iter().position(|t| *t > minute) {
        Some(i) => (now, i),
        None => (prayers(Day::from_number(today.number() + 1), at), 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_banks_rates_are_read_and_nonsense_is_not() {
        let xml = "<Tarih_Date Tarih=\"22.12.2026\" Date=\"12/22/2026\"><Currency Kod=\"USD\" CurrencyCode=\"USD\"><ForexSelling>51.4670</ForexSelling></Currency>\
                   <Currency Kod=\"EUR\" CurrencyCode=\"EUR\"><ForexSelling>60.1</ForexSelling></Currency></Tarih_Date>";
        let r = read_rates(xml).unwrap();
        assert_eq!((r.day.as_str(), money(r.usd).as_str(), money(r.eur).as_str()), ("22.12", "51,47", "60,10"));
        assert_eq!(read_rates("<html>Hata</html>"), None);
        assert_eq!(read_rates(&xml.replace("51.4670", "")), None);
    }

    #[test]
    fn a_province_is_found_however_it_is_written() {
        assert_eq!(province("İSTANBUL"), Some((41.01, 28.98)));
        assert_eq!(province("istanbul"), province("Kadıköy, İstanbul"));
        assert!(province("Şanlıurfa").is_some() && province("Muş").is_some() && province("Iğdır").is_some());
        assert_eq!((province("Lizbon"), province("")), (None, None));
    }

    #[test]
    fn the_times_are_those_of_the_presidency_within_two_minutes() {
        let known = [
            ((2026, 12, 23), (41.0082, 28.9784), [(6, 47), (8, 19), (13, 8), (15, 26), (17, 47), (19, 14)]),
            ((2026, 6, 21), (39.9334, 32.8597), [(3, 17), (5, 13), (12, 55), (16, 53), (20, 28), (22, 15)]),
            ((2026, 3, 15), (37.9144, 40.2306), [(5, 3), (6, 24), (12, 33), (15, 53), (18, 33), (19, 48)]),
        ];
        for ((year, month, day), at, times) in known {
            for (got, (h, m)) in prayers(Day { year, month, day }, at).into_iter().zip(times) {
                assert!((got - (h * 60 + m)).abs() <= 2, "{got} for {h}:{m}");
            }
        }
    }

    #[test]
    fn after_the_last_prayer_tomorrows_first_is_next() {
        let (d, at) = (Day { year: 2026, month: 12, day: 23 }, (41.0082, 28.9784));
        assert_eq!(shown(d, 14 * 60, at).1, 3);
        assert_eq!(shown(d, 23 * 60, at), (prayers(Day { year: 2026, month: 12, day: 24 }, at), 0));
    }

    #[test]
    #[ignore = "asks the central bank"]
    fn live_rates_come() {
        let r = Net::new().and_then(|n| n.bytes(RATES)).unwrap().and_then(|b| read_rates(&String::from_utf8_lossy(&b))).unwrap();
        println!("rates: of {}, dollar {}, euro {}", r.day, money(r.usd), money(r.eur));
    }
}
