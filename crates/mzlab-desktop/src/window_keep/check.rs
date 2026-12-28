//! macOS and Windows: once, right after the start, is the window really on the work area it was planned for? Both can answer «maximised» for a window that
//! hangs off the screen (rule: `window_state::fills`). Wrong: it is put back, at most `TRIES` times. Right once: never looked at again, so nothing the user does later is undone.

use super::{screen, screens_of};
use mzlab_desktop::window_state::{self as ws, Place, Rect, Screen};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;
use tauri::{LogicalPosition, LogicalSize, PhysicalPosition, WebviewWindow};

const STEP: Duration = Duration::from_millis(100);
/// Looks before giving up: 3 s.
const LOOKS: u32 = 30;
const TRIES: u32 = 3;

static OVER: AtomicBool = AtomicBool::new(false);
static FIXES: AtomicU32 = AtomicU32::new(0);

/// The part of the window that is seen. On Windows the outer rectangle of a maximised window counts resize borders that are off the screen on purpose.
fn visible(win: &WebviewWindow) -> Option<Rect> {
    let (at, size) = if cfg!(windows) {
        (win.inner_position().ok()?, win.inner_size().ok()?)
    } else {
        (win.outer_position().ok()?, win.outer_size().ok()?)
    };
    Some(Rect {
        x: at.x,
        y: at.y,
        w: size.width,
        h: size.height,
    })
}

/// The screen the window was planned for, as it is now.
fn planned(win: &WebviewWindow, p: &Place) -> Option<Screen> {
    let screens = screens_of(
        win.available_monitors().ok()?,
        win.primary_monitor().ok().flatten(),
    );
    ws::home(&p.rect, &screens).copied()
}

pub fn start(win: &WebviewWindow, p: &Place) {
    if p.fullscreen || !cfg!(any(target_os = "macos", windows)) {
        OVER.store(true, Ordering::SeqCst);
        return;
    }
    let (win, p) = (win.clone(), *p);
    std::thread::spawn(move || {
        watch(&win, &p);
        OVER.store(true, Ordering::SeqCst);
    });
}

/// `None` ends it: right, given up, closed, or minimised or in full screen by the user.
fn watch(win: &WebviewWindow, p: &Place) -> Option<()> {
    let mut last = None;
    let mut shift = smoke("MZLAB_SMOKE_SHIFT");
    for _ in 0..LOOKS {
        std::thread::sleep(STEP);
        if win.is_minimized().ok()? || win.is_fullscreen().ok()? {
            return None;
        }
        let now = visible(win)?;
        // two equal looks: the system is not moving it any more (macOS zooms with an animation)
        if last.replace(now) != Some(now) {
            continue;
        }
        let s = planned(win, p)?;
        let here = win.current_monitor().ok()?.is_some_and(|m| screen(&m) == s);
        if here && ws::fills(&now, &s) {
            if !std::mem::take(&mut shift) {
                return None;
            }
            push_down(win, &now);
        } else {
            let done = FIXES.load(Ordering::SeqCst);
            if done == TRIES {
                return None;
            }
            put(win, p, &s, done).ok()?;
            FIXES.store(done + 1, Ordering::SeqCst);
        }
        last = None;
    }
    None
}

/// Back on the work area of `s`; the size under it stays the planned one.
fn put(win: &WebviewWindow, p: &Place, s: &Screen, done: u32) -> tauri::Result<()> {
    if cfg!(windows) {
        win.unmaximize()?;
        win.set_position(PhysicalPosition::new(p.rect.x, p.rect.y))?;
        return win.maximize();
    }
    // macOS: points of the planned screen, because the window can still be on one of another scale
    let l = |v: f64| v / s.scale;
    if done == 0 && !win.is_maximized()? {
        let (x, y) = (f64::from(p.rect.x), f64::from(p.rect.y));
        win.set_position(LogicalPosition::new(l(x), l(y)))?;
        return win.maximize();
    }
    // the system calls it zoomed already and would answer another zoom by going back: the frame itself
    let (w, h) = (f64::from(s.work.w), f64::from(s.work.h));
    win.set_size(LogicalSize::new(l(w), l(h)))?;
    let (x, y) = (f64::from(s.work.x), f64::from(s.work.y));
    win.set_position(LogicalPosition::new(l(x), l(y)))
}

/// Start check only (`MZLAB_SMOKE`, tests/e2e_smoke.py).
fn smoke(name: &str) -> bool {
    crate::smoke::report_file().is_some() && std::env::var_os(name).is_some()
}

/// The fault itself, made by the start check: the window keeps its size and hangs off the bottom of the screen.
fn push_down(win: &WebviewWindow, now: &Rect) {
    let y = now.y + (now.h / 5) as i32;
    #[cfg(windows)]
    if let Ok(h) = win.hwnd() {
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        };
        // not `set_position`, which first takes the window out of maximised
        // SAFETY: a live window of this process; no pointer is handed over
        let _ = unsafe {
            SetWindowPos(
                windows::Win32::Foundation::HWND(h.0),
                None,
                now.x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }
    #[cfg(not(windows))]
    let _ = win.set_position(PhysicalPosition::new(now.x, y));
}

/// For the report of the start check with `MZLAB_SMOKE_WINDOW`: where the window ended, its screen, and the rectangle the restore button gives back.
pub fn look(win: &WebviewWindow) -> Option<serde_json::Value> {
    if !smoke("MZLAB_SMOKE_WINDOW") {
        return None;
    }
    for _ in 0..LOOKS * 2 {
        if OVER.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(STEP);
    }
    let (now, s) = (visible(win)?, screen(&win.current_monitor().ok()??));
    let maximized = win.is_maximized().ok()?;
    win.unmaximize().ok()?;
    std::thread::sleep(STEP * 10);
    let at = win.outer_position().ok()?;
    let size = win.inner_size().ok()?;
    Some(serde_json::json!({
        "frame": now, "work": s.work, "scale": s.scale, "maximized": maximized, "fixes": FIXES.load(Ordering::SeqCst),
        "restored": Rect { x: at.x, y: at.y, w: size.width, h: size.height },
    }))
}
