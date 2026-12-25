//! Configuration: types, defaults, parsing and live-reload holder.
//!
//! The config file is `<exe dir>\data\config.toml`. Every key is optional;
//! an empty file means "all defaults". Unknown keys are errors so typos are
//! reported instead of silently ignored.

pub mod accent;
pub mod watch;

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Deserializer};

use crate::wallpaper::sources::Section;
use crate::window::hotkeys::Hotkey;

/// An RGBA colour, written in the config as `"#RRGGBB"` or `"#RRGGBBAA"`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub fn parse(s: &str) -> Option<Rgba> {
        let hex = s.strip_prefix('#')?;
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        match hex.len() {
            6 => Some(Rgba(byte(0)?, byte(2)?, byte(4)?, 0xFF)),
            8 => Some(Rgba(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgba::parse(&s).ok_or_else(|| {
            serde::de::Error::custom(format!("invalid colour {s:?}, expected \"#RRGGBB\" or \"#RRGGBBAA\""))
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FollowMode {
    #[default]
    Follow,
    Primary,
    Fixed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Floating,
    /// Flush with the top edge, with curved shoulders (like a laptop notch).
    Hanging,
}

/// What the closed island shows while nothing is going on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Idle {
    /// A small pill with the time and the day.
    #[default]
    Clock,
    /// Only the thin line at the top edge.
    Line,
    /// The empty pill.
    Pill,
    /// Nothing at all, over maximised windows too: no part of the screen
    /// stays lit (OLED, #136). The pointer at the top still opens it.
    Hidden,
}

/// What the collapsed island does when a maximized window is under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Dodge {
    /// Shrink to a thin line at the top edge; grows back on hover.
    #[default]
    Slim,
    /// Stay as the normal pill.
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    #[default]
    Glass,
    Solid,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SortBy {
    #[default]
    Cpu,
    Memory,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub start_with_windows: bool,
    /// Look for new versions on GitHub.
    pub updates: bool,
    /// The tray (notification area) icon. Off: the commands it offers stay on
    /// the dock's right-click menu.
    pub show_tray_icon: bool,
    pub follow: FollowMode,
    pub fixed_monitor: Option<String>,
    /// The words' language: `system` (Windows' own), or `en`, `pt-BR`,
    /// `zh-CN`, `es`, `fr`, `de`, `hi`, `ja`, `ko`, `ru`, `vi`, `tr`. Anything else
    /// follows Windows too.
    pub language: String,
    /// Themes that don't choose an accent of their own use Windows' accent
    /// colour, and follow it when it changes. Off: the usual cyan.
    pub windows_accent: bool,
}

impl Default for General {
    fn default() -> Self {
        Self { start_with_windows: true, updates: true, show_tray_icon: true, follow: FollowMode::Follow, fixed_monitor: None, language: crate::i18n::SYSTEM.to_string(), windows_accent: false }
    }
}

/// Island geometry. All sizes are in DIPs (scaled by monitor DPI at runtime).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IslandCfg {
    pub shape: Shape,
    pub collapsed_w: f32,
    pub collapsed_h: f32,
    pub expanded_w: f32,
    pub expanded_h: f32,
    pub radius_collapsed: f32,
    pub radius_expanded: f32,
    /// Gap from the top edge; ignored when `shape = "hanging"`.
    pub top_offset: f32,
    pub collapse_delay_ms: u32,
    /// How long the pointer must rest on the closed island before it opens.
    pub hover_delay_ms: u32,
    pub hide_in_fullscreen: bool,
    pub dodge: Dodge,
    pub idle: Idle,
    pub slim_w: f32,
    pub slim_h: f32,
    /// The closed island in its theme's colour, solid: what is behind it
    /// doesn't show through (the music's colour still does).
    pub solid: bool,
    /// How solid the island and the dock are, in percent, whatever the theme
    /// says (#150). Not there: as the theme has it.
    pub opacity: Option<f32>,
    /// The closed island stays a thin line while music plays too.
    pub music_line: bool,
    /// While music plays, the closed island is wider and shows the song's
    /// title and artist between the cover and the bars (#47).
    pub music_title: bool,
    /// Windows keeps a strip at the top free for the island, so maximised
    /// and snapped windows stop below it (#28).
    pub reserve: bool,
    /// Size of the closed idle clock, in percent (`100..=150`) (#62).
    pub clock_size: f32,
}

/// Bounds for `[island] clock_size` (percent).
pub const CLOCK_SIZE_MIN: f32 = 100.0;
pub const CLOCK_SIZE_MAX: f32 = 150.0;

impl IslandCfg {
    /// Scale factor for the closed idle clock pill (`1.0..=1.5`).
    pub fn clock_scale(&self) -> f32 {
        self.clock_size.clamp(CLOCK_SIZE_MIN, CLOCK_SIZE_MAX) / 100.0
    }
}

impl Default for IslandCfg {
    fn default() -> Self {
        Self {
            shape: Shape::Floating,
            collapsed_w: 230.0,
            collapsed_h: 42.0,
            expanded_w: 760.0,
            expanded_h: 300.0,
            radius_collapsed: 10.0,
            radius_expanded: 16.0,
            top_offset: 12.0,
            collapse_delay_ms: 350,
            hover_delay_ms: 250,
            hide_in_fullscreen: true,
            dodge: Dodge::Slim,
            idle: Idle::Clock,
            slim_w: 120.0,
            slim_h: 6.0,
            solid: false,
            opacity: None,
            music_line: false,
            music_title: false,
            reserve: false,
            clock_size: CLOCK_SIZE_MIN,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub backdrop: Backdrop,
    pub tint: Rgba,
    pub text: Rgba,
    pub subtext: Rgba,
    pub accent: Rgba,
    /// Whose skyline it brings to the dock; none leaves the edge straight.
    pub city: Option<City>,
    /// The user chose how solid it is: used as it is, even without a blur.
    #[serde(skip)]
    pub chosen: bool,
}

const ACCENT: Rgba = Rgba(0x2B, 0xE4, 0xEA, 0xFF);
const WHITE: Rgba = Rgba(0xFF, 0xFF, 0xFF, 0xFF);
const WHITE_DIM: Rgba = Rgba(0xFF, 0xFF, 0xFF, 0x99);
const INK: Rgba = Rgba(0x1C, 0x1C, 0x1E, 0xFF);
const INK_DIM: Rgba = Rgba(0x1C, 0x1C, 0x1E, 0x99);

impl Default for Theme {
    /// A dark glass theme; user themes fill missing fields from this.
    fn default() -> Self {
        Self {
            backdrop: Backdrop::Glass,
            tint: Rgba(0x1C, 0x1C, 0x1E, 0x80),
            text: WHITE,
            subtext: WHITE_DIM,
            accent: ACCENT,
            city: None,
            chosen: false,
        }
    }
}

/// Whose skyline the dock carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum City {
    NewYork,
    London,
    Istanbul,
    Paris,
    Tokyo,
    HongKong,
    Seoul,
    Singapore,
    Moscow,
    Barcelona,
    /// No city: trees, snow and fireworks.
    NewYear,
}

impl City {
    pub const ALL: [City; 11] = [City::NewYork, City::London, City::Istanbul, City::Paris, City::Tokyo, City::HongKong, City::Seoul, City::Singapore, City::Moscow, City::Barcelona, City::NewYear];

    /// As the config writes it; its theme has the same name.
    pub fn name(self) -> &'static str {
        match self {
            City::NewYork => "new-york",
            City::London => "london",
            City::Istanbul => "istanbul",
            City::Paris => "paris",
            City::Tokyo => "tokyo",
            City::HongKong => "hong-kong",
            City::Seoul => "seoul",
            City::Singapore => "singapore",
            City::Moscow => "moscow",
            City::Barcelona => "barcelona",
            City::NewYear => "new-year",
        }
    }
}

/// Whose skyline the dock shows, whatever its colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Roofline {
    /// The one the theme brings, if any.
    #[default]
    Theme,
    Of(City),
}

impl Roofline {
    pub const THEME: &str = "theme";

    pub fn name(self) -> &'static str {
        match self {
            Roofline::Theme => Self::THEME,
            Roofline::Of(city) => city.name(),
        }
    }
}

impl<'de> Deserialize<'de> for Roofline {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        if name == Self::THEME {
            return Ok(Roofline::Theme);
        }
        let city = City::ALL.into_iter().find(|c| c.name() == name);
        city.map(Roofline::Of).ok_or_else(|| serde::de::Error::custom(format!("no skyline is called \"{name}\"")))
    }
}

/// Shore's own look: deep sea, foam and sand.
pub const SHORE_THEME: &str = "shore";

pub fn shore_theme() -> Theme {
    Theme {
        backdrop: Backdrop::Glass,
        // Almost solid: a hint of what is behind it.
        tint: Rgba(0x0C, 0x3D, 0x4D, 0xF0),
        text: Rgba(0xF8, 0xF2, 0xE4, 0xFF),
        subtext: Rgba(0xB9, 0xD2, 0xD3, 0xFF),
        accent: Rgba(0xF4, 0xD5, 0x96, 0xFF),
        city: Some(City::NewYork),
        chosen: false,
    }
}

/// The least of `[island] opacity`: below it words get hard to read.
pub const OPACITY_MIN: f32 = 20.0;

impl Theme {
    /// How solid it is, in percent.
    pub fn opacity(&self) -> f32 {
        (f32::from(self.tint.3) / 2.55).round()
    }

    /// The same colours, `percent` solid: all of it is one plain colour, less
    /// is glass, also for a theme that was plain.
    fn with_opacity(&self, percent: f32) -> Theme {
        let a = (percent.clamp(OPACITY_MIN, 100.0) * 2.55).round() as u8;
        let backdrop = if a == 0xFF { Backdrop::Solid } else { Backdrop::Glass };
        Theme { backdrop, tint: Rgba(self.tint.0, self.tint.1, self.tint.2, a), chosen: true, ..self.clone() }
    }
}

/// Every tab, in the usual order. This copy has no Notifications tab: the
/// owner took it out, and a config that still names it loses it on load.
pub const PANELS: [&str; 14] = [
    "music", "search", "ai", "calendar", "todo", "notes", "widgets", "wallpapers", "tools", "shelf", "taskmgr", "screentime", "clipboard", "controls",
];

/// Tabs taken out of this copy.
const GONE_PANELS: [&str; 1] = ["notifications"];

/// Which tabs there were when `panels` was written.
pub const PANELS_VERSION: u32 = 2;

/// Tabs that came later, and with which version.
const LATER_PANELS: [(&str, u32); 4] = [("notes", 1), ("shelf", 1), ("screentime", 1), ("todo", 2)];

/// `list` with the tab `name` after the one it usually comes after (or the
/// next one before that which is there).
pub fn with_panel(list: &[String], name: &str) -> Vec<String> {
    let mut out: Vec<String> = list.iter().filter(|p| p.as_str() != name).cloned().collect();
    let before = PANELS.iter().position(|p| *p == name).unwrap_or(PANELS.len());
    let at = PANELS[..before].iter().rev().find_map(|b| out.iter().position(|p| p == b)).map_or(0, |i| i + 1);
    out.insert(at, name.to_string());
    out
}

/// The theme whose colours come from the desktop's picture.
pub const WALLPAPER_THEME: &str = "wallpaper";

/// Those colours, once the picture has been looked at.
static FROM_WALLPAPER: Mutex<Option<Theme>> = Mutex::new(None);

/// Keeps them for every config read from now on; whether they are new.
pub fn set_wallpaper_theme(t: Theme) -> bool {
    let mut kept = FROM_WALLPAPER.lock().unwrap_or_else(|e| e.into_inner());
    let new = kept.as_ref() != Some(&t);
    *kept = Some(t);
    new
}

fn wallpaper_theme() -> Theme {
    FROM_WALLPAPER.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// In the order Settings shows them.
fn builtin_themes() -> [(&'static str, Theme); 23] {
    let solid = |tint| Theme { backdrop: Backdrop::Solid, tint, ..Theme::default() };
    // As solid as Shore's own, so the skyline stands out.
    let town = |city, (r, g, b), (ar, ag, ab)| Theme { tint: Rgba(r, g, b, 0xF0), accent: Rgba(ar, ag, ab, 0xFF), city: Some(city), ..Theme::default() };
    let glass = |(r, g, b), accent| Theme { tint: Rgba(r, g, b, 0xB8), accent, ..Theme::default() };
    [
        (SHORE_THEME, shore_theme()),
        (WALLPAPER_THEME, wallpaper_theme()),
        ("glass", Theme::default()),
        // Glass in greys only: no colour at all.
        ("mono", Theme { tint: Rgba(0x1C, 0x1C, 0x1E, 0xB8), accent: Rgba(0xE5, 0xE5, 0xEA, 0xFF), ..Theme::default() }),
        ("black", solid(Rgba(0x00, 0x00, 0x00, 0xFF))),
        ("graphite", solid(Rgba(0x2B, 0x2B, 0x2E, 0xFF))),
        (
            "light",
            Theme {
                backdrop: Backdrop::Glass,
                tint: Rgba(0xF2, 0xF2, 0xF7, 0xB3),
                text: INK,
                subtext: INK_DIM,
                accent: ACCENT,
                city: None,
                chosen: false,
            },
        ),
        ("ocean", glass((0x0B, 0x25, 0x3B), Rgba(0x66, 0xCC, 0xFF, 0xFF))),
        ("forest", glass((0x0F, 0x29, 0x1C), Rgba(0x83, 0xE3, 0xA2, 0xFF))),
        ("sunset", glass((0x35, 0x18, 0x14), Rgba(0xFF, 0xA5, 0x6E, 0xFF))),
        ("rose", glass((0x34, 0x13, 0x28), Rgba(0xFF, 0x98, 0xC8, 0xFF))),
        ("violet", glass((0x22, 0x18, 0x3A), Rgba(0xBE, 0xA6, 0xFF, 0xFF))),
        // Brownstone and taxis.
        ("new-york", town(City::NewYork, (0x35, 0x2B, 0x22), (0xFF, 0xC9, 0x3C))),
        // Fog and red buses.
        ("london", town(City::London, (0x26, 0x2F, 0x3B), (0xFF, 0x6B, 0x66))),
        // Cobalt and turquoise tiles.
        ("istanbul", town(City::Istanbul, (0x12, 0x30, 0x66), (0x5F, 0xE0, 0xD4))),
        // Dusk over the roofs, and powder.
        ("paris", town(City::Paris, (0x41, 0x34, 0x4A), (0xF9, 0xC4, 0xB4))),
        // Night and cherry blossom neon.
        ("tokyo", town(City::Tokyo, (0x21, 0x15, 0x3C), (0xFF, 0x8D, 0xC0))),
        // Jade and lanterns.
        ("hong-kong", town(City::HongKong, (0x06, 0x38, 0x2F), (0xFF, 0x8F, 0x6B))),
        // Palace red and its green beams.
        ("seoul", town(City::Seoul, (0x4A, 0x20, 0x1C), (0x93, 0xE3, 0xC6))),
        // Orchids and gardens.
        ("singapore", town(City::Singapore, (0x47, 0x17, 0x4A), (0xBD, 0xEB, 0x92))),
        // Malachite and gold domes.
        ("moscow", town(City::Moscow, (0x1E, 0x46, 0x20), (0xF4, 0xC9, 0x5D))),
        // Terracotta and the sea.
        ("barcelona", town(City::Barcelona, (0x6E, 0x3B, 0x12), (0x8F, 0xD6, 0xFF))),
        ("new-year", town(City::NewYear, (0x5B, 0x0F, 0x22), (0xFF, 0xD7, 0x7A))),
    ]
}

/// One of the themes that are about a city (or the New Year).
#[cfg(test)]
pub fn is_city_theme(name: &str, t: &Theme) -> bool {
    t.city.is_some() && name != SHORE_THEME
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PopupsCfg {
    pub volume: bool,
    pub mic: bool,
    pub caps_lock: bool,
    pub brightness: bool,
    pub bluetooth: bool,
    /// A Bluetooth device went away (#74). Off at first: devices leave on
    /// every sleep.
    pub bluetooth_gone: bool,
    pub notifications: bool,
    /// A Wi-Fi network joined or left (#74). Off at first: waking from sleep
    /// leaves and joins it again.
    pub wifi: bool,
    pub duration_ms: u32,
}

impl Default for PopupsCfg {
    fn default() -> Self {
        Self { volume: true, mic: true, caps_lock: true, brightness: true, bluetooth: true, bluetooth_gone: false, notifications: true, wifi: false, duration_ms: 1500 }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct MusicCfg {
    /// Synced lyrics from LRCLIB. The only network feature; off by default.
    pub lyrics: bool,
    /// The island takes on the music's colour while it plays.
    pub tint: bool,
    /// The player the island follows when several have music: its
    /// AppUserModelID as Windows' media controls give it; "" = the one
    /// playing (#27).
    pub player: String,
    /// The buttons under the record show only the app icons, no names.
    pub icons_only: bool,
    /// The time between the cover and the bars on the closed island (#57).
    pub clock: bool,
}

/// The Apps tab, once the AI tab (#27): which of the well-known assistants it shows, and the
/// user's own, apps on this PC or websites.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AiCfg {
    /// Built-in assistants left out, by their id (`crate::ai::Link::id`):
    /// all of them until the user switches some on.
    pub hidden: Vec<String>,
    /// Added ones, after the built-in ones.
    pub apps: Vec<AiApp>,
}

impl Default for AiCfg {
    fn default() -> Self {
        Self { hidden: crate::ai::LINKS.iter().map(|l| l.id.to_string()).collect(), apps: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct AiApp {
    pub name: String,
    /// What opens: `https://…`, `shell:AppsFolder\<id>`, or the path of a
    /// program, a document or a folder (a folder's ends in `\`).
    pub target: String,
    /// "Start work" opens it together with the others.
    pub work: bool,
}

/// Quick Controls' three brightness buttons, in percent.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ControlsCfg {
    pub day: f32,
    pub evening: f32,
    pub presentation: f32,
}

/// No button makes a screen so dark that the way back is hard to find.
pub const LEVEL_MIN: f32 = 10.0;

impl Default for ControlsCfg {
    fn default() -> Self {
        Self { day: 80.0, evening: 40.0, presentation: 100.0 }
    }
}

impl ControlsCfg {
    /// Day, evening and presentation, 0..=1.
    pub fn levels(&self) -> [f32; 3] {
        [self.day, self.evening, self.presentation].map(|v| v.clamp(LEVEL_MIN, 100.0) / 100.0)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CalendarCfg {
    /// A note on the island shortly before a followed calendar's events.
    pub notes: bool,
    /// Turkey's official holidays, on their days.
    pub holidays: bool,
}

impl Default for CalendarCfg {
    fn default() -> Self {
        Self { notes: true, holidays: true }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardCfg {
    pub enabled: bool,
    pub max_items: usize,
    /// Also keep copies from password managers (masked, encrypted on disk).
    pub capture_private: bool,
    /// Clicking a card also pastes it into the app you were typing in.
    pub paste_on_click: bool,
    /// Programs (file names) whose copies aren't kept (#22).
    pub skip_apps: Vec<String>,
}

impl Default for ClipboardCfg {
    fn default() -> Self {
        Self { enabled: true, max_items: 200, capture_private: !crate::store::STORE, paste_on_click: true, skip_apps: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsCfg {
    pub enabled: bool,
    pub muted_apps: Vec<String>,
    /// Pops up also for apps whose banners are off in Windows, so they
    /// show only on the island (#24).
    pub without_banners: bool,
}

impl Default for NotificationsCfg {
    fn default() -> Self {
        Self { enabled: true, muted_apps: Vec::new(), without_banners: false }
    }
}

/// Where a dock down a side starts its icons (its length is the same).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VerticalAlign {
    /// Centred along the side, as a floating dock is.
    #[default]
    Centre,
    /// From the top: new apps are added below the last one.
    Top,
}

/// Which monitors get a taskbar (or its tray icons).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarMonitors {
    #[default]
    All,
    Primary,
}

/// Which screen edge the taskbar sits on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarEdge {
    /// The same edge as Windows' own taskbar.
    #[default]
    Auto,
    Bottom,
    Top,
    Left,
    Right,
}

/// When the dock tucks itself into its edge. (It always makes way for a
/// fullscreen app.)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarHide {
    /// Never: maximised windows stop beside it.
    Off,
    /// While a window is maximised, or snapped under the dock.
    #[default]
    Maximized,
    /// Always, until the pointer calls it.
    Always,
}

/// What a click on the dock's battery opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BatteryOpens {
    /// The island's quick controls.
    #[default]
    Island,
    /// Windows' own quick settings.
    Windows,
}

/// How long the dock is (#21).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarWidth {
    /// As long as what is on it.
    #[default]
    Fit,
    /// The screen's whole edge, flat, like Windows' taskbar.
    Full,
    /// Full while a window on its screen is maximised; fitted otherwise.
    Maximized,
}

/// When the dock has a quick settings button (#33).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum QuickButton {
    /// In the battery's place, on PCs without one.
    #[default]
    Auto,
    Always,
    Never,
}

impl QuickButton {
    pub fn shows(self, has_battery: bool) -> bool {
        match self {
            QuickButton::Auto => !has_battery,
            QuickButton::Always => true,
            QuickButton::Never => false,
        }
    }
}

/// The Start button's colours (#21).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum StartLogo {
    /// In the accent colour, like the rest of PixelPerch.
    #[default]
    Accent,
    /// Windows' own blue.
    Windows,
}

/// How fast the dock moves: its springs, fades and growing icons.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarSpeed {
    Calm,
    #[default]
    Normal,
    Quick,
}

impl BarSpeed {
    /// How long its animations take next to the usual ones.
    pub fn pace(self) -> f32 {
        match self {
            BarSpeed::Calm => 1.5,
            BarSpeed::Normal => 1.0,
            BarSpeed::Quick => 0.6,
        }
    }
}

/// Which running apps each screen's dock shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarApps {
    #[default]
    All,
    /// Only those with a window on that screen (and the pinned ones).
    Screen,
}

/// How the dock meets its screen edge.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BarShape {
    /// Hangs flush from the edge with curved shoulders, like the island's notch.
    #[default]
    Notch,
    /// A rounded pill floating `gap` away from the edge.
    Island,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskbarCfg {
    /// Replace Windows' taskbar with ours (hides Windows' while on).
    pub enabled: bool,
    /// Draw our bars over Windows' taskbar without hiding it or taking over
    /// its jobs: for checking the look only.
    pub preview: bool,
    pub monitors: BarMonitors,
    pub shape: BarShape,
    pub edge: BarEdge,
    /// Off: the dock stays, and maximised windows stop beside it.
    pub autohide: bool,
    /// With `autohide` off: maximised windows fill the screen, and the dock
    /// floats over them.
    pub under: bool,
    /// When it hides, with `autohide` on.
    pub hide: BarHide,
    pub apps: BarApps,
    /// Which screens show the tray icons and "^" button (#112).
    pub tray: BarMonitors,
    /// Unread notifications counted on the app icons.
    pub badges: bool,
    /// Icons grow under the pointer.
    pub zoom: bool,
    /// How fast it moves.
    pub speed: BarSpeed,
    /// On a dock down a side: start its icons at the top or centre them.
    pub vertical_align: VerticalAlign,
    /// A thin strip at the end that shows the desktop.
    pub desktop: bool,
    /// The short line on that strip; it lights up under the pointer either way.
    pub desktop_line: bool,
    /// A search button after Start; Start itself searches too.
    pub search: bool,
    /// The microphone's button; a click opens its settings.
    pub mic: bool,
    /// The network's button; a click shows its speed.
    pub network: bool,
    /// The network's speed always shows beside its icon, not only on a click.
    pub net_speed: bool,
    /// The speaker's button; a click opens the volume, the wheel turns it (#37).
    pub sound: bool,
    /// The quick settings button; a click does what the battery's does.
    pub quick: QuickButton,
    /// What a click on the battery opens.
    pub battery: BatteryOpens,
    /// The keyboard language, when there is more than one (#21).
    pub language: bool,
    /// The Start button's colours.
    pub start_logo: StartLogo,
    /// The Start button on the dock; off, the Windows key still opens Start (#40).
    pub start: bool,
    /// A skyline along its top, while it floats at the bottom. Off is the
    /// classic dock, with a straight edge.
    pub skyline: bool,
    /// Whose, with `skyline` on.
    pub roofline: Roofline,
    /// Fitted to its contents, or the screen's whole width (#21).
    pub width: BarWidth,
    /// The time and date on the dock; the closed notch then leaves them out.
    pub clock: bool,
    /// The mouse wheel over the dock turns the volume.
    pub wheel_volume: bool,
    /// The Start button opens Shore's own Start, not Windows'.
    pub own_start: bool,
    /// Dock thickness in DIPs (32..=72): its height, or its width on a side edge.
    pub height: f32,
    /// Gap between the dock and the screen edge in DIPs (0..=24).
    pub gap: f32,
    /// The app icons' size in percent (100..=150).
    pub icons: f32,
    /// Pinned apps: paths or `shell:AppsFolder\<id>`. Absent until imported
    /// once from Windows' own pins.
    pub pinned: Option<Vec<String>>,
    /// Windows' own pins as the dock last saw them, so only pins made there
    /// since are added to the dock (#30).
    pub windows_pins: Option<Vec<String>>,
    /// The tray icons on the dock in the order they were dragged into (#34).
    pub tray_order: Vec<String>,
}

impl Default for TaskbarCfg {
    fn default() -> Self {
        Self {
            enabled: true,
            preview: false,
            monitors: BarMonitors::All,
            shape: BarShape::Island,
            edge: BarEdge::Auto,
            autohide: true,
            under: false,
            hide: BarHide::Maximized,
            apps: BarApps::All,
            tray: BarMonitors::Primary,
            badges: true,
            zoom: true,
            speed: BarSpeed::Normal,
            vertical_align: VerticalAlign::Centre,
            desktop: false,
            desktop_line: true,
            search: false,
            mic: true,
            network: true,
            net_speed: false,
            sound: true,
            quick: QuickButton::Auto,
            battery: BatteryOpens::Island,
            language: true,
            start_logo: StartLogo::Accent,
            start: true,
            skyline: true,
            roofline: Roofline::Theme,
            width: BarWidth::Fit,
            clock: true,
            wheel_volume: false,
            own_start: true,
            height: 50.0,
            gap: 18.0,
            icons: 120.0,
            pinned: None,
            windows_pins: None,
            tray_order: Vec::new(),
        }
    }
}

impl TaskbarCfg {
    /// Whether maximised windows stop beside the dock: it stays, and isn't
    /// floated over them.
    pub fn keeps_room(&self) -> bool {
        self.hiding() == BarHide::Off && !self.under
    }

    /// Whether a screen's dock shows the time for all to see: not one that
    /// always hides.
    pub fn shows_clock_on(&self, primary: bool) -> bool {
        self.clock && self.hiding() != BarHide::Always && (primary || self.monitors == BarMonitors::All)
    }

    pub fn hiding(&self) -> BarHide {
        if self.autohide { self.hide } else { BarHide::Off }
    }

    pub fn height_dip(&self) -> f32 {
        self.height.clamp(32.0, 72.0)
    }

    /// How much larger than usual the app icons are drawn (1..=1.5).
    pub fn icon_scale(&self) -> f32 {
        self.icons.clamp(100.0, 150.0) / 100.0
    }

    /// The space between the dock and its edge: none for a notch.
    pub fn gap_dip(&self) -> f32 {
        match self.shape {
            BarShape::Notch => 0.0,
            BarShape::Island => self.gap.clamp(0.0, 24.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskMgrCfg {
    pub rows: usize,
    pub sort: SortBy,
}

impl Default for TaskMgrCfg {
    fn default() -> Self {
        Self { rows: 8, sort: SortBy::Cpu }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TempUnit {
    /// As they do where the weather is.
    #[default]
    Auto,
    Celsius,
    Fahrenheit,
}

impl TempUnit {
    pub fn name(self) -> &'static str {
        match self {
            TempUnit::Auto => "auto",
            TempUnit::Celsius => "celsius",
            TempUnit::Fahrenheit => "fahrenheit",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct WidgetsCfg {
    /// The town whose weather to show; none is asked for while empty.
    pub place: String,
    pub units: TempUnit,
    /// The Turkish central bank's rates, asked for as the tab or Start opens.
    pub rates: bool,
    /// Prayer times for the weather's province, worked out here.
    pub prayers: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct WallpapersCfg {
    /// Put a new picture on the desktop every day by itself.
    pub daily: bool,
    /// The section of the Wallpapers tab it comes from.
    pub from: Section,
    /// The user's own pictures, for "My folder"; empty: `data\my-wallpapers`.
    pub folder: String,
    /// A theme's picture on the desktop changes for its night one and back.
    pub day_night: bool,
}

impl WallpapersCfg {
    /// Whether the desktop follows day and night; the picture of the day
    /// would be in its way.
    pub fn turns(&self) -> bool {
        self.day_night && !self.daily
    }

    /// Where a new picture comes from every day, if that is on.
    pub fn section(&self) -> Option<Section> {
        self.daily.then_some(self.from)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreviewCfg {
    /// Space on a file in Explorer shows what is in it.
    pub enabled: bool,
}

impl Default for PreviewCfg {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SearchCfg {
    /// Opens the Search tab from any app.
    pub key: Hotkey,
}

impl Default for SearchCfg {
    fn default() -> Self {
        Self { key: Hotkey::parse("alt+space").unwrap_or_default() }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenshotsCfg {
    /// Takes one from any app.
    pub key: Hotkey,
    /// Each one goes on the clipboard too, ready to paste.
    pub copy: bool,
}

impl Default for ScreenshotsCfg {
    fn default() -> Self {
        Self { key: Hotkey::parse("ctrl+printscreen").unwrap_or_default(), copy: true }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    pub island: IslandCfg,
    pub theme: String,
    pub themes: BTreeMap<String, Theme>,
    pub panels: Vec<String>,
    /// `PANELS_VERSION` when `panels` was written: tabs that came later are
    /// added to it, those left out on purpose aren't.
    pub panels_version: u32,
    pub popups: PopupsCfg,
    pub music: MusicCfg,
    pub calendar: CalendarCfg,
    pub clipboard: ClipboardCfg,
    pub notifications: NotificationsCfg,
    pub taskmgr: TaskMgrCfg,
    pub taskbar: TaskbarCfg,
    pub widgets: WidgetsCfg,
    pub wallpapers: WallpapersCfg,
    pub search: SearchCfg,
    pub preview: PreviewCfg,
    pub screenshots: ScreenshotsCfg,
    pub ai: AiCfg,
    pub controls: ControlsCfg,
}

impl Default for Config {
    fn default() -> Self {
        let mut c = Self {
            general: General::default(),
            island: IslandCfg::default(),
            theme: SHORE_THEME.into(),
            themes: BTreeMap::new(),
            panels: PANELS.map(String::from).to_vec(),
            panels_version: 0,
            popups: PopupsCfg::default(),
            music: MusicCfg::default(),
            calendar: CalendarCfg::default(),
            clipboard: ClipboardCfg::default(),
            notifications: NotificationsCfg::default(),
            taskmgr: TaskMgrCfg::default(),
            taskbar: TaskbarCfg::default(),
            widgets: WidgetsCfg::default(),
            wallpapers: WallpapersCfg::default(),
            search: SearchCfg::default(),
            preview: PreviewCfg::default(),
            screenshots: ScreenshotsCfg::default(),
            ai: AiCfg::default(),
            controls: ControlsCfg::default(),
        };
        c.add_builtin_themes();
        c
    }
}

impl Config {
    /// Adds built-in themes that the user hasn't overridden.
    fn add_builtin_themes(&mut self) {
        for (name, theme) in builtin_themes() {
            self.themes.entry(name.to_string()).or_insert(theme);
        }
    }

    /// Every theme's name: the built-in ones, then the user's own.
    pub fn theme_names(&self) -> Vec<&str> {
        let built_in = builtin_themes().map(|(n, _)| n);
        let own = self.themes.keys().map(String::as_str).filter(|n| !built_in.contains(n));
        built_in.into_iter().chain(own).collect()
    }

    /// Adds the tabs that are newer than the user's list of them.
    fn add_later_panels(&mut self) {
        self.panels.retain(|p| !GONE_PANELS.iter().any(|g| p.eq_ignore_ascii_case(g)));
        if self.panels.is_empty() {
            return;
        }
        for (name, since) in LATER_PANELS {
            if since > self.panels_version && !self.panels.iter().any(|p| p.eq_ignore_ascii_case(name)) {
                self.panels = with_panel(&self.panels, name);
            }
        }
    }

    /// The selected theme, or `glass` when the name is unknown.
    pub fn active_theme(&self) -> &Theme {
        self.themes
            .get(&self.theme)
            .or_else(|| self.themes.get("glass"))
            // `add_builtin_themes` always inserts "glass", so this cannot fail.
            .expect("built-in glass theme is always present")
    }

    /// Whose skyline the dock is to show; none is the classic, straight edge.
    pub fn skyline(&self) -> Option<City> {
        match self.taskbar.roofline {
            _ if !self.taskbar.skyline => None,
            Roofline::Theme => self.active_theme().city,
            Roofline::Of(city) => Some(city),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConfigError {
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(l) => write!(f, "config.toml line {l}: {}", self.message),
            None => write!(f, "config.toml: {}", self.message),
        }
    }
}

/// Parses config text. Missing keys take defaults; built-in themes are always present.
pub fn parse(text: &str) -> Result<Config, ConfigError> {
    let mut cfg: Config = toml::from_str(text).map_err(|e| ConfigError {
        line: e.span().map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1),
        message: e.message().to_string(),
    })?;
    cfg.add_builtin_themes();
    accent::apply(&mut cfg, text);
    if let Some(percent) = cfg.island.opacity {
        cfg.themes = cfg.themes.iter().map(|(name, t)| (name.clone(), t.with_opacity(percent))).collect();
    }
    cfg.add_later_panels();
    Ok(cfg)
}

/// `<dir of current exe>\data`, created if missing. Never under %APPDATA%,
/// except for the copy from the Store, which has its own folder there.
pub fn data_dir() -> PathBuf {
    // Windows made that one; after an uninstall it must not come back.
    if let Some(dir) = crate::store::folder() {
        return dir;
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("data")));
    let dir = beside.unwrap_or_else(|| PathBuf::from("data"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

/// Holds the live config; a failed reload keeps the last good one.
pub struct ConfigHolder {
    pub current: Config,
}

impl ConfigHolder {
    pub fn reload(&mut self, text: &str) -> Result<(), ConfigError> {
        self.current = parse(text)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_opacity_goes_for_every_theme_and_keeps_its_colours() {
        let plain = parse("theme = \"black\"").unwrap();
        assert_eq!((plain.active_theme().opacity(), plain.active_theme().chosen), (100.0, false));
        let c = parse("theme = \"black\"\n[island]\nopacity = 60").unwrap();
        // A plain theme becomes see-through; its colour stays.
        assert_eq!((c.active_theme().backdrop, c.active_theme().tint), (Backdrop::Glass, Rgba(0, 0, 0, 153)));
        assert!(c.themes.values().all(|t| t.opacity() == 60.0 && t.chosen));
        // All of it: one plain colour, with nothing to blur behind it.
        assert_eq!(parse("[island]\nopacity = 100").unwrap().active_theme().backdrop, Backdrop::Solid);
        // Never so little that the words can't be read.
        assert_eq!(parse("[island]\nopacity = 0").unwrap().active_theme().opacity(), OPACITY_MIN);
    }

    #[test]
    fn the_dock_is_on_by_default_on_all_monitors_and_not_imported() {
        let t = Config::default().taskbar;
        assert!(t.enabled && !t.preview && t.clock);
        assert_eq!((t.monitors, t.edge, t.height, t.pinned.clone()), (BarMonitors::All, BarEdge::Auto, 50.0, None));
    }

    #[test]
    fn every_city_has_a_theme_whose_words_and_accent_stand_out() {
        let light = |c: Rgba| {
            let of = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * of(c.0) + 0.7152 * of(c.1) + 0.0722 * of(c.2)
        };
        let c = Config::default();
        let towns: Vec<(&String, &Theme)> = c.themes.iter().filter(|(n, t)| is_city_theme(n, t)).collect();
        assert_eq!(towns.len(), City::ALL.len());
        assert!(City::ALL.iter().all(|city| towns.iter().any(|(name, t)| t.city == Some(*city) && *name == city.name())));
        for (name, t) in towns {
            assert!((light(t.text) + 0.05) / (light(t.tint) + 0.05) >= 7.0, "{name}: words");
            assert!((light(t.accent) + 0.05) / (light(t.tint) + 0.05) >= 4.5, "{name}: accent");
        }
        assert_eq!(parse("[themes.mine]\ncity=\"hong-kong\"").unwrap().themes["mine"].city, Some(City::HongKong));
    }

    #[test]
    fn a_skyline_goes_with_any_colours() {
        let of = |text: &str| parse(text).unwrap().skyline();
        assert_eq!(of(""), Some(City::NewYork), "Shore's own look");
        assert_eq!((of("theme = \"tokyo\""), of("theme = \"ocean\"")), (Some(City::Tokyo), None), "the theme's, unless chosen");
        for city in City::ALL {
            let c = parse(&format!("theme = \"ocean\"\n[taskbar]\nroofline = \"{}\"", city.name())).unwrap();
            assert_eq!((c.skyline(), c.active_theme().accent), (Some(city), Rgba(0x66, 0xCC, 0xFF, 0xFF)));
        }
        // The classic edge, also with a city's colours or a city still named.
        assert_eq!(of("theme = \"tokyo\"\n[taskbar]\nskyline = false\nroofline = \"paris\""), None);
        assert!(parse("[taskbar]\nroofline = \"atlantis\"").is_err());
    }

    #[test]
    fn the_dock_has_a_skyline_and_no_search_button_until_chosen() {
        let t = TaskbarCfg::default();
        assert!(t.skyline && !t.search && t.start);
    }

    #[test]
    fn a_dock_that_always_hides_or_is_on_another_screen_shows_no_time() {
        let t = |text: &str| parse(&format!("[taskbar]\n{text}\n")).unwrap().taskbar;
        assert!(t("").shows_clock_on(true) && t("").shows_clock_on(false));
        assert!(!t("clock = false").shows_clock_on(true) && !t("hide = \"always\"").shows_clock_on(true));
        assert!(t("monitors = \"primary\"").shows_clock_on(true) && !t("monitors = \"primary\"").shows_clock_on(false));
    }

    #[test]
    fn the_gap_defaults_to_18_and_is_clamped() {
        let island = TaskbarCfg::default();
        assert_eq!(island.gap_dip(), 18.0);
        assert_eq!(TaskbarCfg { gap: 99.0, ..island }.gap_dip(), 24.0);
    }

    #[test]
    fn the_dock_floats_by_default_and_hangs_flush_as_a_notch() {
        assert_eq!(TaskbarCfg::default().shape, BarShape::Island);
        let t = parse("[taskbar]\nshape = \"notch\"\n").unwrap().taskbar;
        assert_eq!((t.shape, t.gap_dip()), (BarShape::Notch, 0.0));
    }

    #[test]
    fn the_dock_hides_over_maximised_windows_by_default() {
        assert_eq!(TaskbarCfg::default().hiding(), BarHide::Maximized);
        let hiding = |text: &str| parse(text).unwrap().taskbar.hiding();
        assert_eq!(hiding("[taskbar]\nhide = \"always\"\n"), BarHide::Always);
        assert_eq!(hiding("[taskbar]\nautohide = false\nhide = \"always\"\n"), BarHide::Off);
    }

    #[test]
    fn edge_parses_and_defaults_to_auto() {
        assert_eq!(TaskbarCfg::default().edge, BarEdge::Auto);
        assert_eq!(parse("[taskbar]\nedge = \"left\"\n").unwrap().taskbar.edge, BarEdge::Left);
    }

    #[test]
    fn the_dock_fits_its_apps_until_chosen_otherwise() {
        assert_eq!(TaskbarCfg::default().width, BarWidth::Fit);
        for (text, w) in [("fit", BarWidth::Fit), ("full", BarWidth::Full), ("maximized", BarWidth::Maximized)] {
            assert_eq!(parse(&format!("[taskbar]\nwidth = \"{text}\"\n")).unwrap().taskbar.width, w);
        }
    }

    #[test]
    fn the_keyboard_language_shows_and_start_keeps_the_accent_until_chosen() {
        let t = TaskbarCfg::default();
        assert!(t.language);
        assert_eq!(t.start_logo, StartLogo::Accent);
        let c = parse("[taskbar]\nlanguage = false\nstart_logo = \"windows\"\n").unwrap();
        assert!(!c.taskbar.language);
        assert_eq!(c.taskbar.start_logo, StartLogo::Windows);
    }

    #[test]
    fn wifi_popups_are_off_until_chosen() {
        // Waking from sleep drops and finds the network again: two popups.
        assert!(!PopupsCfg::default().wifi);
        assert!(PopupsCfg::default().bluetooth);
        // A device going away is new (#74): asked for, not given to everyone.
        assert!(!PopupsCfg::default().bluetooth_gone);
    }

    #[test]
    fn the_clock_beside_the_music_is_off_until_chosen() {
        assert!(!MusicCfg::default().clock);
        assert!(parse("[music]
clock = true
").unwrap().music.clock);
    }

    #[test]
    fn the_music_colour_on_the_island_is_off_until_chosen() {
        assert!(!MusicCfg::default().tint);
        assert!(parse("[music]
tint = true
").unwrap().music.tint);
    }

    #[test]
    fn the_docks_speed_and_show_desktop_are_read() {
        let d = TaskbarCfg::default();
        assert_eq!((d.speed, d.desktop), (BarSpeed::Normal, false));
        let c = parse("[taskbar]
speed = \"calm\"
desktop = true
").unwrap();
        assert_eq!((c.taskbar.speed, c.taskbar.desktop), (BarSpeed::Calm, true));
        assert_eq!(parse("[taskbar]
speed = \"quick\"
").unwrap().taskbar.speed, BarSpeed::Quick);
        assert!(BarSpeed::Calm.pace() > BarSpeed::Normal.pace() && BarSpeed::Normal.pace() > BarSpeed::Quick.pace());
        assert_eq!(BarSpeed::Normal.pace(), 1.0);
    }

    #[test]
    fn the_quick_settings_button_takes_the_place_of_a_missing_battery_unless_told() {
        let t = parse("").unwrap().taskbar;
        assert_eq!(t.quick, QuickButton::Auto);
        assert_eq!((QuickButton::Auto.shows(true), QuickButton::Auto.shows(false)), (false, true));
        assert_eq!((QuickButton::Always.shows(true), QuickButton::Never.shows(false)), (true, false));
        let always = parse("[taskbar]\nquick = \"always\"\n").unwrap().taskbar;
        assert_eq!(always.quick, QuickButton::Always);
    }

    #[test]
    fn taskbar_section_parses() {
        let c = parse("[taskbar]\nenabled = true\nmonitors = \"primary\"\ngap = 4\nheight = 100\npinned = ['C:\\x.exe']\n").unwrap();
        assert!(c.taskbar.enabled);
        assert_eq!((c.taskbar.monitors, c.taskbar.gap), (BarMonitors::Primary, 4.0));
        assert_eq!(c.taskbar.height_dip(), 72.0);
        assert_eq!(c.taskbar.pinned, Some(vec!["C:\\x.exe".to_string()]));
    }

    #[test]
    fn the_new_dock_and_island_options_default_to_todays_look() {
        let d = parse("").unwrap();
        assert!(d.taskbar.desktop_line, "Show desktop keeps its line");
        assert!(!d.taskbar.under, "maximised windows stop beside a dock that stays");
        assert!(!d.taskbar.wheel_volume, "the wheel over the dock does nothing");
        assert!(!d.island.music_line, "music shows on the closed island");
        let c = parse("[taskbar]\ndesktop_line = false\nunder = true\nwheel_volume = true\n[island]\nmusic_line = true").unwrap();
        assert!(!c.taskbar.desktop_line && c.taskbar.under && c.taskbar.wheel_volume && c.island.music_line);
    }

    #[test]
    fn only_a_dock_that_stays_and_is_not_floated_over_keeps_room() {
        let room = |toml: &str| parse(toml).unwrap().taskbar.keeps_room();
        assert!(!room(""), "auto-hide gives windows the whole screen");
        assert!(room("[taskbar]\nautohide = false"));
        assert!(!room("[taskbar]\nautohide = false\nunder = true"));
    }

    #[test]
    fn the_battery_opens_the_island_unless_windows_is_chosen() {
        assert_eq!(parse("").unwrap().taskbar.battery, BatteryOpens::Island);
        assert_eq!(parse("[taskbar]\nbattery = \"windows\"").unwrap().taskbar.battery, BatteryOpens::Windows);
    }

    #[test]
    fn the_tray_icon_shows_until_it_is_turned_off() {
        assert!(parse("").unwrap().general.show_tray_icon);
        assert!(!parse("[general]\nshow_tray_icon = false\n").unwrap().general.show_tray_icon);
    }

    #[test]
    fn taskbar_vertical_align_defaults_to_centre_and_parses_top() {
        assert_eq!(parse("").unwrap().taskbar.vertical_align, VerticalAlign::Centre);
        assert_eq!(parse("[taskbar]\nvertical_align = \"top\"\n").unwrap().taskbar.vertical_align, VerticalAlign::Top);
    }

    #[test]
    fn taskbar_tray_defaults_to_primary_and_parses_all() {
        assert_eq!(parse("").unwrap().taskbar.tray, BarMonitors::Primary);
        assert_eq!(parse("[taskbar]\ntray = \"all\"\n").unwrap().taskbar.tray, BarMonitors::All);
        assert_eq!(parse("[taskbar]\ntray = \"primary\"\n").unwrap().taskbar.tray, BarMonitors::Primary);
    }

    #[test]
    fn the_language_follows_windows_unless_chosen() {
        assert_eq!(parse("").unwrap().general.language, "system");
        assert_eq!(parse("[general]\nlanguage = \"pt-BR\"").unwrap().general.language, "pt-BR");
        // A language we don't have isn't an error: it follows Windows.
        let odd = parse("[general]\nlanguage = \"tlh\"").expect("unknown language still loads");
        assert_eq!(crate::i18n::resolve(&odd.general.language, "ja-JP"), crate::i18n::Lang::Ja);
        assert!(parse("[general]\nlanguage = 3").is_err());
    }

    #[test]
    fn empty_text_gives_defaults() {
        let c = parse("").unwrap();
        assert_eq!(c.panels, PANELS);
        assert_eq!(c.theme, "shore");
        assert!(!c.music.lyrics);
        assert_eq!(c.clipboard.max_items, 200);
        assert_eq!(c.island.collapsed_w, 230.0);
        assert_eq!(c.island.shape, Shape::Floating);
    }

    #[test]
    fn new_tabs_join_an_older_list_once() {
        let panels = |text: &str| parse(text).unwrap().panels;
        assert_eq!(panels("panels = [\"controls\", \"calendar\", \"clipboard\"]"), ["controls", "calendar", "todo", "notes", "shelf", "screentime", "clipboard"]);
        assert_eq!(panels("panels = [\"music\", \"tools\"]"), ["music", "todo", "notes", "tools", "shelf", "screentime"]);
        assert_eq!(panels("panels = [\"music\", \"tools\"]\npanels_version = 1"), ["music", "todo", "tools"]);
        assert_eq!(panels("panels = [\"music\", \"tools\"]\npanels_version = 2"), ["music", "tools"]);
    }

    #[test]
    fn the_notifications_tab_is_gone_even_from_an_older_list() {
        let panels = |text: &str| parse(text).unwrap().panels;
        assert_eq!(panels("panels = [\"music\", \"Notifications\", \"tools\"]\npanels_version = 2"), ["music", "tools"]);
        assert!(!PANELS.contains(&"notifications"));
        assert!(!parse("").unwrap().panels.iter().any(|p| p == "notifications"));
    }

    #[test]
    fn user_theme_overrides_builtin_and_builtins_remain() {
        let c = parse("[themes.black]\nbackdrop=\"solid\"\ntint=\"#101010\"").unwrap();
        assert_eq!(c.themes["black"].tint, Rgba(0x10, 0x10, 0x10, 0xFF));
        assert!(c.themes.contains_key("glass"));
    }

    #[test]
    fn themes_are_listed_built_in_ones_first() {
        let c = parse("[themes.aqua]\ntint=\"#101010\"").unwrap();
        let names = c.theme_names();
        assert_eq!((names[0], names[1], *names.last().unwrap()), ("shore", "wallpaper", "aqua"));
        assert_eq!(names.len(), c.themes.len());
        assert_eq!(parse("theme = \"ocean\"").unwrap().active_theme().accent, Rgba(0x66, 0xCC, 0xFF, 0xFF));
    }

    #[test]
    fn unknown_key_is_error_with_line() {
        let e = parse("theme = \"glass\"\ntheem = \"x\"").unwrap_err();
        assert_eq!(e.line, Some(2));
    }

    #[test]
    fn bad_color_is_error() {
        assert!(parse("[themes.x]\ntint=\"blue\"").is_err());
    }

    #[test]
    fn reload_keeps_last_good_on_error() {
        let mut h = ConfigHolder { current: parse("theme=\"black\"").unwrap() };
        assert!(h.reload("theme = ").is_err());
        assert_eq!(h.current.theme, "black");
    }

    #[test]
    fn island_defaults_include_hover_dwell_and_slim_dodge() {
        let i = parse("").unwrap().island;
        assert_eq!(i.hover_delay_ms, 250);
        assert_eq!(i.dodge, Dodge::Slim);
        assert_eq!((i.slim_w, i.slim_h), (120.0, 6.0));
        assert_eq!(parse("[island]
dodge = \"off\"").unwrap().island.dodge, Dodge::Off);
    }

    #[test]
    fn parse_accepts_utf8_bom_from_editors() {
        assert_eq!(parse("\u{FEFF}theme = \"black\"").unwrap().theme, "black");
    }

    #[test]
    fn unknown_theme_name_falls_back_to_glass() {
        let c = parse("theme=\"nope\"").unwrap();
        assert_eq!(c.active_theme().backdrop, Backdrop::Glass);
    }

    #[test]
    fn clock_size_defaults_to_100_and_clamps_to_100_150() {
        let def = parse("").unwrap().island;
        assert_eq!(def.clock_size, 100.0);
        assert_eq!(def.clock_scale(), 1.0);
        assert_eq!(parse("[island]\nclock_size = 135").unwrap().island.clock_scale(), 1.35);
        assert_eq!(parse("[island]\nclock_size = 50").unwrap().island.clock_scale(), 1.0);
        assert_eq!(parse("[island]\nclock_size = 250").unwrap().island.clock_scale(), 1.5);
    }
}
