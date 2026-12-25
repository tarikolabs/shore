# Shore: notes for coding agents and contributors

Shore began on 2026-12-23 as a copy of Ada (`tarikokutan-debug/ada`), itself made
from PixelPerch. Below, "PixelPerch" and "the owner's releases" mean that
project; "This personal copy" says what is different here.

A Dynamic-Island-style notch and a taskbar replacement ("the dock") for
Windows 11. One Rust program of about 3 MB, no framework, no web view. The
[README](README.md) says what it does for people; this file says how it works
and what to watch out for. Keep it true: when you change something described
here, change it here too.

## Commands

```powershell
cargo test --quiet                      # all tests; about half a minute
cargo build --release                   # 1 to 4 minutes (LTO)
powershell -ExecutionPolicy Bypass -File scripts\install.ps1    # build, then install to .\app and start
python scripts\pictures.py              # draws docs\pictures again (needs Pillow)
python scripts\shore-pictures.py <folder>   # docs\shore, the README's pictures (drawn in English, `NP_LANG=en`), from a build's shots.zip
python scripts\film.py                  # the README's film, link.png and dist\film.mp4 (needs ffmpeg too)
```

- Rust 2024, `windows` crate 0.101, MSVC toolchain. `.cargo/config.toml` links
  the C runtime statically, so no redistributable is needed.
- `#[ignore]`d tests touch the real PC (they read windows, start Office or
  LibreOffice, play with the tray). Read one before running it. Those called
  `picture_...` only draw pictures and are safe.
- `app\`, `.tmp\`, `dist\` and `target\` are not in git. `app\` is an
  installed copy, **with its user's settings and history in `app\data`**.

## How it is put together

**One UI thread, one `App`** (`src/app.rs`). It owns the config, graphics,
panels and tray icon, and reacts to window messages. Everything slow runs on a
thread from `net::spawn` (COM ready, multithreaded) and answers with an
`AppEvent` through `EventSender` (`src/events.rs`). Never block the UI thread.

**Drawing.** The glass, sizes and springs are Windows.UI.Composition visuals
(`src/render/island.rs`), animated by Windows itself: the app does no work per
frame. Content is drawn with Direct2D and DirectWrite through `Painter`
(`src/ui/painter.rs`), in DIPs, only when something changed. While drawing,
panels push `HitRegion`s; clicks are matched against those.

**Panels.** Each tab implements `Panel` (`src/panels/mod.rs`): `draw`,
`on_open`, `on_close`, `on_action`, `on_event`, and more with defaults
(`on_press` and `on_press_move` for selecting text, `on_hover` for what the
wheel is over, `holds_open` while it has the keyboard). A tab costs nothing
while closed: what it needs starts in `on_open` and stops in `on_close`. Two
work from the start: reminders are waited for (only while there are any), and
screen time is counted. Both end when their tab is switched off (`Drop`).

To add a tab: a variant in `PanelId` (names, title, glyph), a line in
`make_panel` (`app.rs`), its `Action` variant (`ui/hit.rs`), its place in
`PANELS` (`config/mod.rs`), a `picture_` test, and the README. People who have a
`panels` list of their own don't get a new tab from `PANELS`: add it to
`LATER_PANELS` and raise `PANELS_VERSION`, and it is added to their list once.
Settings lists every tab by itself.

What a tab keeps goes through `kept.rs`: a JSON file written whole or not at
all, and put aside as `.bad` when it can't be read. Text is typed into a
`Field` (one line) or a `TextBox` (several, with selection and undo).

**Config.** `data\config.toml` next to the exe. Every key is optional, unknown
keys are reported, and edits take effect at once (`config/watch.rs`). The
Settings window only changes single keys in the text (`settings/edit.rs`), so
comments and order stay.

| Folder | What is in it |
|---|---|
| `app.rs`, `layout.rs`, `presence.rs`, `monitors.rs` | the island: sizes, when it hides, goes slim or opens, which screen |
| `window/` | the overlay window, tray icon, hotkeys, keyboard hooks, watching other windows |
| `render/`, `ui/` | compositor visuals, devices, pictures; painter, tabs, text field, logos |
| `music/`, `search/`, `ai/`, `calendar/` (with reminders), `todo/`, `notes/`, `widgets/`, `wallpaper/`, `tools/`, `shelf/`, `taskmgr/`, `screentime/`, `clipboard/`, `notifications/`, `controls/` | one per tab |
| `popups/` | volume, brightness, Caps Lock and so on, and keeping Windows' own popups away |
| `preview/` | Space on a file in Explorer |
| `taskbar/` | the dock |
| `start/` | Shore's own Start |
| `settings/` | the Settings window |
| `setup/`, `update/` | installing, package identity, removing; updates |
| `kept.rs`, `net.rs`, `log.rs`, `support.rs`, `autostart.rs` | small files in `data\`, web requests, debug output (never to disk), "this PC doesn't have that", starting with Windows |

Every file starts with a `//!` comment saying what it is for. Read that first.

## This personal copy

Branch `main` differs from PixelPerch's releases:

- **It is called Shore**, an app of its own beside Ada: its own exe
  (`shore.exe`, `Shore.exe` in the zip), window classes, mutex, Run entry and
  `data`. Only `setup/identity.rs`, `update/` and `store.rs` keep PixelPerch's
  names, as signed files name them. The icon is `res/shore.ico` and
  `res/shore.svg`, both written by `scripts/shore-icon.py`. The version is in
  `Cargo.toml`, `Cargo.lock` and, by hand, `res/app.rc`. The licence and the
  first author's name stay.
- **Not beside Ada or PixelPerch** (`OTHERS_CLASS` in `main.rs`): both would
  take the taskbar's place, so Shore says so and ends. They don't look for Shore.
- **The look** (the themes are in `config/mod.rs`, the first drafts in git history): islets that float
  clear of the screen's edges, deep sea `#0C3D4D`, sand `#F4D596`, foam
  `#F8F2E4`. The open island has its named sections in an islet below it
  (`ui/nav.rs`: Today, Apps, Tools, Clipboard, Controls, All). One window may
  hold several pieces of glass: `IslandVisual::set_pieces` cuts them, with the
  desktop seen (but not clicked) between them.
- **The dock is two islets and on by default** (`taskbar/layout.rs`): Start with
  the apps, and the tray with the clock. The search button is off
  (`[taskbar] search`): Start searches.
- **A city's skyline** (`taskbar/skyline.rs`, New York's; `taskbar/cities.rs`, the
  others; `[taskbar] skyline`, on) is the dock's roofline: our own points per
  building, cut into the glass by `IslandVisual::set_outlines`. `Config::skyline`
  says which: the theme's (`Theme::city`; only Shore's and the cities' have one), any
  city whatever the theme (`[taskbar] roofline`), or none with `skyline` off, the
  classic straight dock. Settings, Appearance offers them above the themes; keep
  skyline and colours apart. What can't be cut from the
  glass (cables, wheels, snow, fireworks) is a `Detail`, drawn over it. Only
  while islets float at the bottom (`sky_of`). The buttons keep to the body
  below it; `part_on_screen` includes the sky, so what opens from a button
  opens above the roofs.
- **City themes** (`builtin_themes`): ten cities and the New Year (trees, snow
  and fireworks, nothing religious), after the older themes. `wallpaper/themed.rs`
  names each one's two photos, one by day and one by night. Settings asks at the
  foot of the page after a click on the theme: both, one, or neither. Only a yes
  fetches them (Wikimedia Commons, free licences, the makers named) and puts one
  up through `wallpaper::choose_theirs`, which keeps the user's own.
  A yes ends "Daily". The desktop is never changed by a theme alone.
- **Day and night** (`[wallpapers] day_night`; `wallpaper/daylight.rs`): after
  "Day and night", a timer (`TIMER_SKY` in `app.rs`) swaps a theme's photo for the
  other one at sunrise and sunset in the weather's place if that is in Turkey, else
  at 7 and 19. A screen that shows anything else is left alone, and choosing a
  picture by hand ends it.
- **One clock** (`presence::one_clock`): while the dock shows the time, the
  closed island is its thin line; a running timer or a dock without a clock
  brings the island's back.
- **Soft corners, no pills** (`painter::corner`): every `round_rect` is held to
  10 DIP and less on low shapes, whatever its panel asks for; switches and dots
  stay round. `Painter::glass` draws exactly what it is told.
- **Start is Shore's own** (`start/`; `[taskbar] own_start`, on): `view.rs` draws
  and is pure, `mod.rs` is the window. The dock's Start
  button opens it, its search field ready to type in; the
  Windows key always opens Windows' own, and a right click keeps Win+X. The
  owner decided so: "our own Start" declined below was PixelPerch's decision.
  Its state is borrowed only while it works; what a click starts runs after
  that. Restart and shut down need a second click.
- **For people in Turkey**: official holidays and their eves
  (`calendar/holidays.rs`; religious days are a table by year, so it must be
  extended), links to official sites in Start (only in Turkish), IBAN, tax and
  identity numbers checked in ready texts (`clipboard/numbers.rs`, offline),
  search that takes "isik" for "Işık" (`search::fold`), and exchange rates and
  prayer times (`widgets/turkey.rs`), which start off. The rates come from the
  central bank; the times are worked out here and tested within two minutes.
- **A city photo every day** (`wallpaper/today.rs`) in Today and in Start, from
  those already here: it fetches nothing.
- **Every screen has a brightness** (`controls/dim.rs`): one that neither WMI
  nor DDC/CI reaches is dimmed by a black, click-through window. After the
  last one the chip offers all of them together (`Screen::All`).
- **Day, evening, presentation** (`[controls]`): three buttons beside the
  battery in Quick Controls put one level on every screen.
- **Wallpapers, My folder** (`wallpaper/mine.rs`): pictures from
  `wallpapers.folder` (or `data\my-wallpapers`), else Windows' own. Needs no
  network. What failed online is shown with Windows' code.
- **Wallpapers from GitHub** (`wallpaper/github.txt`): PixelPerch's services
  don't open on every network. The list names chosen pictures of two collections, each at
  one commit, sorted into sections by eye; what isn't fit for an office or too
  small was left out, so look at a picture before adding it. GitHub has no
  small ones: a card takes the whole picture, hence a window of 24 that moves
  by 3 a day. `cargo test live_wallpapers -- --ignored` fetches them all.
  City comes first and holds real photos only; drawn or rendered cities go in
  Drawings. The owner cares most for these: never drop any.
- **No Notifications tab** (`GONE_PANELS` in `config/mod.rs`): the owner took
  it out; the code stays, but no panel is made, so neither notification pop-ups
  nor the dock's notification badges come.
- **Built-in wallpapers** (`wallpaper/own/`, `BUILT_IN` in `sources.rs`): two
  photos of New York in the program (`in-…` ids), first in their section every
  day. Their makers and licences are in `own/CREDITS.txt`, which goes into the zip
  as `PHOTOS.txt`. Add only pictures whose licence allows it, few, under 3 MB each.
- **The AI tab is the Apps tab**: the config still calls it `ai`. The built-in
  assistants start hidden, and Settings offers every app on the PC. Tiles may
  also be folders (their path ends in `\`) and documents of a few kinds, never
  scripts. "Start work" opens all marked `work = true`.
- **Ready texts** (`clipboard/ready.rs`): the last tab of the clipboard. A click
  copies one; they are sealed in `data\texts.json` and stay out of the history.
- **A wallpaper per screen** (`wallpaper/`): the button over the cards says which
  screen a click is for. A screen's own picture is copied before that screen
  changes, and going back leaves alone the screens that show the user's own.
  Choosing for one screen ends "Daily", which changes them all.
- **Text from the screen** (`tools/ocr.rs`): Windows' own recognition, offline;
  the picture isn't kept, and what it says is never logged.
- **Join a meeting** (`calendar/join.rs`): the link comes from somebody else's
  invitation, so only https links to the listed meeting pages are taken. Shown
  on the event, in the note before it and once more as it starts.
- **No updates** (`PERSONAL` in `update/mod.rs`): the address and the key in
  `update/` are PixelPerch's, whose release would undo this. Never switch it on
  without an address and a key of Shore's own.
- Only Turkish has the new words; other languages show them in English.
- **Settings follow a new copy** (`setup/carry.rs`): started from a folder never
  used before, Shore copies `data` from the copy that ran, or else the one in
  the Run entry. It never overwrites and takes `config.toml` last.
  `data\version.txt` marks a folder as used; a source without it (up to Shore 10)
  leaves its `theme` behind, as those versions had no colours of Shore's own.
- **Search answers questions** (`search/convert.rs`, pure): numbers as Turks write
  them, percentages, VAT (20 % unless typed), units, and dollars and euros from the
  rates kept in `widgets/turkey.rs`, which Start asks for only when they are
  switched on. Turkish words for Windows' pages are in `pages::in_turkish`, and
  phrases are compared through `fold`. `Target::Tab` opens a tab of the island.
- **Settings wears the theme's colour** (`ground` in `settings/window.rs`), as dark
  as white words need; grey themes keep Windows' Mica.
- `.github/workflows/personal-build.yml` tests it and makes the portable zip, on
  `main` and on `work`; only `main` is released. `look.yml` starts a build on a real
  desktop beside an old copy and puts screenshots into its log
  (`gh workflow run look.yml -f run=<id of a build>`; without it, the newest release).

## The dock

`src/taskbar/`. A thread-local `Host` on the UI thread owns a `Bar` per screen.

- **Speed** (`[taskbar] speed`): `IslandVisual::set_pace` scales its springs
  and fades; the bars get it from the config, popups from the thread-local
  `taskbar::pace()`, the zoom from `Lens::step(pace)`.

- **One copy at a time** (`main.rs`): the same file started again shows the
  running one; a copy from another file ends it and takes its place, so an old
  copy that starts with Windows can't stand in for a new one. Settings shows
  the release number (`SHORE_BUILD`, set by the workflow).
- **Hiding Windows' taskbar** (`explorer.rs`): it is set to auto-hide and its
  windows are hidden. What it was before goes into `data\taskbar-hidden.txt`
  *first*, so every way out can restore it: quitting, the next start, and the
  watchdog (`--watchdog <pid>`, a second copy of the exe that waits for the
  first to end). Never change this order. Explorer shows its bar again whenever
  it likes, so a hook (`Keeper`) hides it at once; it must end before `restore`.
- **Calling a tucked dock** (`tuck.rs`, `hide.rs`): its window is then a strip of
  2 px, at the bottom along the whole edge. The time runs from the first touch,
  never from the last move.
- **Space for maximised windows** (`workarea.rs`): set without announcing it.
  Explorer puts its own value back whenever it hears of a change, and the two
  would argue for ever.
- **Right-clicking the dock** (`buttons.rs`, `dock_lines`) also offers
  Settings, Pause notch, Restart and Quit, so the tray icon can be hidden
  (`general.show_tray_icon`, on by default; its menu stays while shown). It
  is visible whenever the dock is off, whatever the switch says: then it is
  the only way to Settings and Quit.
- **Jump Lists** (`jumplist.rs`): read on demand when an app is right-clicked,
  capped in file size (2 MB) and time (120 ms). Recent and Frequent items come
  from `IApplicationDocumentLists` where Windows provides them; tasks, custom
  categories and pinned items come from `.customDestinations-ms` and
  `.automaticDestinations-ms`. Items launch through their shell link, PIDL or
  activation manager, never raw command lines, and any missing or malformed file
  is skipped so the rest of the menu stays usable. Tall menus drop lines from
  the longest non-Tasks list first (Tasks last) to fit the screen
  (`flyout::fit_jump_sections`).
- **Tray icons** (`tray/`): our own `Shell_TrayWnd` window gets them first and
  passes everything on to Windows' taskbar. Icons of programs run as
  administrator never reach us, nor do those added while Windows' taskbar is in
  front of ours (at sign-in, when everything starts at once); `held.rs` adopts
  them. An adopted icon doesn't say where its clicks go, so until its app has
  answered `ask_silent` it is "silent": a click opens its program instead.
- **Space previews** (`preview/handler.rs`): pictures and text are drawn by
  us; any other file goes to the preview handler Windows has for its kind
  (the one Explorer's Alt+P pane uses), nothing named. Out of process only
  (`CLSCTX_LOCAL_SERVER`, never loaded into ours), driven from a thread of its
  own so a hung handler can't stop the island, and unloaded when the preview
  closes. `cargo test live_preview_handlers -- --ignored --nocapture` opens a
  file of each kind from Downloads, Documents… (`PREVIEW_ONLY=pdf`,
  `PREVIEW_WAIT=15` for slow ones) and saves what was drawn in `.tmp/handlers`.
- **Apps that leave the taskbar and come back** (`tray/host.rs`): an app that
  goes to the tray calls `ITaskbarList::DeleteTab`, and later `AddTab`. Windows
  finds the taskbar for that through the `TaskbandHWND` property of the first
  `Shell_TrayWnd`, which is ours. Without Explorer's own value on it, `AddTab`
  fails, the window keeps its `ITaskList_Deleted` mark, and the app is missing
  from the dock until it is restarted. `AddTab` sends no message either, so the
  dock looks again half a second after a window has changed.
- **Re-entrancy**: menus and COM calls pump messages while `Host` is borrowed.
  Messages that come then are queued (`Deferred`). Keep to that pattern, or it
  panics, and a panic ends the app (`panic = "abort"`).
- **Pins** are imported from Windows once, then kept in the config.
- **Grouping** (`matches_pin`): when a pin and a window both name an app id, the
  id alone decides, as on Windows; else the program does. A browser's profiles
  each name their own, so each gets a button, with the icon, name and command
  its window gives Windows (`relaunch.rs`).
- `[taskbar] preview = true` draws the dock over Windows' taskbar without
  hiding it. Use that to look at changes.
- **Icons on hover**: some apps ship another drawing for large sizes
  (DBeaver). The zoom takes the largest size with the dock icon's outline,
  else that icon made larger (`icons::zoom_pixels`); `audit_icon_sizes_match`
  checks every pin and window.

The island and dock must survive "minimise all" and "show desktop": while that
happens, the desktop briefly looks like a fullscreen window, so both look again
once the windows have settled (`window/foreground.rs`, `TIMER_SETTLE` in
`app.rs`, `taskbar/tuck.rs`).

## Setup, identity, updates

There is **one exe with several jobs** (`src/setup/mod.rs`):

| Started as | Does |
|---|---|
| a name containing "setup", no arguments | the install window |
| `--install-to <dir>` | installs silently, without setting up notifications |
| `--update <dir>` | takes the place of the app in `<dir>` and starts it |
| `--uninstall` | copies itself to the temp folder and continues there as `--uninstall-from <dir>` |
| `--trust`, `--untrust` | as administrator: the certificate, nothing else |
| `--settings`, `--watchdog <pid>` | opens Settings; see "The dock" |
| anything else | the app |

Installing is per user: no administrator, an entry in `HKCU\...\Uninstall`, a
Start menu shortcut, and the Run entry the app itself writes at its start.

**Package identity** (`setup/identity.rs`). Reading notifications needs one. A
small signed package (`package\pixelperch.msix`) with an "external location"
gives it to the exe in its folder.

- Windows ends every process of a package when the package is removed. So the
  setup must not belong to it: as built, the manifest names a package that
  doesn't exist (`PixelPerch.SetupApp`), and installing writes the same bytes
  with `PixelPerch.Personal`. Both names have the same length on purpose.
- The certificate's key was destroyed after signing (`make-package.ps1`), so
  trusting it can't be abused. A new package therefore means a new certificate
  and one more administrator question for everybody. Avoid changing
  `package\content`.
- The setup runs in the downloads folder and asks for an administrator, so it
  loads DLLs only from System32 (`build.rs`, `setup::run`). Keep that.

**Updates** (`src/update/`; switched off in Shore, see above). 20 seconds after the start and then every ten
minutes, the app reads `update.json` from the newest GitHub release. It holds
the version, size, SHA-256 and an ECDSA P-256 signature over all three, checked
with `res\update-key.txt`. A newer version is fetched, checked, and offered; it
is installed only on a click.

- Never print, commit or upload a private update key.
- `signed_text` in `update/offer.rs` and the text in `scripts\sign-update.ps1`
  must stay the same.
- To try updates without GitHub, build with `PIXELPERCH_FEED` set to an address
  such as `http://127.0.0.1:8765/` and serve the two files there. `release.ps1`
  clears that variable.

## Decisions already made

- **Light above all.** No background polling beyond the cursor check of the
  closed island and, while screen time is on, one look every five seconds at
  which window is in front, with one in six also at what runs; no web view, few
  dependencies. `scripts\measure.ps1` measures; results go into
  `docs\footprint.md`.
- **All data next to the exe**, in `data\`, with limits on its size. Private
  clipboard text is sealed with DPAPI.
- **Nothing goes online unasked** except the look for updates, which has a
  switch. New services need a row in the README's "What goes online".
- **No features that drive other apps' windows.** A tab with mute and end
  buttons for calls was built and taken out again: it broke with every update
  of the apps. Snap zones and a colour picker were declined too.
- **The shelf never copies, moves or deletes files itself.** It keeps paths. What
  it is given is never taken as a move; dragged out, the target copies, or
  moves when the user has chosen that.
- **Screen time** knows apps by name and minutes only: no titles, no addresses.
  Background time counts only apps that were in front in the kept days (most of
  what runs is no app), never Windows' own, and only while someone is there.
- **Updates are never silent** and always signed.
- **Files are never overwritten** by the converter, and originals only read.
  Office is used in its own hidden process with macros off; an Office the user
  works in is left alone.
- **It has to work on every PC**: other drives, screens, scales, languages, no
  battery, no microphone, no Office. Missing things are greyed out or left out
  (`support.rs`).
- Don't take code or layouts from other notch apps; several have licences that
  forbid it.
- **Also declined:** progress bars on dock icons (#13), an app drawer, our own
  Start or Search, one switch to hide all Windows banners (#24), and anything
  built on undocumented Windows parts that break with updates.
- **New popups start off** (Wi-Fi, a Bluetooth device going away): sleep and
  wake would otherwise show them every time.
- **Contributors' PRs are run locally and tried by the owner before merging.**
  A Calculator tab (#77) and Tidy desktop (#52) stay open until users ask:
  the tab row is full enough, and Windows and Search already cover sums.
- **Declined in December 2026:** hover previews on the real desktop (Aero Peek,
  #75), more dock shortcuts and a default tab (#105: they make it messy), a
  Fences-style organiser (#106), Windows 10 (#111), and starting before
  Windows' own startup list (#109: it needs administrator rights). Files in
  `package\` that sign or pack never come from a pull request.
  Also: a password for Notes (#125), a widget ecosystem (#126), dots for apps
  with several windows (#129), a Task View button (#132), moving the island or
  CPU and memory on it (#133), app folders (#134), Windows' own right-click menu
  (#138) and lyrics from NetEase (#141).

## Style

- Comments and texts are short, plain English that says *why*. Test names are
  sentences about behaviour (`a_running_program_can_be_replaced`).
- Work out positions and decisions in pure functions and test those; keep the
  Win32 part thin.
- Errors are handled or logged with `log::debug`; user-facing ones are one
  short sentence without codes.
- Commits: `feat:`, `fix:`, `docs:`, `test:`, `chore:`, `refactor:`, `build:`.
- Some files have CRLF line endings, some LF. Keep what the file has.

## Looking at the result

`painter::shot` draws without a window. `shot::take` and `shot::clear` write
raw BGRA pictures into the folder named in `NP_SHOTS`; `shot::tab` draws a whole
tab, `shot::landscape` and `shot::app_icon` stand in for real pictures. This is
the safest way to check a change, and the README's pictures are made like this.
Never put real content of anybody's PC into pictures, tests or logs.

Draw a changed tab at the usual width and at the narrowest one (`NP_WIDTH=520`,
`layout::OPEN_WIDTH_MIN`), and with long values. A hanging island's contents are
narrower than `expanded_w`: its shoulders take 12 on each side.

When trying things in the running app on somebody's PC:

- Check first that no fullscreen game or call is going on.
- Put back the pointer, the clipboard and `config.toml`. Don't print the
  clipboard, window titles or network names.
- Don't switch the microphone, Wi-Fi, Bluetooth or display mode. Don't close or
  move windows that aren't ours.
- Don't turn the dock on or off for the user, and ask before restarting
  Explorer.

## Pitfalls that cost time before

- Setting a composition property plainly is ignored while a spring still runs on
  it (nearly a second), even after `StopAnimation`. Put things in place with
  `at_once2`/`at_once3` (`render/island.rs`), and set the plain value too: a
  spring started right after starts from the plain value, not the key frame.
  The ignored `live_highlight_*` and `live_shape_*` tests there show a small
  window and read its pixels.
- Bash heredocs here drop a backslash before `,`, `;` and `u` in some scripts:
  write code with backslashes through the editor, not `cat <<EOF` or `python -c`.
- A popup pushed while the island is open, hidden or paused is dropped. One that
  must be seen says so in `PopupKind::can_wait` and is shown afterwards.
- A character outside the basic plane (an emoji) comes as two `WM_CHAR`s;
  `app.rs` joins them.
- Explorer moves dragged files itself and then reports that nothing was done. It
  moves to another drive only when the preferred drop effect says so
  (`clipboard/dragout.rs`).
- Names in a program's version resource may come with a wrong length; they end at
  the first zero (`first_string` in `taskmgr/sys.rs`).
- `WM_CLOSE` to the app's windows is not "quit". `WM_APP_QUIT` is.
- A running exe can be renamed but not deleted. Updating relies on that;
  `pixelperch.old` is removed at the next start.
- The text painter centres vertically in its rectangle. Give text only the
  height of the lines it needs.
- Text on a composition surface must sit at whole pixels, or it shakes from one
  redraw to the next (`place` in `painter.rs`).
- Windows' "Transparency effects" may be off. Then there is no blur, and a
  denser tint is used (`render::glass_tint`).
- `SHGetFileInfo`-style icon bitmaps may have plain instead of premultiplied
  alpha; `render/image.rs` fixes that.
- In PowerShell 5.1, `$null` for a string parameter of a P/Invoke becomes "".
  Use `[NullString]::Value`.
- `Remove-Item -DeleteKey` works only with a literal `Cert:\` path, not through
  the pipeline.
- **Windows answers late in Quick Controls.** It says yes to a radio before it
  has switched it, needs seconds for the Bluetooth list right after, and lets the
  first Wi-Fi list wait until the user answered its question about location. So
  lists are read on threads of their own, a switch is waited for (`until`), and
  the panel skips states from before its last click (`is_old`).

## Calendars by link

`calendar/ics.rs` reads iCalendar files. Repeats are worked out in
`calendar/repeat.rs`, and time zones come from Windows' own ICU
(`calendar/zone.rs`), Outlook's Windows names too. The `rrule` and `chrono-tz`
crates did this until 1.2.10 and made the program 40% bigger; they are now in
`[dev-dependencies]` only, where the tests compare our answers with theirs.
Don't bring them back into the program. Rules with BYWEEKNO or BYHOUR, or more
often than daily, are not worked out: such an event is shown once.
A title is kept to 200 characters (`TITLE_MOST`) and drawn on up to about four
lines (`Row::fit` in `calendar/panel.rs`). `calendar/feeds.rs`
keeps the links sealed with DPAPI in `data\calendars.json`, fetches every 30
minutes on its own thread and holds the events in memory only. The secret link
is never logged or shown. Settings' page is `settings/calendars.rs`.

## Not proven yet

- An update of the Store's copy through the Store.
- Two screens with different scales have only been tested as logic.
- Converting while the user's own Office is open, and icons of administrator
  programs that identify themselves only by GUID.
- Windows on ARM: the x64 build should run emulated; nobody has tried.
