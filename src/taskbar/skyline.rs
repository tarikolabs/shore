//! The dock's roofline: the skyline of the theme's city standing on its
//! islets, drawn by us from a handful of points per building. New York is
//! here, the others are in `cities`.
//!
//! The buildings are part of the glass (`outline` is what it is cut to), so
//! they have the theme's colour and see-through-ness. They stand in a row
//! from an islet's left end and never stretch: another app on the dock adds a
//! house at the end and leaves the others as they are.

use std::f32::consts::FRAC_PI_2;

use windows::Foundation::Numerics::Vector2;

use super::cities::{self, Rows};
use crate::config::City;
use crate::layout::RectF;

/// How high the tallest spire stands over the dock (DIP).
pub const SKY: f32 = 40.0;
/// The roof where no building fits any more.
const LOW: f32 = 7.5;

pub struct Building {
    pub w: f32,
    /// The roof from its left foot to its right one: across, and up from the
    /// dock's edge.
    pub roof: &'static [(f32, f32)],
    /// Lit windows, the same way.
    pub lights: &'static [(f32, f32)],
    pub details: &'static [Detail],
}

/// What the glass can't be cut to, as it is too thin, has a hole or another
/// colour. Points are across and up, as in a roof.
pub enum Detail {
    /// A beam this thick, in the glass's colour.
    Line(f32, &'static [(f32, f32)]),
    /// A shape apart from the roof, in the glass's colour.
    Solid(&'static [(f32, f32)]),
    /// A line on the wall, in the accent colour.
    Mark(f32, &'static [(f32, f32)]),
    /// A dark gateway.
    Gate(&'static [(f32, f32)]),
    Snow(&'static [(f32, f32)]),
    /// A bridge's cable with its hangers: from where to where, how high at
    /// both ends, and how far it sags towards the deck.
    Span { from: f32, to: f32, start: f32, end: f32, sag: f32, deck: f32 },
    /// A big wheel with a light at the end of every spoke.
    Wheel { x: f32, h: f32, r: f32, spokes: usize },
    /// A firework, in one of the party's colours.
    Burst { x: f32, h: f32, r: f32, colour: usize },
    Star { x: f32, h: f32, r: f32 },
}

/// What something drawn over the glass is coloured with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    /// As the glass.
    Glass,
    Accent,
    /// The accent, fainter.
    Faint,
    Dark,
    Snow,
    /// One of the New Year's lights.
    Party(usize),
}

/// One thing to draw over the glass: a line this thick, or a filled shape.
pub struct Stroke {
    pub pts: Vec<Vector2>,
    pub width: Option<f32>,
    pub ink: Ink,
}

/// Low houses.
const BROWNSTONES: Building = Building {
    w: 26.0,
    roof: &[(0.0, 7.0), (8.0, 7.0), (8.0, 11.0), (10.0, 11.0), (10.0, 9.5), (17.0, 9.5), (17.0, 6.0), (26.0, 6.0)],
    lights: &[(4.0, 3.0), (13.0, 6.0), (21.0, 2.5)],
    details: &[],
};
/// A house with a water tank on its roof.
const WATER_TOWER: Building = Building {
    w: 20.0,
    roof: &[(0.0, 15.0), (5.0, 15.0), (5.0, 20.0), (8.0, 23.12), (11.0, 20.0), (11.0, 15.0), (20.0, 15.0)],
    lights: &[(3.0, 10.0), (8.0, 10.0), (13.0, 10.0), (16.5, 6.25)],
    details: &[],
};
/// The Chrysler Building.
const CHRYSLER: Building = Building {
    w: 24.0,
    roof: &[(0.0, 10.0), (3.0, 10.0), (3.0, 20.0), (6.0, 20.0), (6.0, 24.0), (7.0, 27.5), (9.0, 31.0), (10.4, 34.5), (11.2, 40.0), (12.8, 40.0), (13.6, 34.5), (15.0, 31.0), (17.0, 27.5), (18.0, 24.0), (18.0, 20.0), (21.0, 20.0), (21.0, 10.0), (24.0, 10.0)],
    lights: &[(5.0, 15.0), (12.0, 17.5), (12.0, 23.75), (8.5, 10.0), (15.5, 10.0)],
    details: &[],
};
/// The Citigroup Center.
const SLOPED: Building = Building {
    w: 17.0,
    roof: &[(0.0, 7.5), (2.0, 7.5), (2.0, 17.5), (14.0, 25.62), (14.0, 7.5), (17.0, 7.5)],
    lights: &[(5.0, 12.5), (10.0, 17.5), (10.0, 7.5)],
    details: &[],
};
/// The Empire State Building.
const EMPIRE_STATE: Building = Building {
    w: 36.0,
    roof: &[(0.0, 10.0), (4.0, 10.0), (4.0, 16.0), (9.0, 16.0), (9.0, 25.0), (12.0, 25.0), (12.0, 28.5), (15.0, 28.5), (15.0, 31.5), (16.4, 31.5), (16.4, 35.0), (17.2, 35.0), (17.2, 40.0), (18.8, 40.0), (18.8, 35.0), (19.6, 35.0), (19.6, 31.5), (21.0, 31.5), (21.0, 28.5), (24.0, 28.5), (24.0, 25.0), (27.0, 25.0), (27.0, 16.0), (32.0, 16.0), (32.0, 10.0), (36.0, 10.0)],
    lights: &[(7.0, 11.25), (18.0, 22.5), (14.0, 16.25), (22.0, 16.25), (18.0, 10.0), (28.5, 10.0)],
    details: &[],
};
/// 432 Park Avenue.
const PENCIL: Building = Building {
    w: 12.0,
    roof: &[(0.0, 7.5), (3.0, 7.5), (3.0, 31.25), (9.0, 31.25), (9.0, 7.5), (12.0, 7.5)],
    lights: &[(6.0, 26.25), (6.0, 18.75), (6.0, 11.25)],
    details: &[],
};
/// 30 Hudson Yards.
const SHARD: Building = Building {
    w: 20.0,
    roof: &[(0.0, 6.25), (2.0, 6.25), (3.5, 25.0), (14.5, 20.0), (17.0, 6.25), (20.0, 6.25)],
    lights: &[(6.0, 18.75), (11.0, 15.0), (8.0, 10.0)],
    details: &[],
};
/// One World Trade Center.
const ONE_WTC: Building = Building {
    w: 24.0,
    roof: &[(0.0, 6.0), (3.0, 6.0), (6.0, 29.0), (11.2, 29.0), (11.2, 40.0), (12.8, 40.0), (12.8, 29.0), (18.0, 29.0), (21.0, 6.0), (24.0, 6.0)],
    lights: &[(9.0, 22.5), (15.0, 17.5), (12.0, 10.0)],
    details: &[],
};
/// Office blocks.
const BLOCKS: Building = Building {
    w: 24.0,
    roof: &[(0.0, 11.25), (7.0, 11.25), (7.0, 17.5), (15.0, 17.5), (15.0, 12.5), (24.0, 12.5)],
    lights: &[(4.0, 6.25), (11.0, 12.5), (11.0, 6.25), (19.0, 7.5)],
    details: &[],
};
/// The Brooklyn Bridge: its deck and two towers.
const BRIDGE: Building = Building {
    w: 104.0,
    roof: &[(0.0, 5.0), (23.0, 5.0), (23.0, 23.75), (24.0, 25.62), (31.0, 25.62), (32.0, 23.75), (32.0, 5.0), (72.0, 5.0), (72.0, 23.75), (73.0, 25.62), (80.0, 25.62), (81.0, 23.75), (81.0, 5.0), (104.0, 5.0)],
    lights: &[],
    details: &[
        Detail::Span { from: 0.0, to: 27.5, start: 5.0, end: 25.0, sag: 3.5, deck: 5.0 },
        Detail::Span { from: 27.5, to: 76.5, start: 25.0, end: 25.0, sag: 15.0, deck: 5.0 },
        Detail::Span { from: 76.5, to: 104.0, start: 25.0, end: 5.0, sag: 3.5, deck: 5.0 },
    ],
};
/// The Statue of Liberty.
const LIBERTY: Building = Building {
    w: 26.0,
    roof: &[(0.0, 5.0), (5.0, 5.0), (5.0, 8.75), (8.0, 8.75), (9.0, 17.5), (10.0, 17.5), (10.6, 23.75), (10.6, 26.25), (8.0, 32.5), (6.9, 33.25), (7.2, 35.25), (8.0, 37.25), (8.8, 35.25), (9.3, 33.25), (11.8, 28.25), (11.9, 30.0), (11.2, 32.25), (12.5, 31.25), (13.0, 33.25), (13.5, 31.25), (14.8, 32.25), (14.1, 30.0), (14.2, 28.0), (16.0, 25.62), (17.4, 21.25), (16.2, 20.0), (16.6, 17.5), (17.0, 17.5), (18.0, 8.75), (21.0, 8.75), (21.0, 5.0), (26.0, 5.0)],
    lights: &[],
    details: &[],
};

const NEW_YORK: Rows = Rows {
    apps: &[&WATER_TOWER, &CHRYSLER, &BROWNSTONES, &SLOPED, &EMPIRE_STATE, &BLOCKS, &PENCIL, &WATER_TOWER, &SHARD, &ONE_WTC],
    tray: &[&BRIDGE, &BLOCKS, &LIBERTY, &WATER_TOWER, &SHARD, &BROWNSTONES, &PENCIL],
    more: &[&BLOCKS, &BROWNSTONES, &WATER_TOWER, &SLOPED],
};

/// Which part of which city an islet shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quarter {
    city: City,
    /// The bridges and the water, over the tray; else the centre, over the apps.
    tray: bool,
}

impl Quarter {
    /// The one for the islet `i`.
    pub fn of(city: City, i: usize) -> Quarter {
        Quarter { city, tray: i > 0 }
    }

    fn rows(self) -> Rows {
        cities::rows(self.city).unwrap_or(NEW_YORK)
    }

    fn row(self) -> &'static [&'static Building] {
        if self.tray { self.rows().tray } else { self.rows().apps }
    }
}

/// No islet is longer than this many.
const MOST: usize = 300;

/// The buildings that fit on `len`, each with where it starts: the famous
/// ones once, then the city's plain houses.
fn standing(quarter: Quarter, len: f32) -> Vec<(f32, &'static Building)> {
    let mut at = 0.0;
    let mut out = Vec::new();
    for b in quarter.row().iter().chain(quarter.rows().more.iter().cycle()).copied().take(MOST) {
        if at + b.w > len {
            // Too narrow for the first one: it begins with one that fits.
            if out.is_empty() { continue } else { break }
        }
        out.push((at, b));
        at += b.w;
    }
    out
}

/// The roofline over `body`, from its left end to its right one.
fn roof(body: RectF, quarter: Quarter) -> Vec<Vector2> {
    let up = |x: f32, h: f32| Vector2 { x: body.x + x, y: body.y - h };
    let row = standing(quarter, body.w);
    let mut pts: Vec<Vector2> = row.iter().flat_map(|(at, b)| b.roof.iter().map(move |(x, h)| up(at + x, *h))).collect();
    let end = row.last().map_or(0.0, |(at, b)| at + b.w);
    pts.extend([up(end, LOW), up(body.w, LOW)]);
    pts
}

/// The whole islet with its buildings: `body` has round corners of `radius`
/// at the bottom, and its walls go straight up into the first and last house.
pub fn outline(body: RectF, radius: f32, quarter: Quarter) -> Vec<Vector2> {
    const ARC_STEPS: usize = 12;
    let r = radius.min(body.w / 2.0).min(body.h).max(0.0);
    let arc = |cx: f32, quarter: f32| {
        (0..=ARC_STEPS).map(move |i| {
            let t = FRAC_PI_2 * (quarter + i as f32 / ARC_STEPS as f32);
            Vector2 { x: cx + r * t.cos(), y: body.y + body.h - r + r * t.sin() }
        })
    };
    let mut pts = roof(body, quarter);
    pts.extend(arc(body.x + body.w - r, 0.0));
    pts.extend(arc(body.x + r, 1.0));
    pts
}

/// The light along the roofs and a little way down both walls.
pub fn rim(body: RectF, radius: f32, quarter: Quarter) -> Vec<Vector2> {
    let wall = |x: f32| Vector2 { x, y: body.y + radius };
    let mut pts = vec![wall(body.x)];
    pts.extend(roof(body, quarter));
    pts.push(wall(body.x + body.w));
    pts
}

/// The middles of the lit windows, and their colours.
pub fn lights(body: RectF, quarter: Quarter) -> Vec<(Vector2, Ink)> {
    let party = quarter.city == City::NewYear;
    let ink = move |i: usize| if party { Ink::Party(i) } else { Ink::Accent };
    let spots = |(at, b): (f32, &'static Building)| b.lights.iter().enumerate().map(move |(i, (x, h))| (Vector2 { x: body.x + at + x, y: body.y - h }, ink(i)));
    standing(quarter, body.w).into_iter().flat_map(spots).collect()
}

/// Everything else on the buildings that isn't cut from the glass.
pub fn details(body: RectF, quarter: Quarter) -> Vec<Stroke> {
    let mut out = Vec::new();
    for (at, b) in standing(quarter, body.w) {
        let up = |(x, h): (f32, f32)| Vector2 { x: body.x + at + x, y: body.y - h };
        b.details.iter().for_each(|d| d.strokes(&up, &mut out));
    }
    out
}

impl Detail {
    fn strokes(&self, up: &impl Fn((f32, f32)) -> Vector2, out: &mut Vec<Stroke>) {
        let all = |pts: &[(f32, f32)]| pts.iter().map(|p| up(*p)).collect::<Vec<_>>();
        // The point `r` away from (`x`, `h`), `i` of `n` steps round.
        let round = |x: f32, h: f32, r: f32, i: usize, n: usize| {
            let t = std::f32::consts::TAU * i as f32 / n as f32;
            (x + r * t.sin(), h + r * t.cos())
        };
        let mut put = |pts: Vec<Vector2>, width: Option<f32>, ink: Ink| out.push(Stroke { pts, width, ink });
        match *self {
            Detail::Line(width, pts) => put(all(pts), Some(width), Ink::Glass),
            Detail::Mark(width, pts) => put(all(pts), Some(width), Ink::Faint),
            Detail::Solid(pts) => put(all(pts), None, Ink::Glass),
            Detail::Gate(pts) => put(all(pts), None, Ink::Dark),
            Detail::Snow(pts) => put(all(pts), None, Ink::Snow),
            Detail::Span { from, to, start, end, sag, deck } => {
                const STEPS: usize = 16;
                /// Between two hangers.
                const HANGERS: f32 = 6.0;
                let point = |t: f32| (from + (to - from) * t, (start + (end - start) * t - 4.0 * sag * t * (1.0 - t)).max(deck));
                put((0..=STEPS).map(|i| up(point(i as f32 / STEPS as f32))).collect(), Some(1.2), Ink::Glass);
                let n = ((to - from).abs() / HANGERS) as usize;
                for (x, h) in (1..n).map(|i| point(i as f32 / n as f32)) {
                    put(vec![up((x, h)), up((x, deck))], Some(0.6), Ink::Glass);
                }
            }
            Detail::Wheel { x, h, r, spokes } => {
                const STEPS: usize = 48;
                const LAMP: f32 = 1.0;
                put((0..=STEPS).map(|i| up(round(x, h, r, i, STEPS))).collect(), Some(1.6), Ink::Glass);
                for (sx, sh) in (0..spokes).map(|i| round(x, h, r, i, spokes)) {
                    put(vec![up((x, h)), up((sx, sh))], Some(0.6), Ink::Glass);
                }
                for (sx, sh) in (0..spokes).map(|i| round(x, h, r, i, spokes)) {
                    put((0..8).map(|i| up(round(sx, sh, LAMP, i, 8))).collect(), None, Ink::Accent);
                }
            }
            Detail::Burst { x, h, r, colour } => {
                const RAYS: usize = 12;
                for i in 0..RAYS {
                    put(vec![up(round(x, h, r * 0.35, i, RAYS)), up(round(x, h, r, i, RAYS))], Some(1.0), Ink::Party(colour));
                }
            }
            Detail::Star { x, h, r } => put((0..10).map(|i| up(round(x, h, if i % 2 == 0 { r } else { r * 0.45 }, i, 10))).collect(), None, Ink::Accent),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: RectF = RectF { x: 10.0, y: 40.0, w: 420.0, h: 60.0 };

    fn quarters() -> impl Iterator<Item = Quarter> {
        City::ALL.into_iter().flat_map(|c| [Quarter::of(c, 0), Quarter::of(c, 1)])
    }

    #[test]
    fn every_city_stands_on_the_dock_and_stays_in_its_sky() {
        for quarter in quarters() {
            for w in [20.0, 90.0, 174.0, 420.0, 1600.0] {
                let body = RectF { w, ..BODY };
                let pts = outline(body, 10.0, quarter);
                let over = details(body, quarter);
                for p in pts.iter().chain(over.iter().flat_map(|s| &s.pts)) {
                    assert!(p.x >= body.x - 0.01 && p.x <= body.x + w + 0.01, "{quarter:?} {w}: {p:?}");
                    assert!(p.y >= body.y - SKY - 0.01 && p.y <= body.y + body.h + 0.01, "{quarter:?} {w}: {p:?}");
                }
                assert_eq!((pts[0].x, roof(body, quarter).last().map(|p| p.x)), (body.x, Some(body.x + w)));
            }
        }
    }

    #[test]
    fn another_app_leaves_the_houses_where_they_are() {
        let midtown = Quarter::of(City::NewYork, 0);
        let (few, more) = (standing(midtown, 200.0), standing(midtown, 243.0));
        assert!(more.len() > few.len());
        assert!(few.iter().zip(&more).all(|(a, b)| a.0 == b.0 && a.1.w == b.1.w));
    }

    #[test]
    fn every_building_starts_and_ends_at_its_own_width() {
        for q in quarters() {
            for b in q.row().iter().chain(q.rows().more) {
                assert_eq!((b.roof[0].0, b.roof[b.roof.len() - 1].0), (0.0, b.w));
            }
        }
    }

    #[test]
    fn cities_differ_and_only_new_york_has_its_buildings() {
        let first: Vec<Vec<Vector2>> = City::ALL.into_iter().map(|c| roof(BODY, Quarter::of(c, 0))).collect();
        for (i, a) in first.iter().enumerate() {
            assert!(first[i + 1..].iter().all(|b| a != b), "{:?}", City::ALL[i]);
        }
        assert!(City::ALL.into_iter().all(|c| cities::rows(c).is_none() == (c == City::NewYork)));
    }

    #[test]
    fn the_bridge_has_cables_only_where_it_fits() {
        let harbour = Quarter::of(City::NewYork, 1);
        assert!(!details(BODY, harbour).is_empty());
        assert!(details(BODY, Quarter::of(City::NewYork, 0)).is_empty() && details(RectF { w: 90.0, ..BODY }, harbour).is_empty());
    }

    #[test]
    fn only_the_new_year_has_coloured_lights() {
        let party = |c: City| lights(BODY, Quarter::of(c, 0)).iter().any(|(_, ink)| matches!(ink, Ink::Party(_)));
        assert!(City::ALL.into_iter().all(|c| party(c) == (c == City::NewYear)));
    }
}
