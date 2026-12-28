//! The commands of the page about the window buttons of macOS (`lights_mac.rs`); on the other systems the page draws its own and nothing is done here.

use tauri::WebviewWindow;

/// The page's line in CSS pixels under the top of the window; the answer is where the lights end, in CSS pixels. Null outside macOS and in full screen.
#[tauri::command]
pub fn mac_lights(win: WebviewWindow, y: f64) -> Option<f64> {
    #[cfg(target_os = "macos")]
    return super::lights_mac::ask(&win, Some(y));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (win, y);
        None
    }
}

/// Start check only (`smoke.rs`): the centre of each light as the window has it, in CSS pixels, and how often they were moved so far.
#[tauri::command]
pub fn smoke_lights(win: WebviewWindow) -> serde_json::Value {
    #[cfg(target_os = "macos")]
    if super::smoke::report_file().is_some() {
        return super::lights_mac::look(&win);
    }
    let _ = win;
    serde_json::Value::Null
}
