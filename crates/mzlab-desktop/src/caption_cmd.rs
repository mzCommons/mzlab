//! The Windows title bar for the page (`shim/caption.js`): where its maximise button is, the system menu, and the event `caption` with what the mouse does on the
//! button and whether the window is active. The Win32 part is `caption_win.rs`; on the other systems the page never asks and the commands do nothing.

use serde::Deserialize;
use tauri::AppHandle;

/// The button in physical pixels of the page.
#[derive(Clone, Copy, Debug, Deserialize)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Place {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// The page's button moved, or (none) nothing of it can be pressed now.
#[tauri::command]
pub fn caption_place(app: AppHandle, spot: Option<Place>) {
    #[cfg(windows)]
    let _ = app.run_on_main_thread(move || {
        crate::caption_win::place(spot.map(|s| crate::caption_win::Spot {
            x: s.x,
            y: s.y,
            w: s.w,
            h: s.h,
        }));
    });
    #[cfg(not(windows))]
    let _ = (app, spot);
}

/// The system menu of the window: at the pointer (right click on the bar) or under its corner (Alt+Space).
#[tauri::command]
pub fn caption_menu(app: AppHandle, pointer: bool) {
    #[cfg(windows)]
    let _ = app.run_on_main_thread(move || crate::caption_win::ask_menu(pointer));
    #[cfg(not(windows))]
    let _ = (app, pointer);
}

/// Why the title bar helper is off, for the start check.
#[cfg(windows)]
static OFF: std::sync::OnceLock<String> = std::sync::OnceLock::new();

#[cfg(windows)]
pub fn start(app: &AppHandle, win: &tauri::WebviewWindow) -> tauri::Result<()> {
    use crate::caption_win::Say;
    use tauri::Emitter;
    let page = app.clone();
    let tell = move |s: Say| {
        let word = match s {
            Say::Over => "over",
            Say::Down => "down",
            Say::Out => "out",
            Say::Click => "click",
            Say::Active(true) => "active",
            Say::Active(false) => "idle",
        };
        let _ = page.emit_to("main", "caption", word);
    };
    // without it the window still works: only the Snap Layouts, the system menu and the inactive look are lost
    if let Err(e) = crate::caption_win::install(win.hwnd()?, Box::new(tell)) {
        mzlab_cli::stderr::put(format_args!("mzlab: the title bar helper is off: {e}\n"));
        let _ = OFF.set(e.to_string());
    }
    Ok(())
}

/// Start check only (`smoke.rs`): what the button window says, after `act` was done to the real window (`idle`, `active`, `click`, `menu`).
#[cfg(windows)]
pub async fn check(app: AppHandle, act: String) -> serde_json::Value {
    let wants_menu = act == "menu";
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = app.run_on_main_thread(move || {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        crate::caption_win::act(&act);
        let _ = tx.send((crate::caption_win::seen(), unsafe { GetCurrentThreadId() }));
    });
    let Ok((seen, thread)) = rx.recv() else {
        return serde_json::Value::Null;
    };
    let menu = wants_menu && crate::caption_win::menu_opened(thread);
    match seen {
        Some((s, hit)) => {
            serde_json::json!({ "at": [s.x, s.y, s.w, s.h], "max": hit, "menu": menu })
        }
        None => serde_json::json!({ "at": null, "menu": menu, "off": OFF.get() }),
    }
}
