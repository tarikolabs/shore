//! A city photo for the Today section and for Start: another one each day,
//! of those that are here already. Nothing is fetched for it: the photos
//! built in are always here, and the others come with the Cities tab.

use std::path::PathBuf;

use super::sources::{self, Section};
use super::{Pixels, dir};
use crate::calendar::dates::Day;
use crate::events::{AppEvent, EventSender};
use crate::log;
use crate::net;
use crate::render::image::decode_pixels;

/// The size kept of each of the day's city photos (the cards are too small).
pub const SIZE: (u32, u32) = (1080, 720);

pub fn folder() -> PathBuf {
    dir().join("city")
}

pub fn file(id: &str) -> PathBuf {
    folder().join(format!("{id}.jpg"))
}

/// Whether a larger copy of `id` is wanted here.
pub fn wants(id: &str) -> bool {
    sources::section_of(id) == Some(Section::City)
}

/// Day `day`'s one among those that are here.
fn pick<T: Clone>(here: &[T], day: i64) -> Option<T> {
    (!here.is_empty()).then(|| here[day.rem_euclid(here.len() as i64) as usize].clone())
}

/// Reads today's on a thread of its own; comes as `AppEvent::CityPhoto`.
pub fn look(tx: EventSender) {
    net::spawn("city photo", move || {
        let day = Day::today().number();
        let here: Vec<String> = sources::of_day(Section::City, day).into_iter().map(|p| p.id).filter(|id| sources::built_in(id).is_some() || file(id).exists()).collect();
        let bytes = pick(&here, day).and_then(|id| sources::built_in(&id).map(<[u8]>::to_vec).or_else(|| std::fs::read(file(&id)).ok()));
        match bytes.map(|b| decode_pixels(&b, SIZE.0)) {
            Some(Ok((w, h, px))) => tx.send(AppEvent::CityPhoto(Pixels { w, h, px })),
            Some(Err(e)) => log::debug(&format!("city photo: {e}")),
            None => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_day_has_another_photo_while_there_are_several() {
        let here = ["a", "b", "c"];
        assert_eq!([0, 1, 2, 3, -1].map(|d| pick(&here, d).unwrap()), ["a", "b", "c", "a", "c"]);
        assert_eq!(pick::<&str>(&[], 5), None);
    }

    #[test]
    fn only_city_photos_from_the_network_are_kept_larger() {
        let city = sources::all(Section::City);
        assert!(city.iter().filter(|p| p.id.starts_with("gh-")).all(|p| wants(&p.id)));
        assert!(!wants(&sources::all(Section::Nature)[0].id) && !wants("in-new-york-bay"));
    }
}
