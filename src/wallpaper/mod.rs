//! The Wallpapers tab: sections of pictures that change every day, cut to
//! the screen's size; a click puts one on the desktop. The user's own
//! wallpaper is copied first and stays one click away. Everything is kept in
//! `data\wallpapers`.

pub mod colours;
pub mod daylight;
pub mod desk;
pub mod mine;
pub mod panel;
pub mod sources;
pub mod themed;
pub mod today;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::calendar::dates::Day;
use crate::events::{AppEvent, EventSender};
use crate::layout::RectI;
use crate::log;
use crate::monitors;
use crate::net::{self, Net};
use crate::render::image::{decode_pixels, save_cut};
use desk::Slot;
use sources::{Picture, SECTIONS, Section, THUMB};

/// One job at a time changes the desktop or deletes files.
static JOB: Mutex<()> = Mutex::new(());

/// Windows takes a moment to put a picture up (about 0.3 s here).
const SETTLE: Duration = Duration::from_secs(10);
const SETTLE_STEP: Duration = Duration::from_millis(50);

/// Copies of the user's own wallpaper start with this.
const YOURS: &str = "yours-";
// What went wrong, in English: the tab translates them where it shows them.
const OFFLINE: &str = k!("The picture service didn't answer");
const NO_PICTURES: &str = k!("There are no pictures in the folder yet");
const NOT_SET: &str = k!("Windows didn't take the picture");
const GONE: &str = k!("That screen isn't there any more");
const NOT_KEPT: &str = k!("Couldn't keep a copy of your own wallpaper, so nothing was changed");

/// A wallpaper in the tab.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pick {
    /// The user's own, from before ours.
    Yours,
    Picture(String),
}

/// A connected screen and what it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// As Windows' wallpaper service names it.
    pub screen: String,
    pub at: RectI,
    pub pick: Pick,
}

/// Small pixels of a card, ready to upload (premultiplied BGRA).
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Pixels({}x{})", self.w, self.h)
    }
}

/// What the background jobs tell the tab.
#[derive(Debug)]
pub enum News {
    Pictures(Section, Vec<Picture>),
    /// What each screen shows, from left to right.
    Current(Vec<Shown>),
    Thumb(Pick, Pixels),
    /// The section's list is up to date, or why not.
    Looked(Section, Result<(), String>),
    /// A change is done, or why not.
    Changed(Result<(), String>),
    /// The picture of the day is up, or why not.
    Daily(Result<(), String>),
}

/// Kept between runs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Screen and file name (in our folder) of the user's own wallpaper.
    yours: Vec<(String, String)>,
    /// The last picture put up by itself.
    daily: String,
}

/// A section's pictures as last fetched.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Listed {
    /// The day they are for (see `Day::number`).
    day: i64,
    pictures: Vec<Picture>,
}

fn list_file(s: Section) -> String {
    format!("shown-{}.json", s.name())
}

fn dir() -> PathBuf {
    let d = crate::config::data_dir().join("wallpapers");
    let _ = std::fs::create_dir_all(d.join("small"));
    d
}

fn read_json<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read(dir().join(name)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// What is kept between runs. Not there yet is fine; there but unreadable
/// isn't: writing it anew would forget the user's own wallpaper.
fn read_kept() -> Result<Kept, String> {
    let bytes = match std::fs::read(dir().join("kept.json")) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Kept::default()),
        Err(e) => {
            log::debug(&format!("kept.json: {e}"));
            return Err(NOT_KEPT.into());
        }
    };
    serde_json::from_slice(&bytes).map_err(|e| {
        log::debug(&format!("kept.json: {e}"));
        NOT_KEPT.into()
    })
}

/// Written beside and moved into place, so no half file is ever used.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path)
}

fn write_json<T: Serialize>(name: &str, v: &T) -> std::io::Result<()> {
    write_whole(&dir().join(name), &serde_json::to_vec(v)?)
}

/// The largest screen's size, which the pictures are cut to.
pub fn screen_size() -> (u32, u32) {
    let sizes = monitors::enumerate().into_iter().map(|m| (m.rect.width().max(1) as u32, m.rect.height().max(1) as u32));
    sizes.max_by_key(|(w, h)| u64::from(*w) * u64::from(*h)).unwrap_or((1920, 1080))
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// Whether a file is in our folder, or was before the app was moved.
fn in_ours(p: &Path, folder: &Path) -> bool {
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    p.parent().is_some_and(|d| same_path(d, folder) || lower(d).ends_with(r"data\wallpapers"))
}

/// The picture of ours a desktop path shows; `None` for the user's own.
fn ours(path: &str, folder: &Path) -> Option<String> {
    let p = Path::new(path);
    if !in_ours(p, folder) {
        return None;
    }
    sources::id_of_file(p.file_name()?.to_str()?).map(str::to_string)
}

fn current(slots: &[Slot], folder: &Path) -> Pick {
    slots.iter().find_map(|s| ours(&s.path, folder)).map_or(Pick::Yours, Pick::Picture)
}

/// What each screen shows, from left to right.
fn shown(slots: &[Slot], places: &[(String, RectI)], folder: &Path) -> Vec<Shown> {
    let mut out: Vec<Shown> = slots
        .iter()
        .map(|s| Shown {
            screen: s.screen.clone(),
            at: places.iter().find(|(screen, _)| *screen == s.screen).map(|(_, at)| *at).unwrap_or_default(),
            pick: ours(&s.path, folder).map_or(Pick::Yours, Pick::Picture),
        })
        .collect();
    out.sort_by_key(|s| (s.at.left, s.at.top));
    out
}

fn send_current(tx: &EventSender, slots: &[Slot]) {
    send(tx, News::Current(shown(slots, &desk::places().unwrap_or_default(), &dir())));
}

/// The screens a change is for: one, or all of them.
fn meant(slots: &[Slot], on: Option<&str>) -> Vec<Slot> {
    slots.iter().filter(|s| on.is_none_or(|one| one == s.screen)).cloned().collect()
}

/// The extension for the copy; Windows keeps a JPEG without one when the
/// original is gone.
fn copy_ext(path: &Path) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if (2..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) { ext } else { "jpg".into() }
}

/// Where Windows keeps the picture it last put up itself.
fn windows_copy() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")
}

/// Whether a screen shows something of the user's that isn't kept yet. A
/// screen without a picture never replaces a picture kept before.
fn is_new_own(s: &Slot, kept: &Kept, folder: &Path) -> bool {
    if s.path.is_empty() {
        return !kept.yours.iter().any(|(screen, f)| *screen == s.screen || !f.is_empty());
    }
    let p = Path::new(&s.path);
    let is_copy = in_ours(p, folder) && p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with(YOURS));
    !is_copy && ours(&s.path, folder).is_none()
}

/// `kept` with a screen's own picture in place of the one before.
fn with_own(kept: &Kept, screen: &str, file: String) -> Kept {
    let others = kept.yours.iter().filter(|(s, _)| s != screen).cloned();
    Kept { yours: others.chain([(screen.to_string(), file)]).collect(), ..kept.clone() }
}

/// Copies the user's own wallpaper into our folder when it isn't there yet.
fn keep_yours(slots: &[Slot], kept: &Kept) -> std::io::Result<Kept> {
    let folder = dir();
    let new: Vec<&Slot> = slots.iter().filter(|s| is_new_own(s, kept, &folder)).collect();
    if new.is_empty() {
        return Ok(kept.clone());
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut next = kept.clone();
    for (i, s) in new.into_iter().enumerate() {
        if s.path.is_empty() {
            next = with_own(&next, &s.screen, String::new());
            continue;
        }
        let mut name = format!("{YOURS}{stamp}-{i}.{}", copy_ext(Path::new(&s.path)));
        if std::fs::copy(&s.path, folder.join(&name)).is_err() {
            name = format!("{YOURS}{stamp}-{i}.jpg");
            std::fs::copy(windows_copy(), folder.join(&name))?;
        }
        next = with_own(&next, &s.screen, name);
    }
    write_json("kept.json", &next)?;
    Ok(next)
}

/// Whether a file in our folder can go: only pictures we fetched that no
/// screen shows, and only while Windows says what every screen shows. The
/// copies of the user's own always stay.
fn can_go(name: &str, slots: &[Slot], elsewhere: &[String], folder: &Path) -> bool {
    let known = !slots.is_empty() && slots.iter().all(|s| !s.path.is_empty());
    let old_list = name == "pictures.json";
    let mut all = slots.iter().map(|s| &s.path).chain(elsewhere);
    // Tonight's picture stays by day, so that it is fetched once.
    let its_other = sources::id_of_file(name).and_then(themed::other);
    let shown = all.any(|p| same_path(Path::new(p), &folder.join(name)) || (its_other.is_some() && ours(p, folder).as_deref() == its_other));
    old_list || (known && !shown && (sources::id_of_file(name).is_some() || name.ends_with(".part")))
}

/// Deletes what nothing needs any more: pictures off the desktop and cards
/// no section lists. Only while holding `JOB`, after a change has settled.
fn tidy(slots: &[Slot]) {
    let folder = dir();
    let remove = |d: &Path, can_go: &dyn Fn(&str) -> bool| {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if f.path().is_file() && can_go(&f.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    };
    let listed: Vec<String> = SECTIONS.iter().flat_map(|s| read_json::<Listed>(&list_file(s.0)).pictures).map(|p| format!("{}.jpg", p.id)).collect();
    // (A half-written card is another section's, being fetched now.)
    let unlisted = |name: &str| !name.ends_with(".part") && !listed.iter().any(|l| l == name);
    remove(&folder.join("small"), &unlisted);
    remove(&today::folder(), &unlisted);
    let elsewhere = desk::on_virtual_desktops();
    remove(&folder, &|name| can_go(name, slots, &elsewhere, &folder));
}

/// How long Commons is left alone before it is asked once more.
const COMMONS_AGAIN: Duration = Duration::from_secs(3);

/// The whole picture, or one that fills a screen `width` wide where the
/// source has several sizes.
fn fetched(net: &Net, id: &str, width: u32) -> Result<Vec<u8>, String> {
    if mine::is_mine(id) {
        return mine::bytes(id);
    }
    if let Some(bytes) = sources::built_in(id) {
        return Ok(bytes.to_vec());
    }
    let of_theme = themed::address(id, width);
    let url = sources::address(id).or_else(|| of_theme.clone()).ok_or(OFFLINE)?;
    let ask = || {
        net.bytes(&url).map_err(|e| {
            log::debug(&format!("wallpaper download failed: {:#010x}", e.code().0));
            no_answer(&e)
        })
    };
    let mut got = ask()?;
    // Commons now and then refuses the first request and answers the next.
    if got.is_none() && of_theme.is_some() {
        std::thread::sleep(COMMONS_AGAIN);
        got = ask()?;
    }
    got.filter(|b| sources::is_picture(b)).ok_or(OFFLINE.to_string())
}

/// With Windows' code for why: on a company network that tells a blocked
/// site from a proxy or a certificate that isn't trusted.
fn no_answer(e: &windows::core::Error) -> String {
    crate::i18n::trf("The picture service didn't answer ({})", &[&format!("{:#010x}", e.code().0)])
}

/// The picture cut to the screen, as a file.
fn full_file(net: &Net, id: &str, size: (u32, u32)) -> Result<PathBuf, String> {
    let file = dir().join(sources::file_name(id, size));
    if file.exists() {
        return Ok(file);
    }
    let bytes = fetched(net, id, size.0)?;
    let part = file.with_extension("part");
    save_cut(&bytes, size, &part).map_err(|e| {
        log::debug(&format!("cutting a wallpaper failed: {:#010x}", e.code().0));
        k!("Couldn't save the picture").to_string()
    })?;
    std::fs::rename(&part, &file).map_err(|e| crate::i18n::trf("Couldn't save the picture: {}", &[&e]))?;
    Ok(file)
}

fn send(tx: &EventSender, n: News) {
    tx.send(AppEvent::Wallpaper(n));
}

fn send_thumb(tx: &EventSender, pick: Pick, path: &Path) {
    let pixels = std::fs::read(path).ok().and_then(|b| decode_pixels(&b, THUMB.0).ok());
    if let Some((w, h, px)) = pixels {
        send(tx, News::Thumb(pick, Pixels { w, h, px }));
    }
}

fn small_file(id: &str) -> PathBuf {
    dir().join("small").join(format!("{id}.jpg"))
}

/// Fills a section: what is kept at once, then (with `refresh`) what is new.
pub fn look(tx: EventSender, section: Section, refresh: bool) {
    net::spawn("wallpapers", move || {
        let known: Listed = read_json(&list_file(section));
        send(&tx, News::Pictures(section, known.pictures.clone()));
        let kept: Kept = read_json("kept.json");
        let slots = desk::now().unwrap_or_default();
        let now = current(&slots, &dir());
        // The user's own: on the desktop, or the copy kept of it.
        let copy = kept.yours.iter().find(|(_, f)| !f.is_empty()).map(|(_, f)| dir().join(f));
        let own = match now {
            Pick::Yours => slots.iter().find(|s| !s.path.is_empty()).map(|s| PathBuf::from(&s.path)).or(copy),
            Pick::Picture(_) => copy,
        };
        send_current(&tx, &slots);
        if let Some(path) = own {
            send_thumb(&tx, Pick::Yours, &path);
        }
        for p in &known.pictures {
            send_thumb(&tx, Pick::Picture(p.id.clone()), &small_file(&p.id));
        }
        if refresh {
            send(&tx, News::Looked(section, look_for_new(&tx, section, &known)));
        }
    });
}

/// Today's pictures of a section.
fn todays(section: Section) -> Result<Listed, String> {
    let day = Day::today().number();
    let new = Listed { day, pictures: sources::of_day(section, day) };
    if new.pictures.is_empty() {
        return Err(NO_PICTURES.into());
    }
    if let Err(e) = write_json(&list_file(section), &new) {
        log::debug(&format!("wallpaper list not saved: {e}"));
    }
    Ok(new)
}

/// A small card of a picture; from GitHub that takes the whole picture.
fn write_card(net: &Net, id: &str, to: &Path) -> Result<(), String> {
    if mine::is_mine(id) {
        return mine::write_card(id, to);
    }
    let part = to.with_extension("part");
    let bytes = fetched(net, id, THUMB.0)?;
    save_cut(&bytes, THUMB, &part).map_err(|e| e.message().to_string())?;
    std::fs::rename(&part, to).map_err(|e| e.to_string())?;
    if today::wants(id) {
        // While it is here: a larger one for Today and Start.
        let _ = std::fs::create_dir_all(today::folder());
        let (large, part) = (today::file(id), today::file(id).with_extension("part"));
        let kept = save_cut(&bytes, today::SIZE, &part).map_err(|e| e.message().to_string()).and_then(|()| std::fs::rename(&part, &large).map_err(|e| e.to_string()));
        if let Err(e) = kept {
            log::debug(&format!("larger city photo: {e}"));
        }
    }
    Ok(())
}

/// So many in a row that don't come, and the rest isn't asked for.
const GIVE_UP: usize = 2;

fn look_for_new(tx: &EventSender, section: Section, known: &Listed) -> Result<(), String> {
    let net = Net::new().map_err(|_| OFFLINE)?;
    let new = todays(section)?;
    if new.pictures != known.pictures {
        send(tx, News::Pictures(section, new.pictures.clone()));
    }
    let mut failed = Vec::new();
    for p in &new.pictures {
        let small = small_file(&p.id);
        if small.exists() {
            if !known.pictures.contains(p) {
                send_thumb(tx, Pick::Picture(p.id.clone()), &small);
            }
            continue;
        }
        match write_card(&net, &p.id, &small) {
            Ok(()) => {
                failed.clear();
                send_thumb(tx, Pick::Picture(p.id.clone()), &small);
            }
            Err(e) => {
                log::debug(&e);
                failed.push(e);
                if section != Section::Mine && failed.len() >= GIVE_UP {
                    break;
                }
            }
        }
    }
    // Not while a picture is being put up.
    let _one = JOB.lock().unwrap_or_else(|e| e.into_inner());
    tidy(&desk::now().unwrap_or_default());
    match failed.pop() {
        Some(e) if section != Section::Mine && !failed.is_empty() => Err(e),
        _ => Ok(()),
    }
}

/// Waits until `done` says so of the desktop. Windows answers "set" at once
/// and goes on showing (and reporting) the old picture for a while; whoever
/// deletes a file before that has passed leaves the desktop black.
fn settled(done: impl Fn(&[Slot]) -> bool, now: impl Fn() -> Vec<Slot>, limit: Duration) -> bool {
    let start = Instant::now();
    loop {
        if done(&now()) {
            return true;
        }
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(SETTLE_STEP);
    }
}

fn all_show(slots: &[Slot], file: &Path) -> bool {
    !slots.is_empty() && slots.iter().all(|s| same_path(Path::new(&s.path), file))
}

fn desk_now() -> Vec<Slot> {
    desk::now().unwrap_or_default()
}

/// Puts picture `id` on every screen, or on one, keeping the user's own first.
fn put_up(net: &Net, id: &str, on: Option<&str>, size: (u32, u32)) -> Result<Kept, String> {
    let file = full_file(net, id, size)?;
    // Only of the screens that change: the others go on showing theirs.
    let slots = meant(&desk::now().map_err(|_| NOT_SET)?, on);
    if on.is_some() && slots.is_empty() {
        return Err(GONE.into());
    }
    let kept = keep_yours(&slots, &read_kept()?).map_err(|e| {
        log::debug(&format!("keeping the old wallpaper failed: {e}"));
        NOT_KEPT
    })?;
    let path = file.to_string_lossy().into_owned();
    let done = match on {
        None => desk::set_all(&path),
        Some(_) => desk::set_some(&slots.iter().map(|s| Slot { path: path.clone(), ..s.clone() }).collect::<Vec<_>>()),
    };
    done.map_err(|e| {
        log::debug(&format!("setting the wallpaper failed: {:#010x}", e.code().0));
        NOT_SET
    })?;
    settled(|s| all_show(&meant(s, on), &file), desk_now, SETTLE).then_some(kept).ok_or(NOT_SET.into())
}

/// The screens to give their own picture back: those that show one of ours,
/// or none. One that shows the user's own keeps it, kept here or not.
fn to_restore(slots: &[Slot], on: Option<&str>, folder: &Path) -> Vec<Slot> {
    meant(slots, on).into_iter().filter(|s| s.path.is_empty() || ours(&s.path, folder).is_some()).collect()
}

/// The user's own wallpaper again, from the copies: everywhere, or on one.
fn put_back(on: Option<&str>) -> Result<(), String> {
    let kept = read_kept()?;
    if kept.yours.is_empty() {
        return Err(k!("There is no wallpaper of your own to go back to").into());
    }
    let (folder, before) = (dir(), desk_now());
    let slots = own_slots(&kept, &to_restore(&before, on, &folder), &folder);
    if slots.is_empty() && !before.is_empty() {
        return if meant(&before, on).is_empty() { Err(GONE.into()) } else { Ok(()) };
    }
    // `set_each` knows how to show no picture at all, but only everywhere.
    let done = if slots.len() == before.len() { desk::set_each(&slots) } else { desk::set_some(&slots) };
    done.map_err(|_| NOT_SET.to_string())?;
    let shows = |now: &[Slot], s: &Slot| now.iter().any(|n| n.screen == s.screen && same_path(Path::new(&n.path), Path::new(&s.path)));
    let done = |now: &[Slot]| {
        let mut own = slots.iter().filter(|s| !s.path.is_empty()).peekable();
        !now.is_empty() && if own.peek().is_some() { own.all(|s| shows(now, s)) } else { current(&meant(now, on), &folder) == Pick::Yours }
    };
    settled(done, desk_now, SETTLE).then_some(()).ok_or(NOT_SET.into())
}

/// The user's own picture for every screen there is now; one that came later
/// gets another screen's.
fn own_slots(kept: &Kept, now: &[Slot], folder: &Path) -> Vec<Slot> {
    let full = |f: &str| if f.is_empty() { String::new() } else { folder.join(f).to_string_lossy().into_owned() };
    let any = kept.yours.iter().find(|(_, f)| !f.is_empty()).map_or("", |(_, f)| f);
    let of = |screen: &str| kept.yours.iter().find(|(s, _)| s == screen).map_or(any, |(_, f)| f);
    now.iter().map(|s| Slot { screen: s.screen.clone(), path: full(of(&s.screen)) }).collect()
}

/// Only once the change has settled.
fn after_change(tx: &EventSender) {
    let slots = desk_now();
    if !slots.is_empty() {
        send_current(tx, &slots);
        tidy(&slots);
    }
}

/// Whether the desktop's picture is another one tomorrow.
pub fn changes_daily(cfg: &crate::config::Config) -> bool {
    cfg.wallpapers.section().is_some()
}

/// Changes the wallpaper, as clicked: on screen `on`, or on all of them.
pub fn choose(tx: EventSender, pick: Pick, on: Option<String>, size: (u32, u32)) {
    net::spawn("wallpaper", move || {
        let _one = JOB.lock().unwrap_or_else(|e| e.into_inner());
        let done = match &pick {
            Pick::Yours => put_back(on.as_deref()),
            Pick::Picture(id) => Net::new().map_err(|_| OFFLINE.to_string()).and_then(|net| put_up(&net, id, on.as_deref(), size).map(|_| ())),
        };
        if done.is_ok() {
            after_change(&tx);
        }
        send(&tx, News::Changed(done));
    });
}

/// Puts a theme's picture up on every screen; `then` is the other one of the
/// two that change with the day, fetched now while the user is there.
pub fn choose_theirs(tx: EventSender, id: &'static str, then: Option<&'static str>, size: (u32, u32)) {
    net::spawn("wallpaper", move || {
        let _one = JOB.lock().unwrap_or_else(|e| e.into_inner());
        let net = Net::new().map_err(|_| OFFLINE.to_string());
        let done = net.as_ref().map_err(Clone::clone).and_then(|net| put_up(net, id, None, size).map(|_| ()));
        if done.is_ok() {
            after_change(&tx);
        }
        let up = done.is_ok();
        send(&tx, News::Changed(done));
        if let (true, Some(then), Ok(net)) = (up, then, &net)
            && let Err(e) = full_file(net, then, size)
        {
            // Asked for again when its time comes.
            log::debug(&e);
        }
    });
}

/// The screens whose theme picture is the other one by now, each with the one
/// to show. A screen the user gave anything else keeps that.
fn to_turn(slots: &[Slot], night: bool, folder: &Path) -> Vec<(String, &'static str)> {
    let turned = |s: &Slot| ours(&s.path, folder).and_then(|id| themed::turned(&id, night));
    slots.iter().filter_map(|s| Some((s.screen.clone(), turned(s)?))).collect()
}

/// Changes a theme's day picture for its night one, or back.
pub fn turn(tx: EventSender, night: bool, size: (u32, u32)) {
    net::spawn("wallpaper", move || {
        let _one = JOB.lock().unwrap_or_else(|e| e.into_inner());
        let slots = desk_now();
        let due = to_turn(&slots, night, &dir());
        let Some((_, first)) = due.first().cloned() else { return };
        let Ok(net) = Net::new() else { return };
        let done = if due.len() == slots.len() && due.iter().all(|(_, id)| *id == first) {
            put_up(&net, first, None, size).map(|_| ())
        } else {
            due.iter().try_for_each(|(screen, id)| put_up(&net, id, Some(screen), size).map(|_| ()))
        };
        // What failed is tried again with the next look at the clock.
        if let Err(e) = done {
            log::debug(&e);
        }
        after_change(&tx);
    });
}

/// Puts the section's picture of the day up if it hasn't been yet.
pub fn daily(tx: EventSender, section: Section, size: (u32, u32)) {
    net::spawn("wallpaper", move || {
        let _one = JOB.lock().unwrap_or_else(|e| e.into_inner());
        let done = put_up_todays(section, size).inspect_err(|e| log::debug(e));
        if done == Ok(true) {
            after_change(&tx);
        }
        send(&tx, News::Daily(done.map(|_| ())));
    });
}

fn put_up_todays(section: Section, size: (u32, u32)) -> Result<bool, String> {
    let net = Net::new().map_err(|_| OFFLINE)?;
    let listed = todays(section)?;
    let first = listed.pictures.first().ok_or(OFFLINE)?;
    if read_kept()?.daily == first.id {
        return Ok(false);
    }
    let kept = put_up(&net, &first.id, None, size)?;
    write_json("kept.json", &Kept { daily: first.id.clone(), ..kept }).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"E:\App\data\wallpapers";

    fn slot(path: &str) -> Slot {
        Slot { screen: "A".into(), path: path.into() }
    }

    #[test]
    fn our_pictures_on_the_desktop_are_recognised() {
        let folder = Path::new(FOLDER);
        let ours_path = r"e:\app\DATA\wallpapers\OHR.OldTown_EN-US123_1920x1080.jpg";
        assert_eq!(current(&[slot(ours_path)], folder), Pick::Picture("OHR.OldTown_EN-US123".into()));
        // The same file elsewhere, another of the folder's files, no picture.
        for other in [r"D:\OHR.OldTown_EN-US123_1920x1080.jpg", r"E:\App\data\wallpapers\yours-1-0.jpg", ""] {
            assert_eq!(current(&[slot(other)], folder), Pick::Yours, "{other}");
        }
        assert_eq!(current(&[], folder), Pick::Yours);
    }

    #[test]
    fn copies_keep_a_picture_extension() {
        assert_eq!(copy_ext(Path::new(r"C:\a\Holiday.PNG")), "png");
        assert_eq!(copy_ext(Path::new(r"C:\a\TranscodedWallpaper")), "jpg");
        assert_eq!(copy_ext(Path::new(r"C:\a\odd.jp g")), "jpg");
    }

    #[test]
    fn kept_state_reads_back_and_an_old_file_still_reads() {
        let k = Kept { yours: vec![("A".into(), "yours-1-0.jpg".into())], daily: "OHR.X_1".into() };
        assert_eq!(serde_json::from_str::<Kept>(&serde_json::to_string(&k).unwrap()).unwrap(), k);
        assert_eq!(serde_json::from_str::<Kept>("{}").unwrap(), Kept::default());
    }

    #[test]
    fn pictures_on_the_desktop_and_the_users_own_are_never_deleted() {
        let folder = Path::new(FOLDER);
        let shown = [slot(r"E:\App\data\wallpapers\wh-ly9qzq-jpg_1920x1080.jpg")];
        assert!(!can_go("wh-ly9qzq-jpg_1920x1080.jpg", &shown, &[], folder));
        assert!(can_go("OHR.Old_EN-US1_1920x1080.jpg", &shown, &[], folder));
        // Another virtual desktop still shows it.
        let elsewhere = [r"e:\app\data\wallpapers\OHR.Old_EN-US1_1920x1080.jpg".to_string()];
        assert!(!can_go("OHR.Old_EN-US1_1920x1080.jpg", &shown, &elsewhere, folder));
        for name in ["yours-1-0.jpg", "yours-1-0.png", "kept.json", "shown-calm.json", "holiday.jpg"] {
            assert!(!can_go(name, &shown, &[], folder), "{name}");
        }
    }

    #[test]
    fn day_and_night_change_only_where_a_themes_picture_is_up() {
        let folder = Path::new(FOLDER);
        let on = |screen: &str, path: &str| Slot { screen: screen.into(), path: path.into() };
        let slots = [on("A", r"E:\App\data\wallpapers\wm-london_1920x1080.jpg"), on("B", r"D:\own.jpg"), on("C", r"E:\App\data\wallpapers\wm-tokyo_1920x1080.jpg")];
        // Tokyo's is a night picture already, and B is the user's.
        assert_eq!(to_turn(&slots, true, folder), [("A".to_string(), "wm-london-night")]);
        assert_eq!(to_turn(&slots, false, folder), [("C".to_string(), "wm-tokyo-day")]);
        // The one of the other half of the day isn't fetched every day.
        let london = [slots[0].clone()];
        assert!(!can_go("wm-london-night_1920x1080.jpg", &london, &[], folder));
        assert!(can_go("wm-paris-night_1920x1080.jpg", &london, &[], folder));
    }

    #[test]
    fn nothing_is_deleted_while_windows_does_not_say_what_it_shows() {
        // What happened: "no picture" was taken for "this one isn't needed".
        for slots in [vec![], vec![slot("")], vec![slot(r"D:\a.jpg"), slot("")]] {
            assert!(!can_go("wh-ly9qzq-jpg_1920x1080.jpg", &slots, &[], Path::new(FOLDER)));
        }
    }

    #[test]
    fn an_empty_desktop_never_replaces_the_picture_kept() {
        let folder = Path::new(FOLDER);
        let kept = Kept { yours: vec![("A".into(), "yours-1-0.jpg".into())], daily: String::new() };
        assert!(!is_new_own(&slot(""), &kept, folder));
        // A plain-colour desktop is remembered when nothing was kept yet.
        assert!(is_new_own(&slot(""), &Kept::default(), folder));
        // The user put up another of their own since: that one is kept now.
        assert!(is_new_own(&slot(r"D:\new.jpg"), &kept, folder));
        for already in [r"E:\App\data\wallpapers\yours-1-0.jpg", r"E:\App\data\wallpapers\ps-7_1920x1080.jpg", r"D:\Old\data\wallpapers\ps-7_1920x1080.jpg"] {
            assert!(!is_new_own(&slot(already), &kept, folder), "{already}");
        }
    }

    #[test]
    fn each_screen_keeps_its_own_picture() {
        let folder = Path::new(FOLDER);
        let kept = Kept { yours: vec![("A".into(), "yours-1-0.jpg".into()), ("B".into(), "yours-1-1.jpg".into())], daily: "d".into() };
        // The other screen's copy stays when one gets a new picture.
        let next = with_own(&kept, "B", "yours-2-0.png".into());
        assert_eq!(next, Kept { yours: vec![("A".into(), "yours-1-0.jpg".into()), ("B".into(), "yours-2-0.png".into())], daily: "d".into() });
        // Going back: A its own, B gone, C (new) the first there is.
        let on = |screen: &str| Slot { screen: screen.into(), path: "x".into() };
        let back = own_slots(&next, &[on("A"), on("C")], folder);
        assert_eq!(back.iter().map(|s| s.screen.as_str()).collect::<Vec<_>>(), ["A", "C"]);
        assert!(back.iter().all(|s| s.path.ends_with("yours-1-0.jpg")));
    }

    #[test]
    fn screens_are_told_from_left_to_right_each_with_its_picture() {
        let folder = Path::new(FOLDER);
        let on = |screen: &str, path: &str| Slot { screen: screen.into(), path: path.into() };
        let slots = [on("A", r"E:\App\data\wallpapers\ps-7_1920x1080.jpg"), on("B", r"D:\own.jpg")];
        let at = |left| RectI { left, top: 0, right: left + 1920, bottom: 1080 };
        let all = shown(&slots, &[("A".into(), at(0)), ("B".into(), at(-1920))], folder);
        assert_eq!(all.iter().map(|s| (s.screen.as_str(), s.pick.clone())).collect::<Vec<_>>(), [("B", Pick::Yours), ("A", Pick::Picture("ps-7".into()))]);
    }

    #[test]
    fn going_back_touches_only_screens_that_show_one_of_ours() {
        let folder = Path::new(FOLDER);
        let on = |screen: &str, path: &str| Slot { screen: screen.into(), path: path.into() };
        let slots = [on("A", r"E:\App\data\wallpapers\ps-7_1920x1080.jpg"), on("B", r"D:\own.jpg"), on("C", r"E:\App\data\wallpapers\ps-8_1920x1080.jpg")];
        let names = |of: Vec<Slot>| of.into_iter().map(|s| s.screen).collect::<Vec<_>>();
        // B's own was never copied: taking another's for it would lose it.
        assert_eq!(names(to_restore(&slots, None, folder)), ["A", "C"]);
        assert_eq!(names(to_restore(&slots, Some("C"), folder)), ["C"]);
        assert!(to_restore(&slots, Some("B"), folder).is_empty() && meant(&slots, Some("gone")).is_empty());
    }

    #[test]
    fn a_change_counts_only_once_windows_shows_it() {
        // As measured: the old path for a while, then the new one.
        let asked = std::cell::Cell::new(0);
        let slow = || {
            asked.set(asked.get() + 1);
            vec![slot(if asked.get() < 4 { r"D:\old.jpg" } else { r"D:\NEW.jpg" })]
        };
        let new = Path::new(r"D:\new.jpg");
        assert!(settled(|s| all_show(s, new), slow, Duration::from_secs(5)));
        assert_eq!(asked.get(), 4);
        assert!(!settled(|s| all_show(s, new), || vec![slot("")], Duration::from_millis(60)));
        assert!(!all_show(&[], new));
    }

    /// `cargo test live_wallpapers -- --ignored --nocapture`: fetches every
    /// picture written down and makes its card. The desktop stays as it is.
    #[test]
    #[ignore]
    fn live_wallpapers() {
        let ids: Vec<String> = SECTIONS.iter().filter(|s| s.0 != Section::Mine).flat_map(|s| sources::all(s.0)).map(|p| p.id).collect();
        // Through `net::spawn`, as the app does it.
        let (done, all_done) = std::sync::mpsc::channel();
        for some in ids.chunks(ids.len().div_ceil(8)) {
            let (some, done) = (some.to_vec(), done.clone());
            net::spawn("cards", move || {
                let net = Net::new().unwrap();
                let bad = |id: &String| {
                    let file = std::env::temp_dir().join(format!("shore-{id}.jpg"));
                    let made = write_card(&net, id, &file).and_then(|_| decode_pixels(&std::fs::read(&file).unwrap(), THUMB.0).map_err(|e| e.to_string()));
                    let _ = std::fs::remove_file(&file);
                    match made {
                        Ok((w, h, _)) if (w, h) == THUMB => None,
                        Ok((w, h, _)) => Some(format!("{id}: {w}x{h}")),
                        Err(e) => Some(format!("{id}: {e}")),
                    }
                };
                done.send((some.len(), some.iter().filter_map(bad).collect::<Vec<_>>())).unwrap();
            });
        }
        drop(done);
        let (mut seen, mut bad) = (0, Vec::new());
        for (n, b) in all_done {
            seen += n;
            bad.extend(b);
        }
        assert_eq!(seen, ids.len());
        std::thread::sleep(Duration::from_millis(300));
        // Eight at a time is more than the app asks, and one or two of the
        // hundreds may be refused for it: only what fails again is gone.
        if !bad.is_empty() {
            println!("asked again: {bad:?}");
            std::thread::sleep(Duration::from_secs(5));
            let net = Net::new().unwrap();
            let again = std::env::temp_dir().join("shore-again.jpg");
            bad.retain(|b| write_card(&net, b.split(':').next().unwrap(), &again).is_err());
            let _ = std::fs::remove_file(&again);
        }
        println!("wallpapers: {} of {} came", ids.len() - bad.len(), ids.len());
        assert!(bad.is_empty(), "{bad:?}");
        // Once more when all those threads have ended, and again after that:
        // the app does this with every click, on a new thread each time.
        for _ in 0..3 {
            let (tx, rx) = std::sync::mpsc::channel();
            let id = ids[0].clone();
            net::spawn("full", move || {
                let full = std::env::temp_dir().join("shore-full.jpg");
                save_cut(&fetched(&Net::new().unwrap(), &id, 2560).unwrap(), (2560, 1440), &full).unwrap();
                let (w, h, _) = decode_pixels(&std::fs::read(&full).unwrap(), 10_000).unwrap();
                std::fs::remove_file(&full).unwrap();
                tx.send((w, h)).unwrap();
            });
            assert_eq!(rx.recv().unwrap(), (2560, 1440));
            std::thread::sleep(Duration::from_millis(300));
        }
        println!("full size: fine");
    }
}
