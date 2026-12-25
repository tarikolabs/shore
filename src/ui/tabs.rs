//! The names of the open section's tabs, at the top of the open island. The
//! sections themselves are in the islet below it (`ui/nav.rs`).

use crate::i18n::tr;
use crate::layout::RectF;
use crate::panels::PanelId;
use crate::ui::hit::{Action, HitRegion};
use crate::ui::nav::Section;
use crate::config::Rgba;
use crate::ui::painter::{Align, Painter, TextStyle};

pub const TAB_ROW_HEIGHT: f32 = 44.0;
/// The room between a tab's content and the island's sides and bottom.
const PANEL_INSET: f32 = 18.0;
/// Above the content when the section has no other tab.
const TOP_ALONE: f32 = 16.0;

/// Kept free on both sides of the tabs: an arrow to update with fits there.
const SIDE: f32 = 40.0;
const ARROW: f32 = 24.0;
/// The words: how tall their pills are, what is free beside a word, and
/// between two of them.
const CHIP_H: f32 = 28.0;
const CHIP_PAD: f32 = 14.0;
const CHIP_PAD_MIN: f32 = 4.0;
const CHIP_GAP: f32 = 4.0;
const CHIP_TEXT: f32 = 12.5;
const HERE_ALPHA: u8 = 0x24;
const INK: Rgba = Rgba(0x10, 0x10, 0x12, 0xFF);

/// The tabs of the section `active` is in.
fn group(order: &[PanelId], active: PanelId) -> Vec<PanelId> {
    order.iter().copied().filter(|id| Section::of(*id) == Section::of(active)).collect()
}

/// How tall the row of tabs is: a section with one tab has none.
pub fn row_height(order: &[PanelId], active: PanelId) -> f32 {
    if group(order, active).len() > 1 { TAB_ROW_HEIGHT } else { 0.0 }
}

/// The padding beside the words, and how much smaller they get, so that they
/// fit in `room`.
fn fit(words: f32, n: usize, room: f32) -> (f32, f32) {
    let n = n.max(1) as f32;
    let free = room - CHIP_GAP * (n - 1.0);
    let pad = ((free - words) / (2.0 * n)).clamp(CHIP_PAD_MIN, CHIP_PAD);
    (pad, ((free - 2.0 * n * pad) / words.max(1.0)).clamp(0.5, 1.0))
}

/// The pills of words `widths` wide, in the middle of the row.
fn chips(full: RectF, widths: &[f32]) -> (Vec<RectF>, f32) {
    let (pad, k) = fit(widths.iter().sum(), widths.len(), full.w - 2.0 * SIDE);
    let all = widths.iter().map(|w| w * k + 2.0 * pad + CHIP_GAP).sum::<f32>() - CHIP_GAP;
    let mut x = full.x + (full.w - all) / 2.0;
    let rects = widths
        .iter()
        .map(|w| {
            let r = RectF { x, y: full.y + 12.0, w: w * k + 2.0 * pad, h: CHIP_H };
            x += r.w + CHIP_GAP;
            r
        })
        .collect();
    (rects, k)
}

/// The update button's place: right of the tabs, which leave it free.
fn update_place(full: RectF) -> RectF {
    RectF { x: full.x + full.w - 12.0 - ARROW, y: full.y + 14.0, w: ARROW, h: ARROW }
}

/// A new version can be put in place.
pub fn draw_update(p: &mut Painter, full: RectF, hits: &mut Vec<HitRegion>) {
    let r = update_place(full);
    let accent = p.theme.accent;
    p.round_rect(r, r.h / 2.0, accent);
    p.icon('\u{E896}', r, 11.0, INK);
    hits.push(HitRegion { rect: r, action: Action::Update, drag: false });
}

const SLIDE_MS: u64 = 180;

/// Position in tab slots, so the marker follows the row at any width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    slot: f32,
    stretch: f32,
}

impl Marker {
    fn resting(index: usize) -> Self {
        Self { slot: index as f32, stretch: 0.0 }
    }
}

#[derive(Default)]
pub struct TabSlide {
    slide: Option<(Marker, usize, u64)>,
}

impl TabSlide {
    pub fn start(&mut self, old: usize, new: usize, now: u64) {
        // A second wheel step can arrive before the first one finishes.
        let from = self.frame(now).unwrap_or_else(|| Marker::resting(old));
        self.slide = Some((from, new, now));
    }

    pub fn frame(&mut self, now: u64) -> Option<Marker> {
        let (from, to, start) = self.slide?;
        let elapsed = now.saturating_sub(start);
        if elapsed >= SLIDE_MS {
            self.slide = None;
            return None;
        }
        let t = elapsed as f32 / SLIDE_MS as f32;
        let ease = t * t * (3.0 - 2.0 * t);
        let slot = from.slot + (to as f32 - from.slot) * ease;
        let stretch = (4.0 * t * (1.0 - t)).max(from.stretch * (1.0 - ease));
        Some(Marker { slot, stretch })
    }

    pub fn running(&self) -> bool {
        self.slide.is_some()
    }
}

/// Where the mark is at `slot` (counted within the section) among `rects`:
/// between two of them while it slides.
fn mark_at(rects: &[RectF], slot: f32) -> RectF {
    let last = rects.len() - 1;
    let slot = slot.clamp(0.0, last as f32);
    let (a, b) = (rects[slot.floor() as usize], rects[slot.ceil() as usize]);
    let t = slot.fract();
    RectF { x: a.x + (b.x - a.x) * t, w: a.w + (b.w - a.w) * t, ..a }
}

/// Draws the names of the section's tabs in the top row, a pill behind the
/// active one, and returns the remaining area. Its section's only tab gets
/// all of the island.
pub fn draw_tabs(p: &mut Painter, full: RectF, order: &[PanelId], active: PanelId, marker: Option<Marker>, hits: &mut Vec<HitRegion>) -> RectF {
    let below = |top: f32| RectF { x: full.x + PANEL_INSET, y: full.y + top, w: full.w - 2.0 * PANEL_INSET, h: full.h - top - PANEL_INSET };
    let tabs = group(order, active);
    if tabs.len() < 2 {
        return below(TOP_ALONE);
    }
    let theme = p.theme.clone();
    let st = TextStyle { size: CHIP_TEXT, weight: 600, align: Align::Center, ..TextStyle::default() };
    let widths: Vec<f32> = tabs.iter().map(|id| p.text_width(tr(id.title()), &st).ceil() + 1.0).collect();
    let (rects, k) = chips(full, &widths);
    // The marker counts all tabs; this row starts at the section's first.
    let before = order.iter().position(|id| *id == tabs[0]).unwrap_or(0) as f32;
    let here = tabs.iter().position(|id| *id == active).unwrap_or(0);
    let (slot, stretch) = marker.map_or((here as f32, 0.0), |m| (m.slot - before, m.stretch));
    let mark = mark_at(&rects, slot);
    let mark = RectF { x: mark.x - 3.0 * stretch, w: mark.w + 6.0 * stretch, ..mark };
    p.round_rect(mark, CHIP_H / 2.0, Rgba(theme.text.0, theme.text.1, theme.text.2, HERE_ALPHA));
    for (id, r) in tabs.iter().zip(&rects) {
        let color = if *id == active { theme.text } else { theme.subtext };
        p.light_as(*r, CHIP_H / 2.0);
        p.text(tr(id.title()), *r, &TextStyle { size: CHIP_TEXT * k, color, ..st });
        hits.push(HitRegion { rect: *r, action: Action::SelectTab(*id), drag: false });
    }
    below(TAB_ROW_HEIGHT + 6.0)
}

/// One wheel notch (Windows' WHEEL_DELTA).
const NOTCH: i32 = 120;

/// Turns wheel and touchpad steps into tab moves: one tab per notch, so a
/// swipe goes as far as the fingers do.
#[derive(Default)]
pub struct TabWheel {
    acc: i32,
}

impl TabWheel {
    /// Adds `delta` (positive: towards the next tab); returns how many tabs
    /// to move.
    pub fn turn(&mut self, delta: i32) -> i32 {
        // Turning back drops what was left of the other way.
        if delta.signum() == -self.acc.signum() {
            self.acc = 0;
        }
        self.acc += delta;
        let steps = self.acc / NOTCH;
        self.acc -= steps * NOTCH;
        steps
    }
}

/// The tab `step` away from `active` among `count`, stopping at the ends.
pub fn step_tab(active: usize, count: usize, step: i32) -> usize {
    (active as i64 + step as i64).clamp(0, count.saturating_sub(1) as i64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_stretches_then_returns_to_rest() {
        let mut slide = TabSlide::default();
        slide.start(1, 5, 100);
        assert_eq!(slide.frame(100), Some(Marker::resting(1)));
        assert_eq!(slide.frame(100 + SLIDE_MS / 2), Some(Marker { slot: 3.0, stretch: 1.0 }));
        assert_eq!(slide.frame(100 + SLIDE_MS), None);
        assert!(!slide.running());
    }

    #[test]
    fn a_quick_reversal_starts_where_the_marker_is() {
        let mut slide = TabSlide::default();
        slide.start(0, 4, 0);
        let now = SLIDE_MS / 2;
        let before = slide.frame(now);
        slide.start(4, 0, now);
        assert_eq!(slide.frame(now), before);
        assert_eq!(slide.frame(now + SLIDE_MS / 2).unwrap().slot, 1.0);
    }

    const FULL: RectF = RectF { x: 0.0, y: 0.0, w: 520.0, h: 300.0 };

    #[test]
    fn the_names_fit_the_narrowest_island_and_leave_the_update_button_free() {
        for widths in [vec![70.0, 80.0, 120.0, 95.0], vec![160.0; 4], vec![40.0, 50.0]] {
            let (r, k) = chips(FULL, &widths);
            assert!(r[0].x >= SIDE - 0.01 && k <= 1.0, "{widths:?}");
            let end = r.last().map_or(0.0, |r| r.x + r.w);
            assert!(end <= update_place(FULL).x, "{widths:?} {end}");
            assert!(r.windows(2).all(|two| two[1].x >= two[0].x + two[0].w));
        }
        assert_eq!(chips(FULL, &[40.0, 50.0]).1, 1.0, "few words keep their size");
    }

    #[test]
    fn a_section_with_one_tab_has_no_row() {
        let order = [PanelId::Calendar, PanelId::Notes, PanelId::Wallpapers];
        assert_eq!(row_height(&order, PanelId::Wallpapers), 0.0);
        assert_eq!(row_height(&order, PanelId::Notes), TAB_ROW_HEIGHT);
    }

    #[test]
    fn the_mark_slides_between_its_names_and_never_leaves_them() {
        let (r, _) = chips(FULL, &[40.0, 80.0]);
        assert_eq!(mark_at(&r, 0.0), r[0]);
        assert_eq!(mark_at(&r, 0.5).w, (r[0].w + r[1].w) / 2.0);
        assert_eq!(mark_at(&r, 7.0), r[1], "coming from another section");
        assert_eq!(mark_at(&r, -3.0), r[0]);
    }

    #[test]
    fn one_wheel_notch_moves_one_tab_and_stops_at_the_ends() {
        let mut w = TabWheel::default();
        assert_eq!(w.turn(120), 1);
        assert_eq!(step_tab(0, 5, 1), 1);
        assert_eq!(step_tab(4, 5, 1), 4);
        assert_eq!(step_tab(0, 5, -1), 0);
        assert_eq!(step_tab(3, 5, -1), 2);
    }

    #[test]
    fn a_touchpad_swipe_moves_as_far_as_the_fingers_go() {
        let mut w = TabWheel::default();
        // 750 in small steps: six tabs, as six wheel notches would.
        let moved: i32 = (0..30).map(|_| w.turn(-25)).sum();
        assert_eq!(moved, -6);
        // Turning back starts afresh, without the rest of the last swipe.
        let back: i32 = (0..10).map(|_| w.turn(25)).sum();
        assert_eq!(back, 2);
    }

    #[test]
    fn a_fast_wheel_spin_moves_one_tab_per_notch() {
        let mut w = TabWheel::default();
        let moved: i32 = (0..5).map(|_| w.turn(120)).sum();
        assert_eq!(moved, 5);
        // Windows may join a fast spin's notches into one message.
        assert_eq!(w.turn(360), 3);
        assert_eq!(w.turn(-120), -1);
        // A wheel notch right after a touchpad swipe still counts.
        let mut w = TabWheel::default();
        let _: i32 = (0..8).map(|_| w.turn(25)).sum();
        assert_eq!(w.turn(120), 1);
    }

    #[test]
    fn a_small_nudge_moves_no_tab() {
        let mut w = TabWheel::default();
        assert_eq!(w.turn(40) + w.turn(40), 0);
    }
}
