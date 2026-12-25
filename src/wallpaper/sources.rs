//! Where the pictures come from: the tab's sections, each day's list for
//! one, and the addresses. `gh-…` is a picture in one of two collections on
//! GitHub, `in-…` one built into the program (`BUILT_IN`), `my-…` one of
//! the user's own (`mine`). Which pictures there are is
//! written down in `github.txt`, so only the pictures themselves are fetched.
//! (The project's own sources are blocked on the PC this copy is for.)

use serde::{Deserialize, Serialize};

use crate::net::url_encode;

const GITHUB: &str = "https://raw.githubusercontent.com";
/// `from <collection> <commit>`, then a line for each picture in it: section,
/// name here, path there. The commit is the state that was looked through:
/// what is added or changed there later never shows here.
const LISTED: &str = include_str!("github.txt");
/// The cards are made from the full pictures (about 1.3 MB each), so only
/// this many show at a time…
const AT_A_TIME: usize = 24;
/// …and this many of them are others the next day.
const NEW_A_DAY: i64 = 3;
pub const THUMB: (u32, u32) = (320, 180);

/// Pictures that come with the program, first in their section every day:
/// (section, name, the JPEG). Whose they are is in
/// `own/CREDITS.txt`; add none whose licence doesn't allow it.
const BUILT_IN: [(&str, &str, &[u8]); 2] = [
    ("city", "new-york-bay", include_bytes!("own/new-york-bay.jpg")),
    ("city", "new-york-dusk", include_bytes!("own/new-york-dusk.jpg")),
];

/// The bytes of a picture built in, by its id.
pub fn built_in(id: &str) -> Option<&'static [u8]> {
    let name = id.strip_prefix("in-")?;
    BUILT_IN.iter().find(|b| b.1 == name).map(|b| b.2)
}

fn built_ins(section: Section) -> Vec<Picture> {
    BUILT_IN.iter().filter(|b| b.0 == section.name()).map(|b| Picture { id: format!("in-{}", b.1), title: String::new() }).collect()
}

/// One row of chips in the tab, in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    /// First, as it is what this app is about; two photos need no network.
    #[default]
    City,
    /// The user's own pictures.
    Mine,
    Calm,
    // With the names of sections there were before: a config may have them.
    #[serde(alias = "photos", alias = "today")]
    Nature,
    Flowers,
    Space,
    Minimal,
    #[serde(alias = "anime", alias = "ghibli")]
    Drawings,
}

/// Every section with its name in config.toml and on its chip (English:
/// `tr` where shown).
pub const SECTIONS: [(Section, &str, &str); 8] = [
    (Section::City, "city", k!("City")),
    (Section::Mine, "mine", k!("My folder")),
    (Section::Calm, "calm", k!("Calm")),
    (Section::Nature, "nature", k!("Nature")),
    (Section::Flowers, "flowers", k!("Flowers")),
    (Section::Space, "space", k!("Space")),
    (Section::Minimal, "minimal", k!("Minimal")),
    (Section::Drawings, "drawings", k!("Drawings")),
];

impl Section {
    fn entry(self) -> (Section, &'static str, &'static str) {
        SECTIONS.into_iter().find(|s| s.0 == self).unwrap_or(SECTIONS[0])
    }

    pub fn name(self) -> &'static str {
        self.entry().1
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    /// Its name here; safe as (part of) a file name.
    pub id: String,
    pub title: String,
}

/// Only plain names: an id becomes part of a path. Those of the sources there
/// were before are still known, so their files are tidied away.
fn safe_id(id: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    let known = ["gh-", "in-", "wm-", super::mine::PREFIX, "OHR.", "wh-", "ps-"].iter().any(|p| id.starts_with(p));
    known && id.len() <= 120 && id.chars().all(plain) && !id.contains("..")
}

/// A picture written down in `github.txt`.
struct Line {
    /// Its collection and commit, as in an address.
    from: (&'static str, &'static str),
    section: &'static str,
    /// Its name here, after `gh-`.
    name: &'static str,
    path: &'static str,
}

fn listed() -> impl Iterator<Item = Line> {
    let mut from = ("", "");
    LISTED.lines().filter_map(move |l| {
        let (section, rest) = l.split_once(' ')?;
        let (name, path) = rest.split_once(' ')?;
        if section == "from" {
            from = (name, path);
            return None;
        }
        Some(Line { from, section, name, path })
    })
}

/// The ones of `all` that show on day `day`: a window that moves on.
/// At most `room` of them.
fn window<T: Clone>(all: &[T], day: i64, room: usize) -> Vec<T> {
    let start = (day * NEW_A_DAY).rem_euclid(all.len().max(1) as i64) as usize;
    all.iter().cycle().skip(start).take(all.len().min(room)).cloned().collect()
}

/// All pictures of a section on GitHub, those of both collections mixed.
fn on_github(section: Section) -> Vec<Picture> {
    let mut names: Vec<&str> = listed().filter(|l| l.section == section.name()).map(|l| l.name).collect();
    names.sort_unstable();
    names.into_iter().map(|name| Picture { id: format!("gh-{name}"), title: String::new() }).collect()
}

/// All pictures of a section: those built in, then those on GitHub.
pub fn all(section: Section) -> Vec<Picture> {
    let mut all = built_ins(section);
    all.extend(on_github(section));
    all
}

/// Day `day`'s pictures of a section: the built-in ones, then the day's share
/// of the rest, today's own first.
pub fn of_day(section: Section, day: i64) -> Vec<Picture> {
    if section == Section::Mine {
        return super::mine::list(day);
    }
    let mut today = built_ins(section);
    let room = AT_A_TIME.saturating_sub(today.len());
    today.extend(window(&on_github(section), day, room));
    today
}

/// Where a picture is. GitHub has the full one only.
pub fn address(id: &str) -> Option<String> {
    let id = id.strip_prefix("gh-")?;
    let Line { from: (collection, commit), path, .. } = listed().find(|l| l.name == id)?;
    let path: Vec<String> = path.split('/').map(url_encode).collect();
    Some(format!("{GITHUB}/{collection}/{commit}/{}", path.join("/")))
}

/// The section a picture from GitHub is in.
pub fn section_of(id: &str) -> Option<Section> {
    let name = id.strip_prefix("gh-")?;
    let section = listed().find(|l| l.name == name)?.section;
    SECTIONS.iter().find(|s| s.1 == section).map(|s| s.0)
}

/// Starts as a JPEG or PNG does.
pub fn is_picture(bytes: &[u8]) -> bool {
    bytes.len() > 1024 && (bytes.starts_with(&[0xFF, 0xD8, 0xFF]) || bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
}

pub fn file_name(id: &str, (w, h): (u32, u32)) -> String {
    format!("{id}_{w}x{h}.jpg")
}

/// Which picture a file of ours shows.
pub fn id_of_file(name: &str) -> Option<&str> {
    let id = name.strip_suffix(".jpg")?.rsplit_once('_')?.0;
    safe_id(id).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashSet;

    const HD: (u32, u32) = (1920, 1080);

    #[test]
    fn every_picture_written_down_can_be_used() {
        let from: Vec<&str> = LISTED.lines().filter(|l| l.starts_with("from ")).collect();
        assert!(from.len() == 2 && LISTED.starts_with("from "));
        assert_eq!(listed().count(), LISTED.lines().count() - from.len());
        let names: HashSet<&str> = listed().map(|l| l.name).collect();
        assert_eq!(names.len(), listed().count(), "one is there twice");
        for l in listed() {
            let (collection, commit) = l.from;
            assert!(commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()), "{commit}");
            assert!(SECTIONS.iter().any(|s| s.1 == l.section), "{}", l.section);
            assert!(safe_id(&format!("gh-{}", l.name)), "{}", l.name);
            let url = address(&format!("gh-{}", l.name)).unwrap();
            assert!(url.starts_with(&format!("{GITHUB}/{collection}/{commit}/")) && !url.contains([' ', '(', '#', '?']) && !url.contains(".."), "{url}");
        }
    }

    #[test]
    fn every_section_has_pictures_and_others_come_each_day() {
        for (s, name, _) in SECTIONS.into_iter().filter(|s| s.0 != Section::Mine) {
            let (today, tomorrow) = (of_day(s, 20_000), of_day(s, 20_001));
            assert!((8..=AT_A_TIME).contains(&today.len()), "{name}: {}", today.len());
            let built = built_ins(s);
            assert!(today.starts_with(&built) && tomorrow.starts_with(&built), "{name}: the built-in ones come first");
            // The next day's first is here already, so only a few are fetched.
            let (today, tomorrow) = (&today[built.len()..], &tomorrow[built.len()..]);
            assert!(today[0] != tomorrow[0] && today.contains(&tomorrow[0]), "{name}");
        }
        let all: Vec<i64> = (0..40).collect();
        assert_eq!(window(&all, 0, AT_A_TIME), (0..24).collect::<Vec<_>>());
        assert_eq!(window(&all, 13, AT_A_TIME)[..3], [39, 0, 1]);
        assert_eq!(window(&all, 0, 22).len(), 22);
        assert_eq!(window(&[1, 2], 1, AT_A_TIME), [2, 1]);
        assert!(window::<i64>(&[], 5, AT_A_TIME).is_empty());
    }

    #[test]
    fn the_new_york_photos_come_with_the_program_in_city() {
        let city: Vec<String> = of_day(Section::City, 0).into_iter().map(|p| p.id).collect();
        assert_eq!(city[..2], ["in-new-york-bay", "in-new-york-dusk"]);
        for id in &city[..2] {
            assert!(is_picture(built_in(id).unwrap()) && safe_id(id), "{id}");
            assert_eq!(id_of_file(&file_name(id, HD)), Some(id.as_str()));
        }
        assert_eq!((built_in("in-nothing"), built_in("gh-new-york-bay")), (None, None));
    }

    #[test]
    fn only_what_is_written_down_has_an_address() {
        for bad in ["gh-", "gh-000000000000", "gh-../x", "wh-ly9qzq-png", "OHR.A_1", "my-0123456789abcdef"] {
            assert_eq!(address(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_file_name_leads_back_to_its_picture() {
        for id in ["gh-0123456789ab", "OHR.OldTown_EN-US123", "wh-ly9qzq-jpg", "ps-1015", "my-0123456789abcdef"] {
            assert_eq!(id_of_file(&file_name(id, HD)), Some(id));
        }
        assert_eq!((id_of_file("yours-0.jpg"), id_of_file("holiday.png")), (None, None));
    }

    #[test]
    fn only_pictures_are_kept() {
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0];
        assert!(!is_picture(&j));
        j.resize(5000, 0);
        assert!(is_picture(&j) && !is_picture(&[b'<'; 5000]));
    }

    #[test]
    fn section_names_read_back_from_the_config() {
        for (s, name, _) in SECTIONS {
            assert_eq!(serde_json::from_value::<Section>(json!(name)).unwrap(), s);
            assert_eq!(s.name(), name);
        }
        // From a config of before.
        for (old, now) in [("anime", Section::Drawings), ("ghibli", Section::Drawings), ("today", Section::Nature), ("photos", Section::Nature)] {
            assert_eq!(serde_json::from_value::<Section>(json!(old)).unwrap(), now);
        }
    }
}
