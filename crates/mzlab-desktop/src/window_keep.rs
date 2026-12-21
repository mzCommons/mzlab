//! The window opens where and how it was closed (rules and file: `mzlab_desktop::window_state`). Here the part that needs the window
//! system: the screens of today, the builder, and the listener that notes every move and resize and writes it half a second later.

use mzlab_desktop::window_state::{self as ws, Place, Rect, Saved, Screen, Seen};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{
    App, AppHandle, Manager, PhysicalPosition, PhysicalSize, RunEvent, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

type Builder<'a> = WebviewWindowBuilder<'a, tauri::Wry, App>;

fn screen(m: &tauri::Monitor) -> Screen {
    let a = m.work_area();
    Screen {
        work: Rect {
            x: a.position.x,
            y: a.position.y,
            w: a.size.width,
            h: a.size.height,
        },
        scale: m.scale_factor(),
    }
}

/// The work areas of the screens, the primary one first.
fn screens_of(all: Vec<tauri::Monitor>, primary: Option<tauri::Monitor>) -> Vec<Screen> {
    let first = primary.as_ref().map(screen);
    let mut out: Vec<Screen> = first.into_iter().collect();
    out.extend(all.iter().map(screen).filter(|s| Some(*s) != first));
    out
}

/// What the builder was asked for, to check after the build, and the folder of `window.json`.
pub struct Plan {
    place: Option<Place>,
    saved: Option<Saved>,
    dir: Option<PathBuf>,
}

/// Size, place and state for the builder. With no screen known and nothing saved the old fixed size, centred.
pub fn apply<'a>(app: &App, dir: Option<PathBuf>, win: Builder<'a>) -> (Builder<'a>, Plan) {
    let saved = dir.as_deref().and_then(ws::read);
    let screens = screens_of(
        app.available_monitors().unwrap_or_default(),
        app.primary_monitor().ok().flatten(),
    );
    let place = ws::place(saved.as_ref(), &screens);
    let win = win.min_inner_size(ws::MIN.0, ws::MIN.1);
    let win = match &place {
        Some(p) => {
            let l = |v: f64| v / p.scale;
            win.inner_size(l(f64::from(p.rect.w)), l(f64::from(p.rect.h)))
                .position(l(f64::from(p.rect.x)), l(f64::from(p.rect.y)))
                .maximized(p.maximized)
                .fullscreen(p.fullscreen)
        }
        None => win.inner_size(1400.0, 900.0).center().maximized(true),
    };
    (win, Plan { place, saved, dir })
}

fn seen(win: &WebviewWindow) -> Option<Seen> {
    let at = win.outer_position().ok()?;
    let size = win.inner_size().ok()?;
    Some(Seen {
        rect: Rect {
            x: at.x,
            y: at.y,
            w: size.width,
            h: size.height,
        },
        scale: win.scale_factor().ok()?,
        maximized: win.is_maximized().unwrap_or(false),
        fullscreen: win.is_fullscreen().unwrap_or(false),
        minimized: win.is_minimized().unwrap_or(false),
    })
}

/// The builder takes logical numbers, and with screens of different scale some systems place them by the scale of another screen:
/// a normal window that did not land on the planned physical rectangle is put there once.
fn settle(win: &WebviewWindow, p: &Place) {
    if p.maximized || p.fullscreen {
        return;
    }
    let Some(now) = seen(win) else { return };
    let off = |a: i64, b: i64| (a - b).abs() > 2;
    if off(i64::from(now.rect.w), i64::from(p.rect.w))
        || off(i64::from(now.rect.h), i64::from(p.rect.h))
    {
        let _ = win.set_size(PhysicalSize::new(p.rect.w, p.rect.h));
    }
    if off(i64::from(now.rect.x), i64::from(p.rect.x))
        || off(i64::from(now.rect.y), i64::from(p.rect.y))
    {
        let _ = win.set_position(PhysicalPosition::new(p.rect.x, p.rect.y));
    }
}

struct Keep {
    state: Mutex<Option<Saved>>,
    waiting: AtomicBool,
    dir: PathBuf,
}

impl Keep {
    fn save(&self) {
        self.waiting.store(false, Ordering::SeqCst);
        let now = *self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sv) = now {
            let _ = ws::write(&self.dir, &sv);
        }
    }
}

/// The exit of the app: `app.exit` ends the process with no close event, and on Windows a first start gets no move or resize event.
pub fn run_event(app: &AppHandle, event: &RunEvent) {
    if let (RunEvent::Exit, Some(keep)) = (event, app.try_state::<Arc<Keep>>()) {
        keep.save();
    }
}

/// After the build: the listener. A drag sends hundreds of events: one write, half a second after the first of a burst, and one at close
/// (one more at the exit of the app: `run_event`).
pub fn start(win: &WebviewWindow, plan: Plan) {
    // a restored saved window only: the first start is centred by the plan itself and a window manager may nudge it
    if let (Some(p), Some(_)) = (&plan.place, &plan.saved) {
        settle(win, p);
    }
    let Some(dir) = plan.dir else { return };
    let keep = Arc::new(Keep {
        // nothing saved yet: the planned first window, so a first run closed maximised keeps its normal size underneath
        state: Mutex::new(plan.saved.or(plan.place.map(|p| Saved {
            normal: p.rect,
            scale: p.scale,
            maximized: p.maximized,
            fullscreen: p.fullscreen,
        }))),
        waiting: AtomicBool::new(false),
        dir,
    });
    let w = win.clone();
    win.app_handle().manage(keep.clone());
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let Some(s) = seen(&w) else { return };
            let screens = screens_of(
                w.available_monitors().unwrap_or_default(),
                w.primary_monitor().ok().flatten(),
            );
            {
                let mut state = keep.state.lock().unwrap_or_else(|e| e.into_inner());
                *state = ws::note(state.as_ref(), &s, &screens);
            }
            if !keep.waiting.swap(true, Ordering::SeqCst) {
                let later = keep.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(500));
                    later.save();
                });
            }
        }
        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => keep.save(),
        _ => {}
    });
}
