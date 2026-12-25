//! Shore's own Start: search, the user's apps, a city photo, recent
//! documents and the next meeting, on islets of glass above the dock.
//!
//! It opens from the dock's Start button; the Windows key still opens
//! Windows' Start. One window on the UI thread, made when it opens and gone
//! once it has faded. Its state is borrowed only while it works: what a click
//! starts runs after that, as it may pump messages.

mod view;

use std::cell::RefCell;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::sync::Once;

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, IDC_ARROW, LoadCursorW, PostMessageW, RegisterClassExW, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetTimer, SetWindowPos, WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_TIMER, WNDCLASSEXW,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, Result, w};

use crate::calendar::dates::Day;
use crate::calendar::{feeds, ics, remind};
use crate::config::{Config, Rgba, Theme};
use crate::controls::system;
use crate::events::{AppEvent, EventSender};
use crate::i18n::{Lang, current, tr, trf};
use crate::layout::{RectF, RectI};
use crate::log;
use crate::monitors::MonitorInfo;
use crate::panels::{PanelId, panel_order};
use crate::render::device::RenderDevice;
use crate::render::image::upload_pbgra;
use crate::render::island::IslandVisual;
use crate::search::index::Files;
use crate::search::shell::Shell;
use crate::search::{AppItem, Found, News as Search, Target, fold, rank_with, score, split_path};
use crate::taskbar::flyout::{FADE_MS, pop_origin};
use crate::taskbar::geometry::{Side, flyout_rect};
use crate::taskbar::pins;
use crate::ui::app_icons;
use crate::ui::field::Field;
use crate::ui::painter::{TextCache, corner, draw_on};
use crate::wallpaper::today;
use view::{App, Doc, Hit, List, Meeting, ROWS, SITES, Scene, Spot};

const CLASS: PCWSTR = w!("ShoreStart");
/// From the dock (DIP).
const GAP: f32 = 12.0;
/// The press that closed it is not one that opens it again (ms).
const REOPEN_MS: u64 = 300;
const TIMER_GONE: usize = 1;
/// How long the exchange rates are good for.
const RATES_MS: u64 = 3 * 60 * 60 * 1000;
const RATES_RETRY_MS: u64 = 20 * 1000;
const WM_MOUSELEAVE: u32 = 0x02A3;
const HOVER_ALPHA: u8 = 0x24;
const WHEEL_NOTCH: i32 = 120;
const WHEEL_ROWS: usize = 3;
/// The Search tab counts its questions from 0: answers never mix.
const FIRST_QUESTION: u64 = 1 << 40;
const NO_WINDOW: u32 = 0x0800_0000;

/// News from Start's own threads.
#[derive(Debug)]
pub enum News {
    Docs(Vec<Doc>),
}

/// What a click starts, run once the state is free again.
type Job = Box<dyn FnOnce()>;

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

struct State {
    dev: RenderDevice,
    theme: Theme,
    tx: EventSender,
    text: TextCache,
    /// The user's tiles, then the dock's pins, as the config names them.
    mine: Vec<(Option<String>, String)>,
    /// The island's tabs, to be found by name.
    tabs: Vec<PanelId>,
    /// The exchange rates are switched on, and when they were asked for.
    rates: bool,
    rates_asked: Option<u64>,
    shell: Option<Shell>,
    index: Option<Files>,
    asked: u64,
    /// Every app of this PC, in the order of the alphabet.
    all: Vec<AppItem>,
    files: Vec<String>,
    docs: Vec<Doc>,
    /// The city photo, and the day it is for.
    photo: Option<(Day, ID2D1Bitmap1)>,
    menu: Option<Menu>,
    closed_at: u64,
}

struct Menu {
    hwnd: HWND,
    visual: IslandVisual,
    scale: f32,
    origin: Vector2,
    field: Field,
    apps: Vec<App>,
    meeting: Option<Meeting>,
    /// Results, or all apps; None: the cards.
    list: Option<Vec<Found>>,
    top: usize,
    selected: usize,
    /// The web row was gone to on purpose: Enter may send the words there.
    web_meant: bool,
    spots: Vec<Spot>,
    hover: Option<Hit>,
    armed: Option<Hit>,
    focus: Option<Hit>,
    /// Fading out.
    closing: bool,
}

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

/// Takes over the config; called with the dock's.
pub fn sync(cfg: &Config, dev: &RenderDevice, tx: &EventSender) {
    let own = cfg.ai.apps.iter().filter(|a| crate::ai::opens(&a.target)).map(|a| (Some(a.name.clone()), a.target.clone()));
    let pins = cfg.taskbar.pinned.iter().flatten().map(|p| (None, p.clone()));
    let mine = once_each(own.chain(pins).collect());
    STATE.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return };
        let theme = cfg.active_theme().clone();
        let tabs = panel_order(&cfg.panels);
        match s.as_mut() {
            Some(s) => {
                (s.theme, s.mine, s.tabs, s.rates) = (theme, mine, tabs, cfg.widgets.rates);
            }
            None => {
                *s = Some(State {
                    dev: dev.clone(),
                    theme,
                    tx: tx.clone(),
                    text: TextCache::default(),
                    mine,
                    tabs,
                    rates: cfg.widgets.rates,
                    rates_asked: None,
                    shell: None,
                    index: None,
                    asked: FIRST_QUESTION,
                    all: Vec::new(),
                    files: Vec::new(),
                    docs: Vec::new(),
                    photo: None,
                    menu: None,
                    closed_at: 0,
                });
            }
        }
    });
}

pub fn shutdown() {
    let old = STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
    drop(old);
}

/// Opens it for the Start button at `button` (screen px), or closes it.
pub fn toggle(button: RectI, mon: &MonitorInfo, side: Side) {
    with(|s| {
        if s.menu.as_ref().is_some_and(|m| !m.closing) {
            s.close(true);
        } else if now_ms().saturating_sub(s.closed_at) >= REOPEN_MS {
            s.menu = None;
            if let Err(e) = s.open(button, mon, side) {
                log::debug(&format!("Start failed: {e}"));
            }
        }
    });
}

/// Whether it is open: the dock's labels would lie on it.
pub fn is_open() -> bool {
    STATE.with(|s| s.try_borrow().is_ok_and(|s| s.as_ref().and_then(|s| s.menu.as_ref()).is_some_and(|m| !m.closing)))
}

pub fn on_event(e: &AppEvent) {
    with(|s| {
        match e {
            AppEvent::Search(Search::Apps(list)) => {
                s.all = by_name(list.clone());
                s.name_apps();
                s.refresh_list();
            }
            AppEvent::Search(Search::Files { asked, paths }) if *asked == s.asked => {
                s.files = paths.clone().unwrap_or_default();
                s.refresh_list();
            }
            AppEvent::CityPhoto(b) => match upload_pbgra(&s.dev, b.w, b.h, &b.px) {
                Ok(b) => s.photo = Some((Day::today(), b)),
                Err(e) => log::debug(&format!("Start's photo failed: {e}")),
            },
            AppEvent::Start(News::Docs(d)) => s.docs = d.clone(),
            AppEvent::CalendarsChanged => s.find_meeting(),
            _ => return,
        }
        s.redraw();
    });
}

/// An app's picture has come.
pub fn redraw() {
    with(State::redraw);
}

fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}

/// The first of each target, as many as there is room for.
fn once_each(all: Vec<(Option<String>, String)>) -> Vec<(Option<String>, String)> {
    let mut out: Vec<(Option<String>, String)> = Vec::new();
    for a in all {
        if out.len() < view::MOST_APPS && !out.iter().any(|o| o.1.eq_ignore_ascii_case(&a.1)) {
            out.push(a);
        }
    }
    out
}

fn by_name(mut apps: Vec<AppItem>) -> Vec<AppItem> {
    apps.sort_by_cached_key(|a| (fold(&a.name), a.name.clone()));
    apps
}

/// What a pin is called: as Windows lists the app, else its file's name.
fn pin_name(entry: &str, all: &[AppItem]) -> String {
    const APPS_FOLDER: &str = "shell:AppsFolder\\";
    if let Some(id) = entry.get(..APPS_FOLDER.len()).filter(|h| h.eq_ignore_ascii_case(APPS_FOLDER)).map(|h| &entry[h.len()..]) {
        return all.iter().find(|a| a.id.eq_ignore_ascii_case(id)).map(|a| a.name.clone()).unwrap_or_default();
    }
    let file = split_path(entry).0;
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let mut letters = stem.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The meeting that is on, or the day's next one.
fn next_meeting(events: &[ics::Event], now: i64) -> Option<Meeting> {
    let e = events.iter().filter(|e| !e.all_day && e.end.max(e.start + 1) > now).min_by_key(|e| e.start)?;
    let at = e.start.rem_euclid(24 * 60);
    let away = e.start - now;
    let when = match away {
        ..=0 => tr("On now").to_string(),
        1..60 => trf("In {} min", &[&away]),
        _ => String::new(),
    };
    let dot = if when.is_empty() { "" } else { "  ·  " };
    Some(Meeting { title: e.title.to_string(), when: format!("{:02}:{:02}{dot}{when}", at / 60, at % 60), join: e.join.as_ref().map(|j| j.to_string()) })
}

/// A shortcut in Windows' list of recent things, if it is a document's.
fn doc_name(shortcut: &str) -> Option<&str> {
    let name = shortcut.get(..shortcut.len().checked_sub(4)?).filter(|_| shortcut.to_ascii_lowercase().ends_with(".lnk"))?;
    let (stem, kind) = name.rsplit_once('.')?;
    // Folders and pages are there too, without a kind.
    (!stem.is_empty() && (2..=5).contains(&kind.len()) && kind.chars().all(|c| c.is_ascii_alphanumeric()) && kind.chars().any(|c| c.is_ascii_alphabetic())).then_some(name)
}

/// Windows' own list of recent documents, the last first. Only names are
/// read; it is empty when the user has switched it off.
fn recent_docs(folder: &Path) -> Vec<Doc> {
    let Ok(all) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut found: Vec<(u64, String, String)> = all
        .flatten()
        .filter_map(|f| {
            let file = f.file_name().into_string().ok()?;
            let name = doc_name(&file)?.to_string();
            Some((f.metadata().ok()?.last_write_time(), name, f.path().to_str()?.to_string()))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().take(view::docs_shown(false)).filter_map(|(t, name, path)| Some(Doc { name, path, day: Day::of_file_time(t)? })).collect()
}

/// Shuts down or restarts as Windows' Start does: programs with unsaved
/// work are asked first.
fn end_session(how: &'static str) {
    let Some(exe) = system::system32("shutdown.exe") else { return };
    if let Err(e) = std::process::Command::new(exe).args([how, "/t", "0"]).creation_flags(NO_WINDOW).spawn() {
        log::debug(&format!("shutdown failed: {e}"));
    }
}

fn launch(target: String) {
    if crate::ai::opens(&target) {
        crate::ai::open_all(vec![target]);
    } else {
        system::let_come_forward();
        pins::launch(&target);
    }
}

impl State {
    fn open(&mut self, button: RectI, mon: &MonitorInfo, side: Side) -> Result<()> {
        register_class();
        app_icons::start(self.tx.clone());
        self.shell.get_or_insert_with(|| Shell::start(self.tx.clone())).apps();
        self.index.get_or_insert_with(|| Files::start(self.tx.clone()));
        let today = Day::today();
        if self.photo.as_ref().is_none_or(|(d, _)| *d != today) {
            today::look(self.tx.clone());
        }
        // For "100 dolar" in the search: only when the user has them on.
        // Soon again when none have come yet, as with Wi-Fi still off.
        let good_for = if crate::widgets::turkey::kept().is_some() { RATES_MS } else { RATES_RETRY_MS };
        if self.rates && self.rates_asked.is_none_or(|t| now_ms().saturating_sub(t) >= good_for) {
            self.rates_asked = Some(now_ms());
            crate::widgets::turkey::fetch_rates(self.tx.clone());
        }
        let tx = self.tx.clone();
        crate::net::spawn("recent documents", move || {
            if let Some(dir) = std::env::var_os("APPDATA") {
                tx.send(AppEvent::Start(News::Docs(recent_docs(&Path::new(&dir).join(r"Microsoft\Windows\Recent")))));
            }
        });

        let s = mon.scale;
        let (w, h) = ((view::W * s).round() as i32, (view::H * s).round() as i32);
        let r = place(button, mon.rect, (w, h), (GAP * s).round() as i32, side);
        let (ox, oy) = pop_origin(r, button);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
                CLASS,
                w!("Shore Start"),
                WS_POPUP,
                r.left,
                r.top,
                w,
                h,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?
        };
        let built = (|| {
            let on = BOOL(1);
            unsafe {
                let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, (&on as *const BOOL).cast(), size_of::<BOOL>() as u32);
            }
            let mut visual = IslandVisual::new(&self.dev, hwnd)?;
            visual.set_theme(&self.theme)?;
            visual.resize_content(&self.dev, w as f32, h as f32)?;
            visual.set_shape(Vector2 { x: w as f32, y: h as f32 }, Vector2 { x: 0.0, y: 0.0 }, 0.0, None, 0.0, false)?;
            Ok(visual)
        })();
        let visual = match built {
            Ok(v) => v,
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(e);
            }
        };
        self.menu = Some(Menu {
            hwnd,
            visual,
            scale: s,
            origin: Vector2 { x: ox, y: oy },
            field: Field::default(),
            apps: Vec::new(),
            meeting: None,
            list: None,
            top: 0,
            selected: 0,
            web_meant: false,
            spots: Vec::new(),
            hover: None,
            armed: None,
            focus: None,
            closing: false,
        });
        self.name_apps();
        self.find_meeting();
        self.redraw();
        if let Some(m) = &mut self.menu {
            m.visual.pop(m.origin, true)?;
            unsafe {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE);
            }
            m.field.focus(hwnd);
        }
        Ok(())
    }

    /// Fades it out. With `back`, the window in use before gets the keyboard
    /// again; else it goes to what opens.
    fn close(&mut self, back: bool) {
        let Some(m) = self.menu.as_mut().filter(|m| !m.closing) else { return };
        m.closing = true;
        if back {
            m.field.release();
        } else {
            m.field.let_go();
        }
        if let Err(e) = m.visual.pop(m.origin, false) {
            log::debug(&format!("Start's fade failed: {e}"));
        }
        unsafe {
            SetTimer(Some(m.hwnd), TIMER_GONE, FADE_MS, None);
        }
        // Answers still on their way are for a search that is over.
        self.asked += 1;
        self.files.clear();
        self.closed_at = now_ms();
    }

    fn name_apps(&mut self) {
        let Some(m) = &mut self.menu else { return };
        m.apps = self.mine.iter().map(|(name, target)| App { name: name.clone().unwrap_or_else(|| pin_name(target, &self.all)), target: target.clone() }).collect();
    }

    fn find_meeting(&mut self) {
        let Some(m) = &mut self.menu else { return };
        let events: Vec<ics::Event> = feeds::on(Day::today()).into_iter().map(|(_, e)| e).collect();
        m.meeting = next_meeting(&events, remind::now());
    }

    /// Other words were typed.
    fn look(&mut self) {
        let Some(m) = &mut self.menu else { return };
        self.asked += 1;
        if let Some(i) = &self.index {
            i.ask(self.asked, &m.field.text);
        }
        // Until the new files are there, the old ones that still fit stay.
        self.files.retain(|f| score(split_path(f).0, &m.field.text).is_some());
        (m.selected, m.top, m.web_meant) = (0, 0, false);
        if m.field.text.trim().is_empty() {
            m.list = None;
        } else {
            m.list = Some(Vec::new());
            self.refresh_list();
        }
    }

    fn refresh_list(&mut self) {
        let Some(m) = &mut self.menu else { return };
        let Some(old) = m.list.take() else { return };
        // The same one stays selected when better ones come in above it.
        let was = old.get(m.selected).filter(|_| m.selected > 0);
        let new = if m.field.text.trim().is_empty() {
            self.all.iter().map(|a| Found { name: a.name.clone(), detail: String::new(), target: Target::App(a.id.clone()) }).collect()
        } else {
            rank_with(&self.all, &self.tabs, &self.files, &m.field.text)
        };
        m.selected = was.and_then(|w| new.iter().position(|f| f == w)).unwrap_or(0);
        m.top = view::top_for(m.top, m.selected, new.len());
        m.list = Some(new);
    }

    fn redraw(&mut self) {
        let Some(m) = &mut self.menu else { return };
        let s = m.scale;
        let (rows, meets) = (m.list.as_ref().map(Vec::len), m.meeting.is_some());
        let px = |r: RectF| RectF { x: r.x * s, y: r.y * s, w: r.w * s, h: r.h * s };
        let glass = view::pieces(rows, meets).into_iter().map(|(r, radius)| (px(r), radius * s)).collect();
        if let Err(e) = m.visual.set_pieces(glass, Vector2 { x: (view::W * s).round(), y: (view::H * s).round() }) {
            log::debug(&format!("Start's glass failed: {e}"));
        }
        // The web row alone may only mean that the files haven't come yet.
        let ready = m.list.as_ref().and_then(|l| l.get(m.selected)).is_some_and(|f| m.web_meant || !matches!(f.target, Target::Web(_)));
        let scene = Scene {
            field: &m.field,
            apps: &m.apps,
            sites: current() == Lang::Tr,
            docs: &self.docs,
            meeting: m.meeting.as_ref(),
            photo: self.photo.as_ref().map(|(_, b)| b),
            today: Day::today(),
            list: m.list.as_ref().map(|rows| List { rows, top: m.top, selected: ready.then_some(m.selected) }),
            armed: m.armed,
            focus: m.focus,
        };
        let mut spots = Vec::new();
        if let Err(e) = draw_on(m.visual.content_surface(), &self.dev.dwrite, &self.text, &self.theme, s, |p| view::draw(p, &scene, &mut spots)) {
            log::debug(&format!("Start's drawing failed: {e}"));
        }
        m.spots = spots;
    }

    fn show_hover(&mut self) {
        let Some(m) = &mut self.menu else { return };
        // A row lights up by being the selected one.
        let spot = m.hover.filter(|h| !matches!(h, Hit::Row(_))).and_then(|h| m.spots.iter().find(|s| s.2 == h)).copied();
        let s = m.scale;
        let r = spot.map(|(r, _, _)| RectF { x: r.x * s, y: r.y * s, w: r.w * s, h: r.h * s });
        let c = Rgba(self.theme.text.0, self.theme.text.1, self.theme.text.2, HOVER_ALPHA);
        if let Err(e) = m.visual.set_highlight_now(r, spot.map_or(0.0, |(r, radius, _)| corner(r.w, r.h, radius)) * s, c) {
            log::debug(&format!("Start's highlight failed: {e}"));
        }
    }

    /// None: Windows does the usual. What it holds runs once the state is free.
    fn on_message(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<Option<Job>> {
        let m = self.menu.as_mut().filter(|m| m.hwnd == hwnd)?;
        if msg == WM_TIMER && wp.0 == TIMER_GONE {
            self.menu = None;
            return Some(None);
        }
        if m.closing {
            return (msg == WM_CLOSE).then_some(None);
        }
        let at = (f32::from(lp.0 as u16 as i16) / m.scale, f32::from((lp.0 >> 16) as u16 as i16) / m.scale);
        match msg {
            // The keyboard went elsewhere by itself.
            WM_CLOSE => self.close(false),
            WM_MOUSEMOVE => {
                track_leave(hwnd);
                self.hover(at);
            }
            WM_MOUSELEAVE => {
                m.hover = None;
                self.show_hover();
            }
            WM_LBUTTONUP => {
                let hit = m.spots.iter().find(|(r, _, _)| r.contains(at.0, at.1)).map(|s| s.2);
                let on_glass = view::pieces(m.list.as_ref().map(Vec::len), m.meeting.is_some()).iter().any(|(r, _)| r.contains(at.0, at.1));
                match hit {
                    Some(h) => return Some(self.press(h)),
                    None if on_glass => {}
                    // Between the islets is the desktop, to the eye.
                    None => self.close(true),
                }
            }
            WM_MOUSEWHEEL => self.wheel(i32::from((wp.0 >> 16) as u16 as i16)),
            WM_KEYDOWN => self.key(VIRTUAL_KEY(wp.0 as u16)),
            WM_CHAR => return Some(char::from_u32(wp.0 as u32).and_then(|c| self.typed(c))),
            _ => return None,
        }
        Some(None)
    }

    fn hover(&mut self, (x, y): (f32, f32)) {
        let Some(m) = &mut self.menu else { return };
        let hit = m.spots.iter().find(|(r, _, _)| r.contains(x, y)).map(|s| s.2);
        if hit == m.hover {
            return;
        }
        m.hover = hit;
        if let Some(Hit::Row(i)) = hit {
            (m.selected, m.web_meant) = (i, true);
            self.redraw();
        }
        self.show_hover();
    }

    fn wheel(&mut self, delta: i32) {
        let Some(m) = &mut self.menu else { return };
        let Some(rows) = m.list.as_ref().map(Vec::len) else { return };
        let by = (delta.unsigned_abs() as usize * WHEEL_ROWS).div_ceil(WHEEL_NOTCH as usize);
        m.top = if delta > 0 { m.top.saturating_sub(by) } else { m.top + by }.min(rows.saturating_sub(ROWS));
        m.selected = m.selected.clamp(m.top, (m.top + ROWS - 1).min(rows.saturating_sub(1)).max(m.top));
        self.redraw();
    }

    fn key(&mut self, key: VIRTUAL_KEY) {
        let Some(m) = &mut self.menu else { return };
        if let Some(rows) = m.list.as_ref().map(Vec::len) {
            let Some(to) = moved(m.selected, key, rows) else { return };
            (m.selected, m.web_meant) = (to, true);
            m.top = view::top_for(m.top, to, rows);
        } else {
            let back = match key {
                VK_TAB => unsafe { GetKeyState(i32::from(VK_SHIFT.0)) < 0 },
                VK_LEFT | VK_UP => true,
                VK_RIGHT | VK_DOWN => false,
                _ => return,
            };
            let order: Vec<Hit> = m.spots.iter().map(|s| s.2).collect();
            m.focus = stepped(&order, m.focus, back);
        }
        self.redraw();
    }

    fn typed(&mut self, c: char) -> Option<Job> {
        let m = self.menu.as_mut()?;
        match c {
            '\r' => {
                if m.list.is_none() {
                    return m.focus.and_then(|h| self.press(h));
                }
                let web = m.list.as_ref().and_then(|l| l.get(m.selected)).is_some_and(|f| matches!(f.target, Target::Web(_)));
                if web && !m.web_meant {
                    // A file's name is nobody else's business: once more.
                    m.web_meant = true;
                } else {
                    let i = m.selected;
                    return self.press(Hit::Row(i));
                }
            }
            '\u{1b}' if m.list.is_some() => {
                m.field.type_char(c);
                self.look();
            }
            '\u{1b}' if m.armed.is_some() => m.armed = None,
            '\u{1b}' => {
                self.close(true);
                return None;
            }
            _ => {
                let before = m.field.text.clone();
                m.field.type_char(c);
                (m.armed, m.focus) = (None, None);
                // Ctrl+A only marks the text: no new search.
                if m.field.text != before {
                    self.look();
                }
            }
        }
        self.redraw();
        None
    }

    fn press(&mut self, h: Hit) -> Option<Job> {
        let m = self.menu.as_mut()?;
        let sure = m.armed == Some(h);
        m.armed = None;
        let job: Job = match h {
            // These end what the user is doing: the first press asks.
            Hit::Restart | Hit::Off if !sure => {
                m.armed = Some(h);
                self.redraw();
                return None;
            }
            Hit::Restart => Box::new(|| end_session("/r")),
            Hit::Off => Box::new(|| end_session("/s")),
            Hit::Lock => Box::new(|| {
                if let Err(e) = unsafe { LockWorkStation() } {
                    log::debug(&format!("locking failed: {e}"));
                }
            }),
            Hit::All => {
                (m.list, m.selected, m.top, m.focus, m.hover) = (Some(Vec::new()), 0, 0, None, None);
                self.refresh_list();
                self.redraw();
                self.show_hover();
                return None;
            }
            Hit::App(i) => {
                let target = m.apps.get(i)?.target.clone();
                Box::new(move || launch(target))
            }
            Hit::Site(i) => {
                let url = SITES.get(i)?.1;
                Box::new(move || system::open(url))
            }
            Hit::Doc(i) => {
                let path = self.docs.get(i)?.path.clone();
                Box::new(move || launch(path))
            }
            Hit::Join => {
                let link = m.meeting.as_ref()?.join.clone()?;
                Box::new(move || system::open(&link))
            }
            Hit::Photo => {
                let tx = self.tx.clone();
                Box::new(move || tx.send(AppEvent::OpenTab(PanelId::Wallpapers)))
            }
            Hit::Row(i) => {
                let target = m.list.as_ref()?.get(i)?.target.clone();
                match target {
                    Target::Answer(a) => {
                        // The clipboard needs a window; the island's stays.
                        let hwnd = self.tx.hwnd();
                        Box::new(move || {
                            crate::search::panel::copy_answer(&a, hwnd);
                        })
                    }
                    Target::Tab(id) => {
                        let tx = self.tx.clone();
                        Box::new(move || tx.send(AppEvent::OpenTab(id)))
                    }
                    t => Box::new(move || {
                        crate::search::panel::open(&t);
                    }),
                }
            }
        };
        self.close(false);
        Some(job)
    }
}

/// Above the dock (or beside it), in the middle of the screen's edge.
fn place(button: RectI, screen: RectI, (w, h): (i32, i32), gap: i32, side: Side) -> RectI {
    let anchor = if side.is_vertical() {
        let y = (screen.top + screen.bottom + h) / 2;
        RectI { top: y, bottom: y, ..button }
    } else {
        let x = (screen.left + screen.right + w) / 2;
        RectI { left: x, right: x, ..button }
    };
    flyout_rect(anchor, w, h, screen, gap, side)
}

/// Where a key moves the selection in a list of `rows`.
fn moved(selected: usize, key: VIRTUAL_KEY, rows: usize) -> Option<usize> {
    let last = rows.checked_sub(1)?;
    Some(match key {
        VK_DOWN => (selected + 1).min(last),
        VK_UP => selected.saturating_sub(1),
        VK_NEXT => (selected + ROWS).min(last),
        VK_PRIOR => selected.saturating_sub(ROWS),
        _ => return None,
    })
}

/// The next part for the keyboard, round and round.
fn stepped(order: &[Hit], from: Option<Hit>, back: bool) -> Option<Hit> {
    let n = order.len();
    // The power buttons are drawn first, but the apps come first.
    let start = order.iter().position(|h| matches!(h, Hit::App(_))).unwrap_or(0);
    match from.and_then(|f| order.iter().position(|h| *h == f)) {
        None => order.get(start).copied(),
        Some(i) => Some(order[if back { i + n - 1 } else { i + 1 } % n]),
    }
}

fn track_leave(hwnd: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
    unsafe {
        let _ = TrackMouseEvent(&mut t);
    }
}

fn register_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let Ok(instance) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_ACTIVATE && (wp.0 & 0xFFFF) as u32 == WA_INACTIVE {
        // Posted: this may come while the state is in use.
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        return LRESULT(0);
    }
    if let Some(job) = with(|s| s.on_message(hwnd, msg, wp, lp)).flatten() {
        if let Some(job) = job {
            job();
        }
        return LRESULT(0);
    }
    // The state owns the window: never let Windows destroy it on its own.
    if msg == WM_CLOSE {
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, id: &str) -> AppItem {
        AppItem { name: name.into(), id: id.into() }
    }

    #[test]
    fn a_pin_is_called_what_windows_calls_the_app() {
        let all = [app("Hesap Makinesi", "Calc!App")];
        assert_eq!(pin_name("shell:AppsFolder\\calc!app", &all), "Hesap Makinesi");
        assert_eq!(pin_name("shell:AppsFolder\\Other!App", &all), "");
        assert_eq!(pin_name("C:\\Program Files\\Paint.NET\\paint.net.exe", &all), "Paint.net");
        assert_eq!(pin_name("C:\\x\\Word.lnk", &all), "Word");
    }

    #[test]
    fn an_app_both_among_the_tiles_and_on_the_dock_shows_once() {
        let two = vec![(Some("Word".into()), "C:\\w.lnk".to_string()), (None, "c:\\W.lnk".to_string()), (None, "C:\\x.lnk".to_string())];
        assert_eq!(once_each(two).len(), 2);
        let many = (0..30).map(|i| (None, format!("C:\\{i}.lnk"))).collect();
        assert_eq!(once_each(many).len(), view::MOST_APPS);
    }

    #[test]
    fn apps_are_listed_by_the_alphabet_whatever_their_letters() {
        let sorted = by_name(vec![app("Zoom", ""), app("Çizim", ""), app("word", ""), app("Ayarlar", ""), app("İşaret", ""), app("Harita", "")]);
        let names: Vec<&str> = sorted.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Ayarlar", "Çizim", "Harita", "İşaret", "word", "Zoom"]);
    }

    #[test]
    fn only_documents_count_as_recent_documents() {
        assert_eq!(doc_name("Bütçe 2027.xlsx.lnk"), Some("Bütçe 2027.xlsx"));
        for no in ["Belgeler.lnk", "ms-settingsdisplay.lnk", "v1.2.lnk", "rapor.docx", "lnk", ".lnk", "ş"] {
            assert_eq!(doc_name(no), None, "{no}");
        }
    }

    #[test]
    fn the_meeting_shown_is_the_one_on_or_the_next() {
        let e = |title: &str, start, end, all_day| ics::Event { title: title.into(), start, end, all_day, join: None };
        let day = 20_000 * 24 * 60;
        let events = [e("Bayram", day, day + 1440, true), e("Eski", day + 540, day + 570, false), e("Sıradaki", day + 630, day + 660, false)];
        let m = next_meeting(&events, day + 600).unwrap();
        assert_eq!(m.title, "Sıradaki");
        assert!(m.when.starts_with("10:30") && m.when.contains("30"));
        assert_eq!(next_meeting(&events, day + 100).unwrap().title, "Eski");
        assert_eq!(next_meeting(&events, day + 100).unwrap().when, "09:00", "hours away: the time says it");
        assert_eq!(next_meeting(&events, day + 700), None);
    }

    #[test]
    fn it_opens_in_the_middle_above_the_dock_and_stays_on_the_screen() {
        let screen = RectI { left: 0, top: 0, right: 1920, bottom: 1080 };
        let button = RectI { left: 700, top: 1012, right: 750, bottom: 1062 };
        assert_eq!(place(button, screen, (820, 508), 12, Side::Bottom), RectI { left: 550, top: 492, right: 1370, bottom: 1000 });
        let side = place(RectI { left: 18, top: 500, right: 68, bottom: 550 }, screen, (820, 508), 12, Side::Left);
        assert_eq!((side.left, side.top), (80, 286));
        let small = RectI { left: 0, top: 0, right: 1024, bottom: 500 };
        assert_eq!(place(RectI { left: 0, top: 440, right: 50, bottom: 490 }, small, (820, 508), 12, Side::Bottom).top, 0);
    }

    #[test]
    fn the_keyboard_goes_round_the_parts_from_the_first_app() {
        let order = [Hit::Lock, Hit::App(0), Hit::App(1)];
        assert_eq!(stepped(&order, None, false), Some(Hit::App(0)));
        assert_eq!(stepped(&order, Some(Hit::App(1)), false), Some(Hit::Lock));
        assert_eq!(stepped(&order, Some(Hit::Lock), true), Some(Hit::App(1)));
        assert_eq!(stepped(&[], None, false), None);
        assert_eq!((moved(0, VK_UP, 5), moved(4, VK_DOWN, 5), moved(0, VK_DOWN, 0)), (Some(0), Some(4), None));
    }

    /// A crash ends the test run. Run: cargo test live_start -- --ignored
    #[test]
    #[ignore = "shows Start on screen for a moment"]
    fn live_start_opens_searches_and_closes() {
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, IsWindow, MSG, PM_REMOVE, PeekMessageW, SendMessageW};
        let _queue = crate::ui_thread().unwrap();
        let dev = RenderDevice::new().unwrap();
        let (tx, rx) = EventSender::new(HWND::default());
        let pump = |ms| {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            let mut m = MSG::default();
            while std::time::Instant::now() < until {
                while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe {
                        DispatchMessageW(&m);
                    }
                }
                while let Ok(e) = rx.try_recv() {
                    on_event(&e);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        sync(&Config::default(), &dev, &tx);
        let mon = crate::monitors::enumerate().into_iter().next().unwrap();
        let button = RectI { left: mon.rect.left + 100, top: mon.rect.bottom - 60, right: mon.rect.left + 150, bottom: mon.rect.bottom - 10 };
        toggle(button, &mon, Side::Bottom);
        let hwnd = with(|s| s.menu.as_ref().map(|m| m.hwnd)).flatten().unwrap();
        let shows = |what: &str| {
            let (listing, spots, photo, apps) = with(|s| (s.menu.as_ref().unwrap().list.as_ref().map(Vec::len), s.menu.as_ref().unwrap().spots.len(), s.photo.is_some(), s.all.len())).unwrap();
            println!("{what}: list {listing:?}, {spots} parts, photo {photo}, {apps} apps");
            (listing, photo, apps)
        };
        // Not by waiting for the keyboard: a test may not get it.
        with(|s| s.menu.as_mut().unwrap().closing = false);
        pump(3000);
        if unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            let (_, photo, apps) = shows("open");
            assert!(photo && apps > 0);
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM('s' as usize)), Some(LPARAM(0))) };
            pump(1000);
            assert!(shows("typed").0.is_some_and(|n| n > 1));
            for _ in 0..2 {
                unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(0x1b)), Some(LPARAM(0))) };
            }
        } else {
            println!("another window took the keyboard at once");
        }
        pump(500);
        assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool(), "gone once it has faded");
        toggle(button, &mon, Side::Bottom);
        shutdown();
    }
}
