//! The clipboard's ready texts: a signature, an IBAN, answers written again and
//! again. A click copies one. What they say is kept sealed for this Windows
//! account (`data\texts.json`), and never goes into the history.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use super::numbers;
use super::panel::{ClipAction, clear_confirmed, tick_ms};
use super::secret;
use super::store::accept_text;
use crate::config::Rgba;
use crate::i18n::tr;
use crate::kept;
use crate::layout::RectF;
use crate::log;
use crate::ui::field::Field;
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};
use crate::ui::textbox::TextBox;

/// The most there are.
const MOST: usize = 60;
const CARD_W: f32 = 148.0;
const GAP: f32 = 10.0;
const RADIUS: f32 = 14.0;
const PAD: f32 = 12.0;
const FOOT_H: f32 = 26.0;
const NAME_H: f32 = 30.0;
/// Whether a number in it is written right.
const CHECK_H: f32 = 18.0;
const WHEEL_STEP: f32 = 60.0;
/// Of a long one a card draws only this much.
const SHOWN: usize = 400;
const COPIED_MS: u64 = 2000;
const DANGER: Rgba = Rgba(0xFF, 0x45, 0x3A, 0xFF);

const GLYPH_NEW: char = '\u{E710}';
const GLYPH_EDIT: char = '\u{E70F}';
const GLYPH_DELETE: char = '\u{E74D}';
const GLYPH_COPY: char = '\u{E8C8}';
const GLYPH_DONE: char = '\u{E73E}';
const GLYPH_WRONG: char = '\u{E783}';

#[derive(Clone, Debug, PartialEq)]
pub enum ReadyAction {
    New,
    Copy(usize),
    Edit(usize),
    /// Only the second click does it.
    Delete(usize),
    /// Into the name's box.
    Name,
    Done,
}

#[derive(Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Ready {
    #[serde(default)]
    pub name: String,
    pub text: String,
}

impl Ready {
    /// Its name, or else its first words.
    fn title(&self) -> &str {
        let first = || self.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        Some(self.name.trim()).filter(|n| !n.is_empty()).unwrap_or_else(first)
    }
}

/// One being written.
#[derive(Default)]
struct Editing {
    /// Which one; `None` for a new one.
    at: Option<usize>,
    name: Field,
    text: TextBox,
}

#[derive(Default)]
pub struct ReadyTexts {
    list: Vec<Ready>,
    /// Sealed by another account: not shown, but kept as they are.
    locked: Vec<Ready>,
    /// Where they are kept, once read.
    file: Option<PathBuf>,
    editing: Option<Editing>,
    scroll: f32,
    delete_armed: Option<(usize, u64)>,
    copied: Option<(usize, u64)>,
}

fn faint(c: Rgba, a: u8) -> Rgba {
    Rgba(c.0, c.1, c.2, a)
}

impl ReadyTexts {
    /// Reads them, the first time.
    pub fn open(&mut self, file: PathBuf) {
        if self.file.is_some() {
            return;
        }
        for r in kept::load::<Vec<Ready>>(&file) {
            match secret::unseal(&r.text) {
                Some(text) => self.list.push(Ready { text, ..r }),
                None => self.locked.push(r),
            }
        }
        self.file = Some(file);
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        // All or nothing: one that can't be sealed is neither lost nor written in the clear.
        let sealed: Option<Vec<Ready>> = self.list.iter().map(|r| Some(Ready { text: secret::seal(&r.text)?, ..r.clone() })).collect();
        let Some(sealed) = sealed else {
            log::debug("sealing the ready texts failed: they aren't kept");
            return;
        };
        if let Err(e) = kept::save(file, &sealed.iter().chain(&self.locked).collect::<Vec<_>>()) {
            log::debug(&format!("keeping the ready texts failed: {e}"));
        }
    }

    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    /// Opens one to write in, or a new one.
    fn edit(&mut self, at: Option<usize>, hwnd: HWND) {
        if at.is_none() && self.list.len() >= MOST {
            return;
        }
        let of = at.and_then(|i| self.list.get(i)).cloned().unwrap_or_default();
        let mut e = Editing { at, ..Editing::default() };
        e.name.text = of.name;
        e.text.set(&of.text);
        // A new one begins with its name.
        match at {
            Some(_) => e.text.keys.focus(hwnd),
            None => e.name.focus(hwnd),
        }
        self.delete_armed = None;
        self.editing = Some(e);
    }

    /// Takes over what was written. Without a text nothing changes: a new one
    /// goes, an old one stays as it was.
    pub fn finish(&mut self) {
        let Some(mut e) = self.editing.take() else { return };
        e.name.release();
        e.text.keys.release();
        let new = Ready { name: e.name.text.trim().to_string(), text: e.text.text().to_string() };
        if !accept_text(&new.text) {
            return;
        }
        match e.at.and_then(|i| self.list.get_mut(i)) {
            Some(old) if *old == new => return,
            Some(old) => *old = new,
            None => {
                self.list.push(new);
                // The new one is the last: bring it into view.
                self.scroll = f32::MAX;
            }
        }
        self.save();
    }

    fn delete(&mut self, i: usize) {
        let armed = self.delete_armed.filter(|(of, _)| *of == i).map(|(_, at)| at);
        if !clear_confirmed(armed, tick_ms()) {
            self.delete_armed = Some((i, tick_ms()));
            return;
        }
        self.delete_armed = None;
        self.copied = None;
        if i < self.list.len() {
            self.list.remove(i);
            self.save();
        }
    }

    /// The text to copy, as other programs want its lines.
    pub fn text(&self, i: usize) -> Option<String> {
        self.list.get(i).map(|r| r.text.replace('\n', "\r\n"))
    }

    pub fn was_copied(&mut self, i: usize) {
        self.copied = Some((i, tick_ms()));
    }

    /// All but copying, which is the clipboard's.
    pub fn act(&mut self, a: &ReadyAction, hwnd: HWND) {
        match a {
            ReadyAction::New => self.edit(None, hwnd),
            ReadyAction::Edit(i) => self.edit(Some(*i), hwnd),
            ReadyAction::Delete(i) => self.delete(*i),
            ReadyAction::Name => self.to_name(hwnd),
            ReadyAction::Done => self.finish(),
            ReadyAction::Copy(_) => {}
        }
    }

    /// The keyboard goes to the name, or to the text: never to both, and the
    /// window that had it before is still known at the end.
    fn to_name(&mut self, hwnd: HWND) {
        let Some(e) = &mut self.editing else { return };
        e.text.keys.hand_over(e.name.keys());
        e.name.focus(hwnd);
    }

    fn to_text(&mut self, hwnd: HWND) {
        let Some(e) = &mut self.editing else { return };
        e.name.keys().hand_over(&mut e.text.keys);
        e.text.keys.focus(hwnd);
    }

    pub fn on_char(&mut self, c: char, hwnd: HWND) -> bool {
        let Some(e) = &mut self.editing else { return false };
        match c {
            '\u{1b}' => self.finish(),
            '\r' | '\t' if e.name.active() => self.to_text(hwnd),
            c if e.name.active() => e.name.type_char(c),
            c if e.text.keys.active() => e.text.on_char(c, hwnd),
            _ => return false,
        }
        true
    }

    pub fn on_key(&mut self, key: VIRTUAL_KEY) -> bool {
        self.editing.as_mut().is_some_and(|e| e.text.keys.active() && e.text.on_key(key))
    }

    pub fn press(&mut self, x: f32, y: f32, hwnd: HWND) -> bool {
        if !self.editing.as_mut().is_some_and(|e| e.text.press(x, y)) {
            return false;
        }
        self.to_text(hwnd);
        true
    }

    pub fn drag(&mut self, x: f32, y: f32) {
        if let Some(e) = &mut self.editing {
            e.text.drag(x, y);
        }
    }

    pub fn has_keyboard(&self) -> bool {
        self.editing.as_ref().is_some_and(|e| e.name.has_keyboard() || e.text.keys.has_keyboard())
    }

    /// Only until a question or an answer on a card is gone.
    pub fn tick_ms(&self) -> Option<u32> {
        (self.delete_armed.is_some() || self.copied.is_some()).then_some(500)
    }

    pub fn set_scroll(&mut self, v: f32) {
        self.scroll = v;
    }

    pub fn on_wheel(&mut self, delta: i32) {
        match &mut self.editing {
            Some(e) => e.text.on_wheel(delta),
            None => self.scroll -= delta as f32 / 120.0 * WHEEL_STEP,
        }
    }

    pub fn draw(&mut self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>) {
        self.delete_armed = self.delete_armed.filter(|(_, at)| clear_confirmed(Some(*at), tick_ms()));
        self.copied = self.copied.filter(|(_, at)| tick_ms().saturating_sub(*at) <= COPIED_MS);
        if let Some(e) = &mut self.editing {
            return draw_editing(p, r, e, hits);
        }
        // The first place is for a new one.
        let all = (self.list.len() + 1) as f32 * (CARD_W + GAP) - GAP;
        self.scroll = self.scroll.min(all - r.w).max(0.0);
        crate::ui::scroll::report(r, self.scroll, all, true, WHEEL_STEP);
        p.push_clip(r);
        for i in 0..=self.list.len() {
            let card = RectF { x: r.x + i as f32 * (CARD_W + GAP) - self.scroll, w: CARD_W, ..r };
            if card.x + card.w <= r.x || card.x >= r.x + r.w {
                continue;
            }
            match i.checked_sub(1) {
                None => self.draw_new(p, card, hits),
                Some(i) => self.draw_card(p, card, i, hits),
            }
        }
        p.pop_clip();
    }

    fn draw_new(&self, p: &mut Painter, r: RectF, hits: &mut Vec<HitRegion>) {
        let theme = p.theme.clone();
        let full = self.list.len() >= MOST;
        p.round_rect(r, RADIUS, faint(theme.text, 0x0C));
        let mid = r.y + r.h / 2.0;
        p.icon(GLYPH_NEW, RectF { y: mid - 26.0, h: 24.0, ..r }, 17.0, theme.accent);
        let st = TextStyle { size: 12.5, weight: 600, color: theme.text, align: Align::Center, ..TextStyle::default() };
        p.text(if full { tr("No more fit") } else { tr("New text") }, RectF { y: mid + 4.0, h: 18.0, ..r }, &st);
        hits.push(HitRegion { rect: r, action: Action::Clip(ClipAction::Ready(ReadyAction::New)), drag: false });
    }

    fn draw_card(&self, p: &mut Painter, r: RectF, i: usize, hits: &mut Vec<HitRegion>) {
        let theme = p.theme.clone();
        let one = &self.list[i];
        p.round_rect(r, RADIUS, faint(theme.text, 0x12));
        let inner = RectF { x: r.x + PAD, w: r.w - 2.0 * PAD, ..r };
        let title = TextStyle { size: 13.0, weight: 700, color: theme.text, ..TextStyle::default() };
        p.text(one.title(), RectF { y: r.y + 9.0, h: 20.0, ..inner }, &title);
        let checked = numbers::check(&one.name, &one.text);
        let check_h = if checked.is_some() { CHECK_H } else { 0.0 };
        let body = RectF { y: r.y + 32.0, h: (r.h - 32.0 - check_h - FOOT_H - 4.0).max(0.0), ..inner };
        let words: String = one.text.chars().take(SHOWN).collect();
        p.text_top(words.trim(), body, &TextStyle { size: 12.0, color: theme.subtext, ellipsis: false, ..TextStyle::default() });
        if let Some(ok) = checked {
            let line = RectF { y: r.y + r.h - FOOT_H - CHECK_H - 2.0, h: CHECK_H, ..inner };
            let (glyph, words, color) = if ok { (GLYPH_DONE, tr("Number is valid"), theme.accent) } else { (GLYPH_WRONG, tr("Check the number"), DANGER) };
            p.icon(glyph, RectF { w: 14.0, ..line }, 11.0, color);
            p.text(words, RectF { x: line.x + 19.0, w: line.w - 19.0, ..line }, &TextStyle { size: 11.0, weight: 600, color, ..TextStyle::default() });
        }
        let act = |a| Action::Clip(ClipAction::Ready(a));
        hits.push(HitRegion { rect: RectF { h: r.h - FOOT_H, ..r }, action: act(ReadyAction::Copy(i)), drag: false });

        let foot = RectF { y: r.y + r.h - FOOT_H, h: FOOT_H - 4.0, ..inner };
        let small = TextStyle { size: 11.0, weight: 600, color: theme.accent, ..TextStyle::default() };
        if self.delete_armed.is_some_and(|(of, _)| of == i) {
            let ask = RectF { x: r.x + 6.0, w: r.w - 12.0, ..foot };
            p.round_rect(ask, ask.h / 2.0, faint(DANGER, 0x33));
            p.text(tr("Delete it?"), ask, &TextStyle { color: DANGER, align: Align::Center, ..small });
            hits.push(HitRegion { rect: ask, action: act(ReadyAction::Delete(i)), drag: false });
            return;
        }
        let copied = self.copied.is_some_and(|(of, _)| of == i);
        let (glyph, color) = if copied { (GLYPH_DONE, theme.accent) } else { (GLYPH_COPY, theme.subtext) };
        p.icon(glyph, RectF { w: 14.0, ..foot }, 11.0, color);
        if copied {
            p.text(tr("Copied"), RectF { x: foot.x + 19.0, w: foot.w - 19.0 - 46.0, ..foot }, &small);
        }
        let bin = RectF { x: r.x + r.w - 30.0, w: 24.0, ..foot };
        let pen = RectF { x: bin.x - 24.0, ..bin };
        for (at, glyph, a) in [(bin, GLYPH_DELETE, ReadyAction::Delete(i)), (pen, GLYPH_EDIT, ReadyAction::Edit(i))] {
            p.icon(glyph, at, 11.0, theme.subtext);
            hits.push(HitRegion { rect: at, action: act(a), drag: false });
        }
    }
}

fn draw_editing(p: &mut Painter, r: RectF, e: &mut Editing, hits: &mut Vec<HitRegion>) {
    let theme = p.theme.clone();
    let alpha = |on: bool| if on { 0x24 } else { 0x14 };
    let bold = TextStyle { size: 12.5, weight: 600, color: theme.text, align: Align::Center, ..TextStyle::default() };
    let done = tr("Done");
    let dw = (p.text_width(done, &bold).ceil() + 32.0).max(76.0);
    let button = RectF { x: r.x + r.w - dw, w: dw, h: NAME_H, ..r };
    p.round_rect(button, NAME_H / 2.0, faint(theme.text, 0x2A));
    p.text(done, button, &bold);
    hits.push(HitRegion { rect: button, action: Action::Clip(ClipAction::Ready(ReadyAction::Done)), drag: false });

    let name = RectF { w: r.w - dw - GAP, h: NAME_H, ..r };
    p.round_rect(name, NAME_H / 2.0, faint(theme.text, alpha(e.name.active())));
    e.name.draw(p, RectF { x: name.x + 14.0, w: name.w - 28.0, ..name }, tr("Name, e.g. Signature"), 13.0);
    hits.push(HitRegion { rect: name, action: Action::Clip(ClipAction::Ready(ReadyAction::Name)), drag: false });

    let text = RectF { y: r.y + NAME_H + 8.0, h: r.h - NAME_H - 8.0, ..r };
    p.round_rect(text, RADIUS, faint(theme.text, alpha(e.text.keys.active())));
    e.text.draw(p, text.inset(PAD), tr("The text a click copies"), 13.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, text: &str) -> Ready {
        Ready { name: name.into(), text: text.into() }
    }

    fn opened(name: &str) -> ReadyTexts {
        let mut r = ReadyTexts::default();
        r.open(kept::test_file(name));
        r
    }

    /// Written without a window, as if typed.
    fn write(r: &mut ReadyTexts, at: Option<usize>, name: &str, text: &str) {
        let mut e = Editing { at, ..Editing::default() };
        e.name.text = name.into();
        e.text.set(text);
        r.editing = Some(e);
        r.finish();
    }

    #[test]
    fn what_is_written_is_there_next_time_and_sealed_on_disk() {
        let file = kept::test_file("ready-again");
        let mut r = opened("ready-again");
        write(&mut r, None, " Signature ", "Kind regards\nAda");
        write(&mut r, Some(0), "Signature", "Best wishes\nAda");
        drop(r);
        assert!(!String::from_utf8_lossy(&std::fs::read(&file).unwrap()).contains("wishes"));
        let r = opened("ready-again");
        assert!(r.list == [one("Signature", "Best wishes\nAda")]);
        assert_eq!(r.text(0).as_deref(), Some("Best wishes\r\nAda"));
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn one_emptied_by_mistake_stays_and_an_empty_new_one_goes() {
        let mut r = ReadyTexts { list: vec![one("a", "text")], ..ReadyTexts::default() };
        write(&mut r, Some(0), "a", "  \n");
        write(&mut r, None, "b", "");
        assert!(r.list == [one("a", "text")]);
    }

    #[test]
    fn deleting_asks_first_and_each_card_for_itself() {
        let mut r = ReadyTexts { list: vec![one("a", "1"), one("b", "2")], ..ReadyTexts::default() };
        r.delete(0);
        r.delete(1);
        assert_eq!(r.list.len(), 2);
        r.delete(1);
        assert!(r.list == [one("a", "1")]);
    }

    #[test]
    fn what_another_account_sealed_is_kept_as_it_is() {
        let file = kept::test_file("ready-locked");
        kept::save(&file, &[one("theirs", "not sealed by us")]).unwrap();
        let mut r = opened("ready-locked");
        assert!(r.list.is_empty());
        write(&mut r, None, "mine", "hello");
        drop(r);
        let on_disk: Vec<Ready> = kept::load(&file);
        assert!(on_disk.contains(&one("theirs", "not sealed by us")) && on_disk.len() == 2);
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn one_without_a_name_is_called_by_its_first_words() {
        assert_eq!((one(" ", "\n Hello \nyou").title(), one("Reply", "Hello").title()), ("Hello", "Reply"));
    }

    pub fn samples() -> ReadyTexts {
        use crate::i18n::made_up as word;
        let list = vec![
            one(word("İmza", "Signature"), word("Saygılarımla,\nAyşe Örnek\nÖrnek A.Ş. · Satın Alma", "Kind regards,\nAyşe Örnek\nÖrnek A.Ş. · Purchasing")),
            one("IBAN", "TR33 0006 1005 1978 6457 8413 26\nÖrnek A.Ş."),
            one(word("Vergi numarası", "Tax number"), "1234567891"),
            one(word("Teklif yanıtı", "Reply to an offer"), word("Merhaba,\n\nTeklifinizi aldık, inceleyip en geç cuma günü dönüş yapacağız.", "Hello,\n\nWe have your offer and will get back to you by Friday.")),
        ];
        ReadyTexts { list, copied: Some((0, tick_ms())), ..ReadyTexts::default() }
    }

    pub fn being_written() -> ReadyTexts {
        let mut e = Editing { name: Field::typed("Teklif yanıtı"), ..Editing::default() };
        e.text.set("Merhaba,\n\nTeklifinizi aldık, inceleyip en geç cuma günü dönüş yapacağız.\n\nSaygılarımla");
        ReadyTexts { editing: Some(e), ..ReadyTexts::default() }
    }
}

#[cfg(test)]
pub use tests::{being_written, samples};
