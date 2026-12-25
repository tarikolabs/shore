//! Dims a screen that has no brightness control Windows can reach (a USB-C
//! to HDMI cable, say, often drops DDC/CI): a black, see-through window over
//! it that every click passes through. The backlight stays as it is. The
//! windows live on a thread of their own, so a screen stays dimmed when Quick
//! Controls closes; when PixelPerch ends, they go and the screen is bright.

use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard, Once};

use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_TOPMOST, LWA_ALPHA, MSG, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, RegisterClassExW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetPropW, SetWindowDisplayAffinity,
    SetWindowPos, WDA_EXCLUDEFROMCAPTURE, WM_APP, WM_DISPLAYCHANGE, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, Result, w};

use crate::log;
use crate::monitors;

const CLASS: PCWSTR = w!("ShoreDim");
/// To the thread: the levels or the screens changed.
const WM_LOOK: u32 = WM_APP + 1;
/// How dark it gets at 0 %: never black, or the slider couldn't be found again.
const DARKEST: f32 = 0.85;

/// Levels below 1 by the screen's name (`\\.\DISPLAY3`).
static LEVELS: Mutex<BTreeMap<String, f32>> = Mutex::new(BTreeMap::new());
/// The thread with the windows, once there is one.
static THREAD: Mutex<Option<u32>> = Mutex::new(None);

fn levels() -> MutexGuard<'static, BTreeMap<String, f32>> {
    LEVELS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The window's opacity for a brightness of 0..=1.
fn alpha(level: f32) -> u8 {
    ((1.0 - level.clamp(0.0, 1.0)) * DARKEST * 255.0).round() as u8
}

/// What a screen is dimmed to; 1 when it isn't.
pub fn level(screen: &str) -> f32 {
    levels().get(screen).copied().unwrap_or(1.0)
}

/// Dims `screen` to `v` (0..=1); whether that could be asked for.
pub fn set(screen: &str, v: f32) -> bool {
    let v = v.clamp(0.0, 1.0);
    if alpha(v) == 0 {
        levels().remove(screen);
    } else {
        levels().insert(screen.to_string(), v);
    }
    look()
}

/// Only these screens stay dimmed: another may have got a real control.
pub fn keep_only(screens: &[String]) {
    let mut l = levels();
    let before = l.len();
    l.retain(|s, _| screens.contains(s));
    let changed = l.len() != before;
    drop(l);
    if changed {
        look();
    }
}

/// Tells the thread, starting it the first time there is something to dim.
fn look() -> bool {
    let mut thread = THREAD.lock().unwrap_or_else(|e| e.into_inner());
    if thread.is_none() {
        if levels().is_empty() {
            return true;
        }
        let (ready, started) = channel();
        let spawned = std::thread::Builder::new().name("dim".into()).spawn(move || {
            unsafe {
                // Makes the message queue, so nothing posted from now on is lost.
                let mut m = MSG::default();
                let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
                let _ = ready.send(GetCurrentThreadId());
            }
            run();
        });
        if let Err(e) = spawned {
            log::debug(&format!("dim thread failed: {e}"));
            return false;
        }
        *thread = started.recv().ok();
    }
    thread.is_some_and(|id| unsafe { PostThreadMessageW(id, WM_LOOK, WPARAM(0), LPARAM(0)) }.is_ok())
}

fn run() {
    let mut windows = HashMap::new();
    let mut m = MSG::default();
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.hwnd.is_invalid() && m.message == WM_LOOK {
                follow(&mut windows);
            } else {
                DispatchMessageW(&m);
            }
        }
    }
}

/// One window over each dimmed screen that is there, and none elsewhere.
fn follow(windows: &mut HashMap<String, HWND>) {
    let levels = levels().clone();
    let screens = monitors::enumerate();
    windows.retain(|name, hwnd| {
        let stays = levels.contains_key(name) && screens.iter().any(|m| m.id == *name);
        if !stays {
            unsafe {
                let _ = DestroyWindow(*hwnd);
            }
        }
        stays
    });
    for m in &screens {
        let Some(&level) = levels.get(&m.id) else { continue };
        let hwnd = match windows.get(&m.id) {
            Some(h) => *h,
            None => match create() {
                Ok(h) => {
                    windows.insert(m.id.clone(), h);
                    h
                }
                Err(e) => {
                    log::debug(&format!("dimming failed: {e}"));
                    continue;
                }
            },
        };
        unsafe {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha(level), LWA_ALPHA);
            let r = m.rect;
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        }
    }
}

fn create() -> Result<HWND> {
    static ONCE: Once = Once::new();
    unsafe {
        let instance = GetModuleHandleW(None)?;
        ONCE.call_once(|| {
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        });
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(ex, CLASS, w!("Shore dim"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instance.into()), None)?;
        // Screenshots and shared screens keep their real brightness.
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        // It covers a whole screen but is no fullscreen app: the taskbar stays.
        let _ = SetPropW(hwnd, w!("NonRudeHWND"), Some(HANDLE(std::ptr::without_provenance_mut(1))));
        Ok(hwnd)
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_DISPLAYCHANGE {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WM_LOOK, WPARAM(0), LPARAM(0));
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dimmed_screen_never_goes_black_and_a_bright_one_has_no_veil() {
        assert_eq!(alpha(1.0), 0);
        assert_eq!(alpha(7.0), 0);
        assert!(alpha(0.0) > 200 && alpha(0.0) < 230);
        assert!(alpha(0.3) > alpha(0.6));
    }

    #[test]
    fn a_screen_nobody_dimmed_is_at_full_brightness() {
        assert_eq!(level(r"\\.\NOSUCHDISPLAY"), 1.0);
    }

    /// By hand: `cargo test a_screen_goes_dark_and_bright_again -- --ignored`.
    #[test]
    #[ignore = "dims the main screen for two seconds"]
    fn a_screen_goes_dark_and_bright_again() {
        let name = monitors::enumerate()[0].id.clone();
        assert!(set(&name, 0.4));
        assert_eq!(level(&name), 0.4);
        std::thread::sleep(std::time::Duration::from_secs(2));
        keep_only(&[]);
        assert_eq!(level(&name), 1.0);
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}
