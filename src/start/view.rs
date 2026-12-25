//! What Shore's Start shows and where: pure positions, and the drawing.

use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use crate::calendar::dates::{Day, distance};
use crate::calendar::holidays;
use crate::config::Rgba;
use crate::i18n::tr;
use crate::layout::RectF;
use crate::search::Found;
use crate::search::panel::{glyph_of, icon_of};
use crate::ui::app_icons;
use crate::ui::field::Field;
use crate::ui::nav::ink_on;
use crate::ui::painter::{Align, Painter, TextStyle};

pub const W: f32 = 820.0;
pub const H: f32 = TOP_H + GAP + MAIN_H;
const TOP_H: f32 = 56.0;
const GAP: f32 = 12.0;
const MAIN_H: f32 = 440.0;
const MAIN_Y: f32 = TOP_H + GAP;
const SEARCH_W: f32 = 648.0;
const ROUND: f32 = 48.0;
const ROUND_GAP: f32 = 8.0;
const LEFT_W: f32 = 440.0;
const RIGHT_X: f32 = LEFT_W + GAP;
const RIGHT_W: f32 = W - RIGHT_X;
const CARD_RADIUS: f32 = 10.0;
const PHOTO_H: f32 = 168.0;
const MEETING_H: f32 = 76.0;
const PAD: f32 = 20.0;
const HEAD_H: f32 = 24.0;
/// The user's apps: columns and rows.
const COLUMNS: usize = 4;
pub const MOST_APPS: usize = COLUMNS * 3;
const GRID_Y: f32 = MAIN_Y + 50.0;
const DISC: f32 = 52.0;
const APP_ICON: f32 = 30.0;
const SITE_H: f32 = 36.0;
const DOC_H: f32 = 42.0;
/// The results, and all apps.
const ROW_H: f32 = 40.0;
pub const ROWS: usize = 10;
const LIST_PAD: f32 = 20.0;
const DETAIL_W: f32 = 230.0;

const GLYPH_SEARCH: char = '\u{E721}';
const GLYPH_LOCK: char = '\u{E72E}';
const GLYPH_RESTART: char = '\u{E72C}';
const GLYPH_OFF: char = '\u{E7E8}';
const GLYPH_APP: char = '\u{ECAA}';
const GLYPH_SITE: char = '\u{E774}';
const GLYPH_DOC: char = '\u{E8A5}';

/// Official sites people in Turkey need most; opened only by a click.
pub const SITES: [(&str, &str); 4] = [
    ("e-Devlet", "https://www.turkiye.gov.tr"),
    ("MHRS", "https://www.mhrs.gov.tr"),
    ("GİB", "https://dijital.gib.gov.tr"),
    ("e-Okul", "https://e-okul.meb.gov.tr"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Lock,
    Restart,
    Off,
    App(usize),
    /// Every app of this PC.
    All,
    Site(usize),
    Photo,
    Doc(usize),
    Join,
    Row(usize),
}

/// A clickable part and its corner radius.
pub type Spot = (RectF, f32, Hit);

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    /// As a tile of the Apps tab or a pin of the dock names it.
    pub target: String,
}

/// A document opened before.
#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub name: String,
    pub path: String,
    pub day: Day,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    pub title: String,
    pub when: String,
    pub join: Option<String>,
}

pub struct List<'a> {
    pub rows: &'a [Found],
    pub top: usize,
    /// None: nothing Enter would open.
    pub selected: Option<usize>,
}

pub struct Scene<'a> {
    pub field: &'a Field,
    pub apps: &'a [App],
    pub sites: bool,
    pub docs: &'a [Doc],
    pub meeting: Option<&'a Meeting>,
    pub photo: Option<&'a ID2D1Bitmap1>,
    pub today: Day,
    /// Shown instead of the cards.
    pub list: Option<List<'a>>,
    /// Restart or Off, once pressed: the next press does it.
    pub armed: Option<Hit>,
    /// Where the arrow keys are.
    pub focus: Option<Hit>,
}

fn round(i: usize) -> RectF {
    RectF { x: SEARCH_W + GAP + i as f32 * (ROUND + ROUND_GAP), y: (TOP_H - ROUND) / 2.0, w: ROUND, h: ROUND }
}

fn photo_card() -> RectF {
    RectF { x: RIGHT_X, y: MAIN_Y, w: RIGHT_W, h: PHOTO_H }
}

fn meeting_card() -> RectF {
    RectF { x: RIGHT_X, y: H - MEETING_H, w: RIGHT_W, h: MEETING_H }
}

fn docs_card(meeting: bool) -> RectF {
    let y = MAIN_Y + PHOTO_H + GAP;
    let end = if meeting { H - MEETING_H - GAP } else { H };
    RectF { x: RIGHT_X, y, w: RIGHT_W, h: end - y }
}

/// How many documents fit.
pub fn docs_shown(meeting: bool) -> usize {
    ((docs_card(meeting).h - 14.0 - HEAD_H - 6.0) / DOC_H).floor() as usize
}

/// The card of a list of `rows`: no taller than they need.
fn list_card(rows: usize) -> RectF {
    RectF { x: 0.0, y: MAIN_Y, w: W, h: rows.clamp(1, ROWS) as f32 * ROW_H + 2.0 * LIST_PAD }
}

/// The pieces of glass, each with its corner radius; `list`: how many rows
/// it has, when there is one.
pub fn pieces(list: Option<usize>, meeting: bool) -> Vec<(RectF, f32)> {
    let mut v = vec![(RectF { x: 0.0, y: 0.0, w: SEARCH_W, h: TOP_H }, CARD_RADIUS)];
    v.extend((0..3).map(|i| (round(i), CARD_RADIUS)));
    if let Some(rows) = list {
        v.push((list_card(rows), CARD_RADIUS));
        return v;
    }
    v.push((RectF { x: 0.0, y: MAIN_Y, w: LEFT_W, h: MAIN_H }, CARD_RADIUS));
    v.push((photo_card(), CARD_RADIUS));
    v.push((docs_card(meeting), CARD_RADIUS));
    if meeting {
        v.push((meeting_card(), CARD_RADIUS));
    }
    v
}

fn app_cell(i: usize, sites: bool) -> RectF {
    let w = (LEFT_W - 2.0 * PAD) / COLUMNS as f32;
    let h = if sites { 100.0 } else { 120.0 };
    RectF { x: PAD + (i % COLUMNS) as f32 * w, y: GRID_Y + (i / COLUMNS) as f32 * h, w, h }
}

fn site_pill(i: usize) -> RectF {
    let gap = 8.0;
    let w = (LEFT_W - 2.0 * PAD - gap * (SITES.len() - 1) as f32) / SITES.len() as f32;
    RectF { x: PAD + i as f32 * (w + gap), y: H - PAD - SITE_H, w, h: SITE_H }
}

/// The first row shown so that `selected` is among them.
pub fn top_for(top: usize, selected: usize, rows: usize) -> usize {
    top.max((selected + 1).saturating_sub(ROWS)).min(selected).min(rows.saturating_sub(ROWS))
}

fn faint(c: Rgba, a: u8) -> Rgba {
    Rgba(c.0, c.1, c.2, a)
}

/// An app's or a file's own picture, or a glyph until there is one.
fn picture(p: &mut Painter, of: Option<&str>, glyph: char, r: RectF) {
    let c = p.theme.text;
    match of.and_then(app_icons::get) {
        Some(b) => p.scaled_image(&b, r),
        None => p.icon(glyph, r, r.h * 0.7, c),
    }
}

pub fn draw(p: &mut Painter, s: &Scene, spots: &mut Vec<Spot>) {
    for (r, radius) in pieces(s.list.as_ref().map(|l| l.rows.len()), s.meeting.is_some()) {
        p.round_rect_stroke(r, radius, 1.0, Rgba(0xFF, 0xFF, 0xFF, 0x1C));
    }
    draw_top(p, s, spots);
    match &s.list {
        Some(l) => draw_list(p, l, spots),
        None => {
            draw_apps(p, s, spots);
            draw_photo(p, s, spots);
            draw_docs(p, s, spots);
            if let Some(m) = s.meeting {
                draw_meeting(p, m, spots);
            }
        }
    }
    if let Some((r, radius, _)) = s.focus.and_then(|f| spots.iter().find(|(_, _, h)| *h == f)).copied() {
        let c = p.theme.accent;
        p.round_rect_stroke(r, radius, 2.0, c);
    }
}

fn draw_top(p: &mut Painter, s: &Scene, spots: &mut Vec<Spot>) {
    let theme = p.theme.clone();
    let bar = RectF { x: 0.0, y: 0.0, w: SEARCH_W, h: TOP_H };
    p.icon(GLYPH_SEARCH, RectF { x: 14.0, w: 32.0, ..bar }, 16.0, theme.accent);
    let text = RectF { x: 56.0, w: SEARCH_W - 80.0, ..bar };
    let asks = match s.armed {
        Some(Hit::Restart) => Some(tr("Click again to restart the PC")),
        Some(Hit::Off) => Some(tr("Click again to shut the PC down")),
        _ => None,
    };
    if let Some(asks) = asks {
        p.text(asks, text, &TextStyle { size: 15.0, weight: 600, color: theme.accent, ..TextStyle::default() });
    } else {
        s.field.draw(p, text, "", 15.0);
        if s.field.text.is_empty() {
            let st = TextStyle { size: 15.0, color: theme.subtext, ..TextStyle::default() };
            p.text(tr("Search for an app, a document or a setting"), RectF { x: text.x + 6.0, w: text.w - 6.0, ..text }, &st);
        }
    }
    for (i, (glyph, hit)) in [(GLYPH_LOCK, Hit::Lock), (GLYPH_RESTART, Hit::Restart), (GLYPH_OFF, Hit::Off)].into_iter().enumerate() {
        let r = round(i);
        let armed = s.armed == Some(hit);
        if armed {
            p.round_rect(r, ROUND / 2.0, theme.accent);
        }
        p.icon(glyph, r, 16.0, if armed { ink_on(theme.accent) } else { theme.text });
        spots.push((r, ROUND / 2.0, hit));
    }
}

fn head(p: &mut Painter, s: &str, r: RectF) {
    let st = TextStyle { size: 14.0, weight: 600, color: p.theme.text, ..TextStyle::default() };
    p.text(s, r, &st);
}

fn draw_apps(p: &mut Painter, s: &Scene, spots: &mut Vec<Spot>) {
    let theme = p.theme.clone();
    let title = RectF { x: PAD + 4.0, y: MAIN_Y + 16.0, w: 220.0, h: HEAD_H };
    head(p, tr("My apps"), title);
    let st = TextStyle { size: 12.0, weight: 600, color: theme.accent, align: Align::Center, ..TextStyle::default() };
    let w = p.text_width(tr("All apps"), &st).ceil() + 24.0;
    let all = RectF { x: LEFT_W - PAD - w, y: title.y - 2.0, w, h: 28.0 };
    p.round_rect(all, 14.0, faint(theme.text, 0x18));
    p.text(tr("All apps"), all, &st);
    spots.push((all, 14.0, Hit::All));
    let name = TextStyle { size: 11.5, color: theme.text, align: Align::Center, ..TextStyle::default() };
    for (i, a) in s.apps.iter().take(MOST_APPS).enumerate() {
        let c = app_cell(i, s.sites);
        let disc = RectF { x: c.x + (c.w - DISC) / 2.0, y: c.y + 10.0, w: DISC, h: DISC };
        p.round_rect(disc, DISC / 2.0, faint(theme.text, 0x1A));
        let site = a.target.starts_with("https://") || a.target.starts_with("http://");
        let icon = RectF { x: disc.x + (DISC - APP_ICON) / 2.0, y: disc.y + (DISC - APP_ICON) / 2.0, w: APP_ICON, h: APP_ICON };
        picture(p, (!site).then_some(a.target.as_str()), if site { GLYPH_SITE } else { GLYPH_APP }, icon);
        p.text(&a.name, RectF { x: c.x + 4.0, y: disc.y + DISC + 6.0, w: c.w - 8.0, h: 18.0 }, &name);
        spots.push((RectF { x: c.x + 3.0, y: c.y + 2.0, w: c.w - 6.0, h: 92.0 }, 18.0, Hit::App(i)));
    }
    if !s.sites {
        return;
    }
    let label = RectF { x: PAD + 4.0, y: site_pill(0).y - 24.0, w: 200.0, h: 18.0 };
    p.text(tr("Official sites"), label, &TextStyle { size: 11.5, weight: 600, color: theme.subtext, ..TextStyle::default() });
    let st = TextStyle { size: 12.5, weight: 600, color: theme.text, align: Align::Center, ..TextStyle::default() };
    for (i, (name, _)) in SITES.iter().enumerate() {
        let r = site_pill(i);
        p.round_rect(r, SITE_H / 2.0, faint(theme.text, 0x18));
        p.text(name, r, &st);
        spots.push((r, SITE_H / 2.0, Hit::Site(i)));
    }
}

fn draw_photo(p: &mut Painter, s: &Scene, spots: &mut Vec<Spot>) {
    let theme = p.theme.clone();
    let r = photo_card();
    if let Some(b) = s.photo {
        p.image(b, r, CARD_RADIUS);
    }
    let note = RectF { x: r.x + 10.0, y: r.y + r.h - 62.0, w: r.w - 20.0, h: 52.0 };
    p.round_rect(note, 22.0, Rgba(theme.tint.0, theme.tint.1, theme.tint.2, 0xDC));
    let next = holidays::next(s.today);
    let line = RectF { x: note.x + 16.0, y: note.y + 7.0, w: note.w - 32.0, h: 20.0 };
    let first = if next.is_some() { line } else { RectF { y: note.y, h: note.h, ..line } };
    p.text(&s.today.text(if crate::i18n::current() == crate::i18n::Lang::Tr { "d MMMM dddd" } else { "dddd d MMMM" }), first, &TextStyle { size: 14.0, weight: 600, color: theme.text, ..TextStyle::default() });
    if let Some((day, h)) = next {
        let text = format!("{}  ·  {}", h.name, distance(day, s.today));
        p.text(&text, RectF { y: line.y + 20.0, h: 18.0, ..line }, &TextStyle { size: 11.5, color: theme.accent, ..TextStyle::default() });
    }
    spots.push((r, CARD_RADIUS, Hit::Photo));
}

fn draw_docs(p: &mut Painter, s: &Scene, spots: &mut Vec<Spot>) {
    let theme = p.theme.clone();
    let card = docs_card(s.meeting.is_some());
    head(p, tr("Recent documents"), RectF { x: card.x + PAD, y: card.y + 14.0, w: card.w - 2.0 * PAD, h: HEAD_H });
    let top = card.y + 14.0 + HEAD_H;
    if s.docs.is_empty() {
        let st = TextStyle { size: 12.0, color: theme.subtext, ellipsis: false, ..TextStyle::default() };
        p.text(tr("What you open shows up here"), RectF { x: card.x + PAD, y: top + 4.0, w: card.w - 2.0 * PAD, h: 20.0 }, &st);
    }
    for (i, d) in s.docs.iter().take(docs_shown(s.meeting.is_some())).enumerate() {
        let r = RectF { x: card.x + 10.0, y: top + 2.0 + i as f32 * DOC_H, w: card.w - 20.0, h: DOC_H };
        picture(p, Some(&d.path), GLYPH_DOC, RectF { x: r.x + 10.0, y: r.y + (DOC_H - 22.0) / 2.0, w: 22.0, h: 22.0 });
        let when = distance(d.day, s.today);
        let st = TextStyle { size: 11.5, color: theme.subtext, align: Align::Right, ..TextStyle::default() };
        let when_w = p.text_width(&when, &st).ceil() + 2.0;
        let right = r.x + r.w - 10.0;
        p.text(&when, RectF { x: right - when_w, w: when_w, ..r }, &st);
        let x = r.x + 42.0;
        p.text(&d.name, RectF { x, w: right - when_w - 10.0 - x, ..r }, &TextStyle { size: 13.0, color: theme.text, ..TextStyle::default() });
        spots.push((r, 14.0, Hit::Doc(i)));
    }
}

fn draw_meeting(p: &mut Painter, m: &Meeting, spots: &mut Vec<Spot>) {
    let theme = p.theme.clone();
    let r = meeting_card();
    p.round_rect(r, CARD_RADIUS, theme.accent);
    let ink = ink_on(theme.accent);
    let mut w = r.w - 2.0 * PAD;
    if m.join.is_some() {
        let st = TextStyle { size: 13.0, weight: 600, color: theme.accent, align: Align::Center, ..TextStyle::default() };
        let bw = p.text_width(tr("Join"), &st).ceil() + 36.0;
        let b = RectF { x: r.x + r.w - 16.0 - bw, y: r.y + (r.h - 38.0) / 2.0, w: bw, h: 38.0 };
        p.round_rect(b, 19.0, ink);
        p.text(tr("Join"), b, &st);
        spots.push((b, 19.0, Hit::Join));
        w -= bw + 8.0;
    }
    let line = RectF { x: r.x + PAD, y: r.y + 17.0, w, h: 20.0 };
    p.text(&m.title, line, &TextStyle { size: 14.0, weight: 600, color: ink, ..TextStyle::default() });
    p.text(&m.when, RectF { y: line.y + 21.0, ..line }, &TextStyle { size: 12.0, color: ink, ..TextStyle::default() });
}

fn draw_list(p: &mut Painter, l: &List, spots: &mut Vec<Spot>) {
    let theme = p.theme.clone();
    for (k, f) in l.rows.iter().skip(l.top).take(ROWS).enumerate() {
        let i = l.top + k;
        let r = RectF { x: LIST_PAD, y: MAIN_Y + LIST_PAD + k as f32 * ROW_H, w: W - 2.0 * LIST_PAD, h: ROW_H };
        let here = l.selected == Some(i);
        if here {
            p.round_rect(r, 14.0, faint(theme.text, 0x1C));
        }
        picture(p, icon_of(&f.target).as_deref(), glyph_of(&f.target), RectF { x: r.x + 12.0, y: r.y + 8.0, w: 24.0, h: 24.0 });
        let x = r.x + 50.0;
        let detail = f.shown_detail();
        let room = r.x + r.w - 14.0 - x - if detail.is_empty() { 0.0 } else { DETAIL_W };
        let st = TextStyle { size: 14.0, weight: if here { 600 } else { 400 }, color: theme.text, ..TextStyle::default() };
        p.text(f.shown_name(), RectF { x, w: room, ..r }, &st);
        if !detail.is_empty() {
            let st = TextStyle { size: 12.0, color: theme.subtext, align: Align::Right, ..TextStyle::default() };
            p.text(detail, RectF { x: x + room + 10.0, w: DETAIL_W - 10.0, ..r }, &st);
        }
        spots.push((r, 14.0, Hit::Row(i)));
    }
    if l.rows.len() > ROWS {
        // How far down the list is.
        let track = ROWS as f32 * ROW_H;
        let h = (track * ROWS as f32 / l.rows.len() as f32).max(24.0);
        let y = (track - h) * l.top as f32 / (l.rows.len() - ROWS) as f32;
        p.round_rect(RectF { x: W - 13.0, y: MAIN_Y + LIST_PAD + y, w: 4.0, h }, 2.0, faint(theme.text, 0x50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::Target;
    use crate::ui::painter::shot;

    #[test]
    fn nothing_overlaps_and_all_stays_inside() {
        for (list, meeting) in [(None, false), (None, true), (Some(0), false), (Some(5), false), (Some(300), false)] {
            let all = pieces(list, meeting);
            for (i, (a, _)) in all.iter().enumerate() {
                assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= W && a.y + a.h <= H, "{a:?}");
                for (b, _) in &all[i + 1..] {
                    assert!(a.x + a.w < b.x || b.x + b.w < a.x || a.y + a.h < b.y || b.y + b.h < a.y, "{a:?} {b:?}");
                }
            }
        }
        assert!(app_cell(MOST_APPS - 1, true).y + 100.0 < site_pill(0).y - 24.0, "the apps end above the sites");
        assert!(app_cell(MOST_APPS - 1, false).y + 120.0 <= H);
        assert_eq!((list_card(300).h, list_card(5).h, list_card(0).h), (MAIN_H, 240.0, 80.0));
        assert_eq!((docs_shown(true), docs_shown(false)), (3, 5));
    }

    #[test]
    fn the_selected_row_is_among_those_shown() {
        assert_eq!(top_for(0, 0, 30), 0);
        assert_eq!(top_for(0, 10, 30), 1);
        assert_eq!(top_for(15, 3, 30), 3);
        assert_eq!(top_for(5, 5, 6), 0, "a short list starts at its first");
    }

    fn glass(p: &mut Painter, list: Option<usize>, meeting: bool) {
        let sea = Rgba(p.theme.tint.0, p.theme.tint.1, p.theme.tint.2, 0xFF);
        for (r, radius) in pieces(list, meeting) {
            p.round_rect(r, radius, sea);
        }
    }

    #[test]
    #[ignore = "draws pictures"]
    fn turkish_picture_start() {
        use crate::i18n::made_up as word;
        crate::i18n::set_for_pictures();
        let looks: [(&str, char, Rgba); 12] = [
            (word("Belgeler", "Documents"), '\u{E8A5}', Rgba(0x2B, 0x6C, 0xC4, 0xFF)),
            (word("Tablolar", "Sheets"), '\u{E9D2}', Rgba(0x1F, 0x8A, 0x55, 0xFF)),
            (word("Sunumlar", "Slides"), '\u{E8A1}', Rgba(0xC8, 0x55, 0x2B, 0xFF)),
            (word("Posta", "Mail"), '\u{E715}', Rgba(0x2A, 0x86, 0xC9, 0xFF)),
            (word("Mesajlar", "Messages"), '\u{E8BD}', Rgba(0x5C, 0x5F, 0xC0, 0xFF)),
            (word("Tarayıcı", "Browser"), '\u{E774}', Rgba(0x1A, 0x9A, 0xA8, 0xFF)),
            (word("Klasörler", "Folders"), '\u{E8B7}', Rgba(0xD9, 0xA4, 0x2A, 0xFF)),
            (word("Hesap", "Calculator"), '\u{E8EF}', Rgba(0x55, 0x60, 0x6E, 0xFF)),
            (word("Notlar", "Notes"), '\u{E70B}', Rgba(0xB9, 0x8A, 0x1E, 0xFF)),
            (word("Müzik", "Music"), '\u{E8D6}', Rgba(0xB8, 0x3C, 0x66, 0xFF)),
            (word("Haritalar", "Maps"), '\u{E707}', Rgba(0x3E, 0x94, 0x4A, 0xFF)),
            (word("Kamera", "Camera"), '\u{E722}', Rgba(0x3B, 0x4B, 0x57, 0xFF)),
        ];
        let app = |(name, _, _): &(&str, char, Rgba)| App { name: (*name).into(), target: format!("C:\\{name}.exe") };
        let apps: Vec<App> = looks.iter().map(app).collect();
        let today = Day { year: 2026, month: 12, day: 23 };
        let doc = |name: &str, back: i64| Doc { name: name.into(), path: String::new(), day: Day::from_number(today.number() - back) };
        let docs = [doc(word("Bütçe 2027 taslak.xlsx", "Budget 2027 draft.xlsx"), 0), doc(word("Toplantı notları.docx", "Meeting notes.docx"), 0), doc(word("Sunum son hâli.pptx", "Slides final.pptx"), 1), doc(word("Teklif.pdf", "Offer.pdf"), 2), doc(word("Adres listesi.xlsx", "Address list.xlsx"), 4)];
        let meeting = Meeting { title: word("Haftalık ekip toplantısı", "Weekly team meeting").into(), when: format!("10:30  ·  {}", tr("On now")), join: Some("x".into()) };
        let ready = |p: &mut Painter| {
            for (a, (_, glyph, c)) in apps.iter().zip(looks) {
                let b = shot::app_icon(p, 64, glyph, c);
                app_icons::pretend(&a.target, b);
            }
        };
        let empty = Field::typed("");
        for (name, meets) in [("shore-start", true), ("shore-start-free", false)] {
            shot::clear(name, W as u32, H as u32, |p| {
                ready(p);
                glass(p, None, meets);
                let photo = shot::city(p, "in-new-york-bay");
                let s = Scene { field: &empty, apps: &apps, sites: crate::i18n::current() == crate::i18n::Lang::Tr, docs: &docs, meeting: meets.then_some(&meeting), photo: Some(&photo), today, list: None, armed: None, focus: None };
                draw(p, &s, &mut Vec::new());
            });
        }
        let typed = Field::typed("not");
        let found = |name: &str, detail: &str, target| Found { name: name.into(), detail: detail.into(), target };
        let rows = [
            found("Notlar", "App", Target::App("a".into())),
            found("Toplantı notları.docx", "C:\\…\\Belgeler\\Ekip", Target::File("b".into())),
            found("Notifications", "Settings", Target::Page("ms-settings:notifications")),
            found("Ders notu.pdf", "C:\\…\\Belgeler\\Okul", Target::File("c".into())),
            found("“not” için webde ara", "", Target::Web("not".into())),
        ];
        shot::clear("shore-start-search", W as u32, H as u32, |p| {
            glass(p, Some(rows.len()), false);
            let list = Some(List { rows: &rows, top: 0, selected: Some(0) });
            let s = Scene { field: &typed, apps: &apps, sites: crate::i18n::current() == crate::i18n::Lang::Tr, docs: &docs, meeting: None, photo: None, today, list, armed: None, focus: None };
            draw(p, &s, &mut Vec::new());
        });
    }
}
