//! The writing in a part of the screen as text. Windows' own recognition reads
//! it on this PC: nothing goes online, and the picture is kept nowhere.

use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::System::UserProfile::GlobalizationPreferences;
use windows::core::{HSTRING, Result};

use super::News;
use super::capture::Shot;
use crate::events::{AppEvent, EventSender};
use crate::i18n;
use crate::log;
use crate::net;

/// Windows reads nothing in smaller pictures (px).
const LEAST: usize = 48;
/// Pictures up to this many pixels are read twice as large.
const DOUBLED_UP_TO: usize = 4_000_000;

/// What was read. It may be anything on the screen, so it is never printed.
pub struct Words {
    pub text: String,
    /// A language of the user's that Windows can't read yet (its own name,
    /// e.g. "Türkçe"), so the text was read in another and may miss letters.
    pub without: Option<String>,
}

impl std::fmt::Debug for Words {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Words ({} bytes, without {:?})", self.text.len(), self.without)
    }
}

/// Why nothing could be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Windows has no recognition for any language.
    NoEngine,
    TooLarge,
    Failed,
}

/// Solid BGRA rows from the top.
#[derive(Debug, PartialEq)]
struct Pixels {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

/// Reads `shot` in the background; `News::Text` says what it found.
pub fn read(shot: Shot, tx: EventSender) {
    net::spawn("text", move || {
        let p = Pixels { w: shot.at.width().max(0) as usize, h: shot.at.height().max(0) as usize, px: shot.px };
        tx.send(AppEvent::Tool(News::Text(words_in(p, i18n::current().locale()))));
    });
}

fn words_in(p: Pixels, tag: &str) -> std::result::Result<Words, Trouble> {
    let (engine, without) = engine(tag).ok_or(Trouble::NoEngine)?;
    let failed = |e: windows::core::Error| {
        log::debug(&format!("reading text failed: {:#010x}", e.code().0));
        Trouble::Failed
    };
    let most = OcrEngine::MaxImageDimension().map_err(failed)? as usize;
    let p = prepared(p, most).ok_or(Trouble::TooLarge)?;
    lines(&engine, &p).map(|l| Words { text: joined(&l), without }).map_err(failed)
}

/// A language to read in: its tag and whether it is written in Latin letters.
#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    tag: String,
    latin: bool,
}

impl Wanted {
    fn english(&self) -> bool {
        self.tag.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("en")) && self.tag.as_bytes().get(2).is_none_or(|c| *c == b'-')
    }
}

/// The languages to read in, best first: the island's, then the user's own
/// (Windows' list, where the keyboards' languages are too), once each. One in
/// Latin letters goes before English: its recognition reads English words as
/// well, while English loses letters such as ğ, ş and ı.
fn ordered(all: Vec<Wanted>) -> Vec<Wanted> {
    let mut once: Vec<Wanted> = Vec::new();
    for w in all {
        if !w.tag.is_empty() && !once.iter().any(|o| o.tag.eq_ignore_ascii_case(&w.tag)) {
            once.push(w);
        }
    }
    let latin_other = |w: &Wanted| w.latin && !w.english();
    let (mut first, rest): (Vec<_>, Vec<_>) = once.into_iter().partition(latin_other);
    // Only ahead of English: the island's own language, when it isn't, stays first.
    if let Some(at) = rest.iter().position(Wanted::english) {
        let (before, after) = rest.split_at(at);
        let mut out = before.to_vec();
        out.append(&mut first);
        out.extend_from_slice(after);
        return out;
    }
    first.extend(rest);
    first
}

fn wanted(tag: &str) -> Vec<Wanted> {
    let of = |t: &str| {
        let latin = Language::CreateLanguage(&HSTRING::from(t)).and_then(|l| l.Script()).is_ok_and(|s| s.to_string_lossy() == "Latn");
        Wanted { tag: t.to_string(), latin }
    };
    let mut all = vec![of(tag)];
    if let Ok(list) = GlobalizationPreferences::Languages() {
        all.extend((0..list.Size().unwrap_or(0)).filter_map(|i| list.GetAt(i).ok()).map(|t| of(&t.to_string_lossy())));
    }
    ordered(all)
}

/// The first wanted language Windows reads, else whatever it reads; with the
/// name of a better language it couldn't read in.
fn engine(tag: &str) -> Option<(OcrEngine, Option<String>)> {
    let languages = wanted(tag);
    let reads = |t: &str| Language::CreateLanguage(&HSTRING::from(t)).ok().filter(|l| OcrEngine::IsLanguageSupported(l).unwrap_or(false));
    let mut missing = None;
    for w in &languages {
        if let Some(l) = reads(&w.tag)
            && let Ok(e) = OcrEngine::TryCreateFromLanguage(&l)
        {
            return Some((e, missing));
        }
        if missing.is_none() && w.latin && !w.english() {
            missing = Language::CreateLanguage(&HSTRING::from(&w.tag)).and_then(|l| l.NativeName()).ok().map(|n| n.to_string_lossy());
            log::debug(&format!("no text recognition for {} on this PC", w.tag));
        }
    }
    let any = OcrEngine::TryCreateFromUserProfileLanguages()
        .ok()
        .or_else(|| OcrEngine::TryCreateFromLanguage(&OcrEngine::AvailableRecognizerLanguages().ok()?.GetAt(0).ok()?).ok())?;
    Some((any, missing))
}

fn lines(engine: &OcrEngine, p: &Pixels) -> Result<Vec<String>> {
    let bytes = DataWriter::new()?;
    bytes.WriteBytes(&p.px)?;
    let picture = SoftwareBitmap::CreateCopyFromBuffer(&bytes.DetachBuffer()?, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)?;
    let found = engine.RecognizeAsync(&picture)?.join()?.Lines()?;
    (0..found.Size()?).map(|i| Ok(found.GetAt(i)?.Text()?.to_string_lossy())).collect()
}

/// One line of text each, without empty ones.
fn joined(lines: &[String]) -> String {
    lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

/// As Windows reads it best: not too small, and small writing twice as large.
/// `None` when a side is longer than `most`, or there is nothing.
fn prepared(p: Pixels, most: usize) -> Option<Pixels> {
    if p.w == 0 || p.h == 0 || p.px.len() != p.w * p.h * 4 || p.w > most || p.h > most {
        return None;
    }
    let p = padded(p, LEAST.min(most));
    let small = p.w * p.h <= DOUBLED_UP_TO && p.w * 2 <= most && p.h * 2 <= most;
    Some(if small { doubled(&p) } else { p })
}

/// At least `least` wide and high, the rest in the colour of its first pixel.
fn padded(p: Pixels, least: usize) -> Pixels {
    let (w, h) = (p.w.max(least), p.h.max(least));
    if (w, h) == (p.w, p.h) {
        return p;
    }
    let mut px = p.px[..4].repeat(w * h);
    for (y, row) in p.px.chunks_exact(p.w * 4).enumerate() {
        px[y * w * 4..][..row.len()].copy_from_slice(row);
    }
    Pixels { w, h, px }
}

/// Twice as large; a new pixel is the middle of those around it.
fn doubled(p: &Pixels) -> Pixels {
    let (w, h) = (p.w * 2, p.h * 2);
    let at = |x: usize, y: usize, c: usize| u32::from(p.px[(y.min(p.h - 1) * p.w + x.min(p.w - 1)) * 4 + c]);
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (x0, y0) = (x / 2, y / 2);
            let (x1, y1) = (x0 + x % 2, y0 + y % 2);
            px.extend((0..4).map(|c| ((at(x0, y0, c) + at(x1, y0, c) + at(x0, y1, c) + at(x1, y1, c)) / 4) as u8));
        }
    }
    Pixels { w, h, px }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(w: usize, h: usize, v: &[u8]) -> Pixels {
        Pixels { w, h, px: v.iter().flat_map(|g| [*g, *g, *g, 0xFF]).collect() }
    }

    #[test]
    fn doubling_puts_the_middle_between_two_pixels() {
        let d = doubled(&grey(2, 1, &[0, 100]));
        assert_eq!((d.w, d.h), (4, 2));
        let row: Vec<u8> = d.px.chunks_exact(4).map(|p| p[0]).take(4).collect();
        assert_eq!(row, [0, 50, 100, 100]);
        assert!(d.px.chunks_exact(4).all(|p| p[3] == 0xFF));
    }

    #[test]
    fn a_thin_strip_gets_room_around_it_in_its_own_colour() {
        let p = padded(grey(2, 1, &[7, 9]), 4);
        let first: Vec<u8> = p.px.chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!((p.w, p.h), (4, 4));
        assert_eq!(first, [7, 9, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7]);
    }

    #[test]
    fn nothing_larger_than_windows_reads_is_handed_to_it() {
        assert_eq!(prepared(grey(5, 1, &[0; 5]), 4), None);
        assert_eq!(prepared(Pixels { w: 0, h: 0, px: Vec::new() }, 100), None);
        let side = |most| prepared(grey(60, 60, &[0; 3600]), most).map(|p| (p.w, p.h));
        assert_eq!((side(100), side(120)), (Some((60, 60)), Some((120, 120))));
    }

    #[test]
    fn empty_lines_are_left_out_and_the_words_never_printed() {
        let text = joined(&["One ".into(), "  ".into(), "Two".into()]);
        assert_eq!(text, "One\nTwo");
        assert_eq!(format!("{:?}", Words { text, without: None }), "Words (7 bytes, without None)");
    }

    fn w(tag: &str, latin: bool) -> Wanted {
        Wanted { tag: tag.into(), latin }
    }

    fn tags(v: Vec<Wanted>) -> Vec<String> {
        v.into_iter().map(|w| w.tag).collect()
    }

    #[test]
    fn turkish_goes_before_english_on_an_english_windows() {
        let got = ordered(vec![w("en-us", true), w("en-US", true), w("tr-TR", true)]);
        assert_eq!(tags(got), ["tr-TR", "en-us"]);
    }

    #[test]
    fn the_islands_own_language_stays_first_unless_it_is_english() {
        assert_eq!(tags(ordered(vec![w("de-DE", true), w("en-US", true), w("tr-TR", true)])), ["de-DE", "tr-TR", "en-US"]);
        assert_eq!(tags(ordered(vec![w("ja-JP", false), w("en-US", true), w("tr-TR", true)])), ["ja-JP", "tr-TR", "en-US"]);
    }

    #[test]
    fn a_language_in_other_letters_never_jumps_ahead_of_english() {
        assert_eq!(tags(ordered(vec![w("en-US", true), w("ja-JP", false)])), ["en-US", "ja-JP"]);
        assert!(w("en", true).english() && w("EN-GB", true).english());
        assert!(!w("eng-x", true).english() && !w("es-ES", true).english());
    }

    /// By hand, or where Windows has a recognition: `cargo test live_text -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs Windows' text recognition"]
    fn live_text_is_read_from_a_picture() {
        use crate::config::Rgba;
        use crate::layout::RectF;
        use crate::ui::painter::{TextStyle, shot};
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let (w, h) = (360u32, 60u32);
        let px = shot::drawn(&shot::device(), (w, h), 1.0, (0, 0), Rgba(0xFF, 0xFF, 0xFF, 0xFF), |p| {
            let st = TextStyle { size: 14.0, color: Rgba(0, 0, 0, 0xFF), ..TextStyle::default() };
            p.text("Meeting room 42", RectF { x: 12.0, y: 6.0, w: 340.0, h: 20.0 }, &st);
            p.text("Second line", RectF { x: 12.0, y: 32.0, w: 340.0, h: 20.0 }, &st);
        });
        let got = words_in(Pixels { w: w as usize, h: h as usize, px }, "en-US").map(|w| w.text);
        println!("read: {got:?}");
        if got != Err(Trouble::NoEngine) {
            assert_eq!(got.as_deref(), Ok("Meeting room 42\nSecond line"));
        }
    }
}
