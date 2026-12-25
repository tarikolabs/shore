//! A tile for every app and website the user picked, and one to add more (#27).

use super::{Face, Tile, tiles};
use crate::config::Rgba;
use crate::controls::system;
use crate::events::AppEvent;
use crate::i18n::tr;
use crate::layout::RectF;
use crate::panels::{Ctx, Panel, PanelId};
use crate::ui::brand::Brands;
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};
use crate::window::tray::TrayCommand;

const COLUMNS: usize = 7;
/// A few tiles don't grow wider than this many to a row.
const COLUMNS_MIN: usize = 4;
const GAP: f32 = 6.0;
const RADIUS: f32 = 16.0;
const TILE_ALPHA: u8 = 0x12;
const LOGO: f32 = 30.0;
const LABEL_H: f32 = 16.0;
/// Between a logo and its name.
const SPACE: f32 = 10.0;

/// A website's tile and an app's until its icon is read.
const GLYPH_SITE: char = '\u{E774}';
const GLYPH_APP: char = '\u{E71D}';
const GLYPH_ADD: char = '\u{E710}';
const GLYPH_FOLDER: char = '\u{E8B7}';
const GLYPH_WORK: char = '\u{E821}';

pub struct AiPanel {
    brands: Brands,
    tiles: Vec<Tile>,
}

impl Default for AiPanel {
    fn default() -> Self {
        Self { brands: Brands::default(), tiles: tiles(&Default::default()) }
    }
}

/// Tile number `i` of `n`: up to seven a row, fewer share the width.
fn tile(i: usize, n: usize, area: RectF) -> RectF {
    let cols = n.clamp(COLUMNS_MIN, COLUMNS);
    let rows = n.div_ceil(cols).max(1);
    let w = (area.w - GAP * (cols - 1) as f32) / cols as f32;
    let h = (area.h - GAP * (rows - 1) as f32) / rows as f32;
    RectF { x: area.x + (i % cols) as f32 * (w + GAP), y: area.y + (i / cols) as f32 * (h + GAP), w, h }
}

impl Panel for AiPanel {
    fn id(&self) -> PanelId {
        PanelId::Ai
    }

    fn on_open(&mut self, ctx: &mut Ctx) {
        self.tiles = tiles(&ctx.cfg.ai);
        if self.tiles.iter().any(|t| matches!(t.face, Face::App(_))) {
            crate::ui::app_icons::start(ctx.tx.clone());
        }
    }

    fn on_close(&mut self, _ctx: &mut Ctx) {}

    fn draw(&mut self, p: &mut Painter, area: RectF, hits: &mut Vec<HitRegion>) {
        let theme = p.theme.clone();
        let name = TextStyle { size: 11.0, weight: 600, color: theme.text, align: Align::Center, ..TextStyle::default() };
        // The last one opens Settings, while there is room for more.
        let more = self.tiles.len() < super::MAX_TILES;
        let n = self.tiles.len() + usize::from(more);
        for (i, t) in self.tiles.iter().enumerate() {
            let r = tile(i, n, area);
            p.round_rect(r, RADIUS, Rgba(theme.text.0, theme.text.1, theme.text.2, TILE_ALPHA));
            let y = r.y + (r.h - LOGO - SPACE - LABEL_H) / 2.0;
            let logo = RectF { x: r.x + (r.w - LOGO) / 2.0, y, w: LOGO, h: LOGO };
            match &t.face {
                Face::Brand(b) => self.brands.draw(p, *b, logo),
                Face::App(source) => match crate::ui::app_icons::get(source) {
                    Some(bmp) => p.scaled_image(&bmp, logo),
                    None => p.icon(GLYPH_APP, logo, 22.0, theme.subtext),
                },
                Face::Site => p.icon(GLYPH_SITE, logo, 22.0, theme.text),
                Face::Folder => p.icon(GLYPH_FOLDER, logo, 24.0, theme.text),
                Face::Work => p.icon(GLYPH_WORK, logo, 24.0, theme.accent),
            }
            let label = RectF { x: r.x + 4.0, y: y + LOGO + SPACE, w: r.w - 8.0, h: LABEL_H };
            if t.name.trim().contains(' ') && p.text_width(&t.name, &name) > label.w {
                // Two words, two lines: there is room below.
                let two = RectF { h: 2.0 * LABEL_H, ..label };
                p.push_clip(two);
                p.text(&t.name, two, &TextStyle { ellipsis: false, ..name });
                p.pop_clip();
            } else {
                p.text_fit(&t.name, label, &name);
            }
            hits.push(HitRegion { rect: r, action: Action::Ai(i), drag: false });
        }
        if more {
            let r = tile(n - 1, n, area);
            p.round_rect(r, RADIUS, Rgba(theme.text.0, theme.text.1, theme.text.2, TILE_ALPHA / 2));
            let y = r.y + (r.h - LOGO - SPACE - LABEL_H) / 2.0;
            p.icon(GLYPH_ADD, RectF { x: r.x + (r.w - LOGO) / 2.0, y, w: LOGO, h: LOGO }, 20.0, theme.subtext);
            p.text(tr("Add app"), RectF { y: y + LOGO + SPACE, h: LABEL_H, ..r }, &TextStyle { color: theme.subtext, ..name });
            hits.push(HitRegion { rect: r, action: Action::Ai(n - 1), drag: false });
        }
    }

    fn on_action(&mut self, a: &Action, ctx: &mut Ctx) -> bool {
        if let Action::Ai(i) = a {
            let Some(t) = self.tiles.get(*i) else {
                crate::settings::window::start_on_apps();
                ctx.tx.send(AppEvent::CloseIsland);
                ctx.tx.send(AppEvent::Run(TrayCommand::OpenSettings));
                return false;
            };
            if t.face == Face::Work {
                super::open_all(super::work(&ctx.cfg.ai));
            } else if super::is_folder(&t.target) || super::is_document(&t.target) {
                super::open_all(vec![t.target.clone()]);
            } else if super::is_site(&t.target) {
                system::open(&t.target);
            } else if super::opens(&t.target) && !crate::taskbar::pins::invoke_item(&t.target) {
                crate::log::debug("ai: the app did not start");
            }
            ctx.tx.send(AppEvent::CloseIsland);
        }
        false
    }

    fn on_event(&mut self, _e: &AppEvent, _ctx: &mut Ctx) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_assistant_has_a_tile_of_its_own_with_room_for_its_name() {
        let area = RectF { x: 0.0, y: 0.0, w: 528.0, h: 202.0 };
        let mut hits = Vec::new();
        crate::ui::painter::shot::take("ai", 528, 202, |p| {
            let mut all = AiPanel { tiles: tiles(&crate::config::AiCfg { hidden: vec![], apps: vec![] }), ..AiPanel::default() };
            all.draw(p, area, &mut hits);
            let st = TextStyle { size: 11.0, weight: 600, ..TextStyle::default() };
            for l in &super::super::LINKS {
                assert!(p.text_width(l.name, &st) <= tile(0, super::super::LINKS.len() + 1, area).w, "{}", l.name);
                assert!(l.url.starts_with("https://"));
            }
        });
        assert_eq!(hits.len(), super::super::LINKS.len() + 1, "and one to add more");
        let last = hits.last().unwrap().rect;
        assert!(last.x + last.w <= area.w + 0.01 && last.y + last.h <= area.h + 0.01);
    }

    /// Turkish ones run on their own: they change the language.
    #[test]
    #[ignore = "pictures to look at"]
    fn turkish_picture_apps() {
        use crate::ui::painter::shot;
        crate::i18n::set_for_pictures();
        shot::tab_as("tr-apps-empty", PanelId::Ai, |p, area, hits| AiPanel::default().draw(p, area, hits));
        let app = |name: &str, target: &str, face: Face| Tile { name: name.into(), target: target.into(), face };
        let mut tiles = vec![app(tr("Start work"), "", Face::Work)];
        shot::tab_as("tr-apps", PanelId::Ai, |p, area, hits| {
            for (name, glyph, c) in [
                ("Excel", '\u{E80A}', Rgba(0x1D, 0x7A, 0x45, 0xFF)),
                ("Outlook", '\u{E715}', Rgba(0x1B, 0x6E, 0xC8, 0xFF)),
                ("Word", '\u{E8A5}', Rgba(0x2B, 0x57, 0x9A, 0xFF)),
                ("Teams", '\u{E716}', Rgba(0x5B, 0x5F, 0xC7, 0xFF)),
                ("Hesap Makinesi", '\u{E8EF}', Rgba(0x50, 0x58, 0x64, 0xFF)),
            ] {
                let source = format!(r"C:\Example\{name}.exe");
                crate::ui::app_icons::pretend(&source, shot::app_icon(p, 60, glyph, c));
                tiles.push(app(name, &source, Face::App(source.clone())));
            }
            tiles.push(app("Portal", "https://portal.example.com/", Face::Site));
            tiles.push(app("Raporlar", r"C:\Example\Raporlar\", Face::Folder));
            tiles.push(app("Claude", "https://claude.ai/", Face::Brand(crate::ui::brand::Brand::Claude)));
            AiPanel { tiles, ..AiPanel::default() }.draw(p, area, hits);
        });
    }

    #[test]
    #[ignore = "a picture for the README"]
    fn picture_ai() {
        crate::ui::painter::shot::tab(PanelId::Ai, |p, area, hits| AiPanel::default().draw(p, area, hits));
    }
}
