//! The pictures that belong to a theme: a real photo of its city by day and
//! one by night. Settings asks before they go on the desktop, and only then
//! are they fetched.
//!
//! They are on Wikimedia Commons under free licences that ask for the
//! photographer's name (`credit`); the README lists them too. Look at a photo
//! and read its licence before adding it.

use crate::i18n::trf;
use crate::net::url_encode;

const COMMONS: &str = "https://upload.wikimedia.org/wikipedia/commons/thumb";
/// The widths asked for: Commons makes only some.
const WIDTHS: [u32; 2] = [1920, 3840];

#[derive(Debug, PartialEq)]
pub struct Picture {
    /// As the Wallpapers tab knows it: one built in, or `wm-` and a name.
    pub id: &'static str,
    /// Where it is on Commons; empty for one built in.
    path: &'static str,
    by: &'static str,
    licence: &'static str,
}

#[derive(Debug, PartialEq)]
pub struct Pair {
    /// The theme's name in the config.
    theme: &'static str,
    pub day: Picture,
    pub night: Picture,
}

const PAIRS: &[Pair] = &[
    Pair {
        theme: "new-york",
        day: Picture { id: "in-new-york-bay", path: "", by: "King of Hearts", licence: "CC BY-SA 3.0" },
        night: Picture { id: "wm-new-york-night", path: "6/67/2024-11-17-Lower_Manhattan-0593.jpg", by: "Superbass", licence: "CC BY-SA 4.0" },
    },
    Pair {
        theme: "london",
        day: Picture { id: "wm-london", path: "6/69/Tower_Bridge_from_London_City_Hall_2015.jpg", by: "Colin", licence: "CC BY-SA 4.0" },
        night: Picture { id: "wm-london-night", path: "e/e9/London_MMB_»2J1_Tower_Bridge.jpg", by: "mattbuck", licence: "CC BY-SA 4.0" },
    },
    Pair {
        theme: "istanbul",
        day: Picture { id: "wm-istanbul", path: "6/64/New_Mosque,_Istanbul,_from_Bosphorus.jpg", by: "Till Niermann", licence: "CC BY 3.0" },
        night: Picture { id: "wm-istanbul-night", path: "6/6e/Mezquita_de_Solimán,_Estambul,_Turquía,_2024-09-28,_DD_147-149_HDR.jpg", by: "Diego Delso", licence: "CC BY-SA 4.0" },
    },
    Pair {
        theme: "paris",
        day: Picture { id: "wm-paris", path: "a/ac/Seine_et_Musée_du_Louvre_Paris.jpg", by: "Wolfgang Moroder", licence: "CC BY-SA 3.0" },
        night: Picture { id: "wm-paris-night", path: "d/d0/Notre-Dame_de_Paris_and_Île_de_la_Cité_at_dusk_140516_1.jpg", by: "DXR", licence: "CC BY-SA 3.0" },
    },
    Pair {
        theme: "tokyo",
        day: Picture { id: "wm-tokyo-day", path: "7/7b/Shinjuku_Gyoen_National_Garden_and_NTT_DoCoMo_Yoyogi_Building,_Tokyo,_Japan.jpg", by: "Basile Morin", licence: "CC BY-SA 4.0" },
        night: Picture { id: "wm-tokyo", path: "6/6d/Tokyo_Tower,_Minato_City.jpg", by: "David Kernan", licence: "CC BY 4.0" },
    },
    Pair {
        theme: "hong-kong",
        day: Picture { id: "wm-hong-kong-day", path: "a/ac/Duck_ling_ship_hong_kong.jpg", by: "Arne Müseler", licence: "CC BY-SA 3.0 DE" },
        night: Picture { id: "wm-hong-kong", path: "9/96/Vista_del_Puerto_de_Victoria_desde_Sky100,_Hong_Kong,_2013-08-09,_DD_11.JPG", by: "Diego Delso", licence: "CC BY-SA 3.0" },
    },
    Pair {
        theme: "seoul",
        day: Picture { id: "wm-seoul", path: "5/5d/Gyeonghoeru_(Royal_Banquet_Hall)_at_Gyeongbokgung_Palace,_Seoul.jpg", by: "Frank Schulenburg", licence: "CC BY-SA 4.0" },
        night: Picture { id: "wm-seoul-night", path: "5/56/Seoul_night_skyline_2018.jpg", by: "Takipoint123", licence: "CC BY-SA 4.0" },
    },
    Pair {
        theme: "singapore",
        day: Picture { id: "wm-singapore-day", path: "f/f3/ArtScience_Museum,_Marina_Bay_Sands,_Singapore.jpg", by: "Basile Morin", licence: "CC BY-SA 4.0" },
        night: Picture { id: "wm-singapore", path: "c/cc/Marina-Bay_Singapore_Firework-launching-CNY-2015-03.jpg", by: "CEphoto, Uwe Aranas", licence: "CC BY-SA 3.0" },
    },
    Pair {
        theme: "moscow",
        day: Picture { id: "wm-moscow", path: "1/17/Moscow_-_2025_-_View_from_the_Patriarchal_Bridge2.jpg", by: "Юрий Д.К.", licence: "CC BY 4.0" },
        night: Picture { id: "wm-moscow-night", path: "3/3d/Moscow_Kremlin_and_Bolshoy_Kamenny_Bridge_late_evening_01.JPG", by: "Andrey Korzun", licence: "CC BY-SA 4.0" },
    },
    Pair {
        theme: "barcelona",
        day: Picture { id: "wm-barcelona", path: "c/c2/Barcelona_parc_Güell_la_placa_2013_04.jpg", by: "Isiwal", licence: "CC BY-SA 3.0" },
        night: Picture { id: "wm-barcelona-night", path: "4/4c/Barcelona_(52743501731).jpg", by: "Jorge Franganillo", licence: "CC BY 2.0" },
    },
    Pair {
        theme: "new-year",
        day: Picture { id: "wm-new-year-day", path: "d/d0/Snowy_winter_landscape_-_Riisitunturi_National_Park_-_Posio,_Finland_-_14_March_2016.jpg", by: "Tero Laakso", licence: "CC BY-SA 2.0" },
        night: Picture { id: "wm-new-year", path: "b/b4/Fireworks_on_New_Year's_Eve_in_a_small_Swabian_village_(1),_brightened.jpg", by: "Andreas Weith", licence: "CC BY-SA 4.0" },
    },
];

/// The two for a theme, if it has them.
pub fn of(theme: &str) -> Option<&'static Pair> {
    PAIRS.iter().find(|p| p.theme == theme)
}

fn pictures() -> impl Iterator<Item = &'static Picture> {
    PAIRS.iter().flat_map(|p| [&p.day, &p.night])
}

/// The other picture of the theme that `id` belongs to.
pub fn other(id: &str) -> Option<&'static str> {
    let pair = PAIRS.iter().find(|p| p.day.id == id || p.night.id == id)?;
    Some(if pair.day.id == id { pair.night.id } else { pair.day.id })
}

/// What takes the place of the picture `id` now that it is night (or day);
/// nothing for one that is right already, or no theme's.
pub fn turned(id: &str, night: bool) -> Option<&'static str> {
    let of_night = PAIRS.iter().any(|p| p.night.id == id);
    other(id).filter(|_| of_night != night)
}

/// Who made them and what allows their use.
pub fn credit(shown: &[&Picture]) -> String {
    let named: Vec<String> = shown.iter().map(|p| format!("{}, {}", p.by, p.licence)).collect();
    trf("Photo: {}", &[&format!("{} · Wikimedia Commons", named.join(" · "))])
}

impl Picture {
    /// Its address, in the first size that fills a screen `width` wide.
    fn address(&self, width: u32) -> String {
        let px = WIDTHS.into_iter().find(|w| *w >= width).unwrap_or(WIDTHS[WIDTHS.len() - 1]);
        let path: Vec<String> = self.path.split('/').map(url_encode).collect();
        format!("{COMMONS}/{}/{px}px-{}", path.join("/"), path[path.len() - 1])
    }
}

/// Where the picture `id` is, for a screen this wide.
pub fn address(id: &str, width: u32) -> Option<String> {
    pictures().find(|p| p.id == id && !p.path.is_empty()).map(|p| p.address(width))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpaper::sources;

    #[test]
    fn every_city_theme_has_two_pictures_that_name_their_makers() {
        let themes = crate::config::Config::default().themes;
        for (name, theme) in &themes {
            assert_eq!(of(name).is_some(), crate::config::is_city_theme(name, theme), "{name}");
        }
        assert!(PAIRS.iter().all(|p| themes.contains_key(p.theme)));
        for p in pictures() {
            // The desktop's file is known again by its name.
            assert_eq!(sources::id_of_file(&sources::file_name(p.id, (1920, 1080))), Some(p.id));
            assert_eq!(pictures().filter(|q| q.id == p.id).count(), 1, "{}", p.id);
            assert!(!p.by.is_empty() && !p.licence.is_empty() && credit(&[p]).contains(p.by), "{}", p.id);
            if p.path.is_empty() {
                assert!(sources::built_in(p.id).is_some());
            } else {
                assert!(address(p.id, 1920).unwrap().contains("/1920px-") && address(p.id, 2560).unwrap().contains("/3840px-"));
            }
        }
    }

    #[test]
    fn a_picture_turns_into_the_other_one_of_its_theme_when_it_is_time() {
        assert_eq!((turned("wm-london", true), turned("wm-london", false)), (Some("wm-london-night"), None));
        assert_eq!((turned("wm-london-night", true), turned("wm-london-night", false)), (None, Some("wm-london")));
        assert_eq!((turned("in-new-york-bay", true), other("gh-x")), (Some("wm-new-york-night"), None));
    }

    #[test]
    #[ignore = "asks Wikimedia Commons"]
    fn live_theme_pictures_come() {
        let net = crate::net::Net::new().unwrap();
        for p in pictures().filter(|p| !p.path.is_empty()) {
            for width in WIDTHS {
                let url = p.address(width);
                // Build machines share an address, and Commons refuses one
                // that asks too often: later it answers again.
                let came = (1..=4).find(|again| {
                    std::thread::sleep(std::time::Duration::from_secs(4 * again - 3));
                    net.bytes(&url).unwrap().is_some_and(|b| sources::is_picture(&b))
                });
                println!("{} {width}: try {came:?}", p.id);
                assert!(came.is_some(), "{url}");
            }
        }
    }
}
