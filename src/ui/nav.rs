//! The islet below the open island: the tabs' sections, each with its name.
//! A section holds one tab or a few; those show as words at the island's top
//! (`ui/tabs.rs`).

use crate::config::Rgba;
use crate::i18n::tr;
use crate::layout::RectF;
use crate::panels::PanelId;
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Today,
    Apps,
    Tools,
    Clipboard,
    Cities,
    Controls,
}

impl Section {
    /// In the order they stand.
    pub const ALL: [Section; 6] = [Section::Today, Section::Apps, Section::Tools, Section::Clipboard, Section::Cities, Section::Controls];

    pub fn of(id: PanelId) -> Section {
        match id {
            PanelId::Calendar | PanelId::Todo | PanelId::Notes | PanelId::Widgets | PanelId::Notifications => Section::Today,
            PanelId::Ai | PanelId::Search => Section::Apps,
            PanelId::Tools | PanelId::Shelf | PanelId::TaskMgr | PanelId::ScreenTime => Section::Tools,
            PanelId::Clipboard => Section::Clipboard,
            PanelId::Wallpapers => Section::Cities,
            PanelId::Controls | PanelId::Music => Section::Controls,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Section::Today => tr("Today"),
            Section::Apps => tr("Apps"),
            Section::Tools => tr("Tools"),
            Section::Clipboard => tr("Clipboard"),
            Section::Cities => tr("Cities"),
            Section::Controls => tr("Controls"),
        }
    }

    fn glyph(self) -> char {
        match self {
            Section::Today => '\u{E787}',
            Section::Apps => '\u{E71D}',
            Section::Tools => '\u{E90F}',
            Section::Clipboard => '\u{E77F}',
            Section::Cities => '\u{E91B}',
            Section::Controls => '\u{E9E9}',
        }
    }
}

/// `ids` with each section's tabs together, in the sections' order; within
/// one they stay as they are. So the wheel goes through all of them in the
/// order seen.
pub fn by_section(mut ids: Vec<PanelId>) -> Vec<PanelId> {
    ids.sort_by_key(|id| Section::ALL.iter().position(|s| *s == Section::of(*id)));
    ids
}

/// The sections that have a tab in `order`, and the tab each opens.
fn shown(order: &[PanelId]) -> Vec<(Section, PanelId)> {
    Section::ALL.into_iter().filter_map(|s| order.iter().find(|id| Section::of(**id) == s).map(|id| (s, *id))).collect()
}

/// Around the cells, and between them (DIP).
const PAD: f32 = 6.0;
const GAP: f32 = 2.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 8.0;
const TEXT: f32 = 13.0;
const SMALL: f32 = 11.0;
const DEEP: Rgba = Rgba(0x0A, 0x2F, 0x3C, 0xFF);
const FOAM: Rgba = Rgba(0xFF, 0xFF, 0xFF, 0xFF);

/// Words on a pill of colour `c`: dark on a light one.
pub fn ink_on(c: Rgba) -> Rgba {
    let light = 0.299 * f32::from(c.0) + 0.587 * f32::from(c.1) + 0.114 * f32::from(c.2);
    if light > 140.0 { DEEP } else { FOAM }
}

fn cell(i: usize, n: usize, r: RectF) -> RectF {
    let n = n.max(1) as f32;
    let w = (r.w - 2.0 * PAD - GAP * (n - 1.0)) / n;
    RectF { x: r.x + PAD + i as f32 * (w + GAP), y: r.y + PAD, w, h: r.h - 2.0 * PAD }
}

/// Draws the sections in `r`; the one with the `active` tab stands out.
pub fn draw_nav(p: &mut Painter, r: RectF, order: &[PanelId], active: PanelId, hits: &mut Vec<HitRegion>) {
    let theme = p.theme.clone();
    let all = shown(order);
    let bold = TextStyle { size: TEXT, weight: 600, align: Align::Center, ..TextStyle::default() };
    let widest = all.iter().map(|(s, _)| p.text_width(s.title(), &bold).ceil() + 1.0).fold(0.0, f32::max);
    // Icon and word side by side, or all with the icon on top.
    let beside = all.is_empty() || widest + ICON + ICON_GAP + 16.0 <= cell(0, all.len(), r).w;
    for (i, (section, opens)) in all.iter().enumerate() {
        let c = cell(i, all.len(), r);
        let here = *section == Section::of(active);
        p.light_as(c, c.h / 2.0);
        if here {
            p.round_rect(c, c.h / 2.0, theme.accent);
        }
        let color = if here { ink_on(theme.accent) } else { theme.subtext };
        let word = section.title();
        if beside {
            let tw = p.text_width(word, &bold).ceil() + 1.0;
            let x = c.x + (c.w - tw - ICON - ICON_GAP) / 2.0;
            p.icon(section.glyph(), RectF { x, w: ICON, ..c }, 15.0, color);
            p.text(word, RectF { x: x + ICON + ICON_GAP, w: tw, ..c }, &TextStyle { color, align: Align::Left, ..bold });
        } else {
            p.icon(section.glyph(), RectF { y: c.y + 6.0, h: 18.0, ..c }, 15.0, color);
            let st = TextStyle { size: SMALL, color, ..bold };
            let fit = (c.w - 4.0) / (p.text_width(word, &st).ceil() + 1.0);
            p.text(word, RectF { y: c.y + 25.0, h: 15.0, ..c }, &TextStyle { size: SMALL * fit.min(1.0), ..st });
        }
        let to = if here { active } else { *opens };
        hits.push(HitRegion { rect: c, action: Action::SelectTab(to), drag: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_keeps_its_tabs_together_in_the_users_order() {
        let ids = vec![PanelId::Music, PanelId::Notes, PanelId::Wallpapers, PanelId::Calendar, PanelId::Search];
        assert_eq!(by_section(ids), [PanelId::Notes, PanelId::Calendar, PanelId::Search, PanelId::Wallpapers, PanelId::Music]);
    }

    #[test]
    fn a_section_without_tabs_is_left_out() {
        let all = shown(&[PanelId::Wallpapers, PanelId::Controls]);
        assert_eq!(all, [(Section::Cities, PanelId::Wallpapers), (Section::Controls, PanelId::Controls)]);
    }

    #[test]
    fn the_sections_share_the_islet() {
        let r = RectF { x: 10.0, y: 300.0, w: 720.0, h: 58.0 };
        let (first, last) = (cell(0, 6, r), cell(5, 6, r));
        assert_eq!((first.x, first.h), (16.0, 46.0));
        assert!((last.x + last.w - (r.x + r.w - PAD)).abs() < 0.01);
    }

    #[test]
    fn words_on_sand_are_dark_and_on_a_dark_accent_light() {
        assert_eq!(ink_on(Rgba(0xF4, 0xD5, 0x96, 0xFF)), DEEP);
        assert_eq!(ink_on(Rgba(0x20, 0x40, 0x90, 0xFF)), FOAM);
    }
}
