//! The native menu bar (macOS): built from the table of `menu_table.rs`. A `Page` item is sent to the window as the `menu-action` event (the
//! page runs it, `shim/desktop-menu.js`); a `Native` item (zoom, citation, website) is done here. Windows and Linux keep the page's own header.

use mzlab_desktop::menu_table::{self as t, Entry, Run, Std};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::menu::{IsMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

/// The page zoom now, as the bits of an `f64` (1.0 = actual size).
static ZOOM: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000);

fn std_item(app: &AppHandle, s: Std) -> tauri::Result<Box<dyn IsMenuItem<Wry>>> {
    Ok(match s {
        Std::About => Box::new(PredefinedMenuItem::about(app, None, None)?),
        Std::Services => Box::new(PredefinedMenuItem::services(app, None)?),
        Std::Hide => Box::new(PredefinedMenuItem::hide(app, None)?),
        Std::HideOthers => Box::new(PredefinedMenuItem::hide_others(app, None)?),
        Std::ShowAll => Box::new(PredefinedMenuItem::show_all(app, None)?),
        // not the system's own item: that one ends the program at once, with no question about unsaved work and no install at close
        Std::Quit => Box::new(MenuItem::with_id(
            app,
            QUIT,
            "Quit mzLab",
            true,
            Some("Cmd+Q"),
        )?),
        Std::Undo => Box::new(PredefinedMenuItem::undo(app, None)?),
        Std::Redo => Box::new(PredefinedMenuItem::redo(app, None)?),
        Std::Cut => Box::new(PredefinedMenuItem::cut(app, None)?),
        Std::Copy => Box::new(PredefinedMenuItem::copy(app, None)?),
        Std::Paste => Box::new(PredefinedMenuItem::paste(app, None)?),
        Std::SelectAll => Box::new(PredefinedMenuItem::select_all(app, None)?),
        Std::Fullscreen => Box::new(PredefinedMenuItem::fullscreen(app, None)?),
        Std::Minimize => Box::new(PredefinedMenuItem::minimize(app, None)?),
        Std::Maximize => Box::new(PredefinedMenuItem::maximize(app, None)?),
        Std::CloseWindow => Box::new(PredefinedMenuItem::close_window(app, None)?),
    })
}

fn fill(app: &AppHandle, sub: &Submenu<Wry>, entries: &[Entry]) -> tauri::Result<()> {
    for e in entries {
        match e {
            Entry::Item(i) => {
                sub.append(&MenuItem::with_id(app, i.id, i.label, !i.files, i.accel)?)?
            }
            Entry::Std(s) => sub.append(&*std_item(app, *s)?)?,
            Entry::Sep => sub.append(&PredefinedMenuItem::separator(app)?)?,
            Entry::Sub(title, inner) => {
                let s = Submenu::new(app, *title, true)?;
                fill(app, &s, inner)?;
                sub.append(&s)?;
            }
        }
    }
    Ok(())
}

/// The whole menu bar.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let bar = Menu::new(app)?;
    for m in t::MENUS {
        let sub = Submenu::with_id(app, format!("menu.{}", m.title), m.title, true)?;
        fill(app, &sub, m.entries)?;
        if m.title == "File" {
            let recent = Submenu::with_id(app, RECENT, "Open Recent", true)?;
            fill_recent(app, &recent)?;
            sub.insert(&recent, 2)?; // after Open Files and Open Folder
        }
        bar.append(&sub)?;
    }
    Ok(bar)
}

const QUIT: &str = "app.quit";
const RECENT: &str = "menu.recent";
const RECENT_OPEN: &str = "recent.open.";
const RECENT_CLEAR: &str = "recent.clear";

/// The entries of File > Open Recent: what `recent.json` holds (a missing file greyed), then «Clear Menu».
fn fill_recent(app: &AppHandle, sub: &Submenu<Wry>) -> tauri::Result<()> {
    let list = crate::recent_cmd::list(app);
    for r in &list {
        let name = if r.n > 1 {
            format!("{} files from {}", r.n, r.parent)
        } else {
            r.name.clone()
        };
        sub.append(&MenuItem::with_id(
            app,
            format!("{RECENT_OPEN}{}", r.i),
            name,
            !r.missing,
            None::<&str>,
        )?)?;
    }
    if !list.is_empty() {
        sub.append(&PredefinedMenuItem::separator(app)?)?;
    }
    sub.append(&MenuItem::with_id(
        app,
        RECENT_CLEAR,
        "Clear Menu",
        !list.is_empty(),
        None::<&str>,
    )?)?;
    Ok(())
}

/// Draws File > Open Recent again after the list changed (macOS only; elsewhere there is no menu).
pub fn refresh_recent(app: &AppHandle) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let Some(MenuItemKind::Submenu(file)) = app.menu().and_then(|m| m.get("menu.File")) else {
        return;
    };
    let Some(MenuItemKind::Submenu(sub)) = file.get(RECENT) else {
        return;
    };
    if let Ok(items) = sub.items() {
        for i in items {
            let _ = sub.remove(&i);
        }
    }
    let _ = fill_recent(app, &sub);
}

/// The entries whose state the page tells (`menu_state`): every page item on macOS, none where there is no menu bar.
#[tauri::command]
pub fn menu_ids() -> Vec<&'static str> {
    if !cfg!(target_os = "macos") {
        return Vec::new();
    }
    t::state_ids()
}

/// What the open files allow now, from the page (`shim/desktop-menu.js`, only the entries that changed): each entry becomes grey or usable.
/// An id that is not in the bar is skipped (a page newer than the app).
#[tauri::command]
pub fn menu_state(app: AppHandle, states: Vec<(String, bool)>) {
    let Some(bar) = app.menu() else {
        return;
    };
    for m in t::MENUS {
        let Some(MenuItemKind::Submenu(sub)) = bar.get(&format!("menu.{}", m.title)) else {
            continue;
        };
        for (id, on) in &states {
            if let Some(MenuItemKind::MenuItem(item)) = sub.get(id.as_str()) {
                let _ = item.set_enabled(*on);
            }
        }
    }
}

/// Sets the bar on macOS (the one place where the system draws it apart from the window).
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    if cfg!(target_os = "macos") {
        app.set_menu(build(app)?)?;
        app.on_menu_event(|app, event| on_event(app, event.id().as_ref()));
    }
    Ok(())
}

fn this_os() -> t::Os {
    if cfg!(target_os = "macos") {
        t::Os::Mac
    } else if cfg!(target_os = "windows") {
        t::Os::Windows
    } else {
        t::Os::Linux
    }
}

/// The keys the page binds itself on Windows and Linux, where there is no menu bar (empty on macOS: the menu has them).
#[tauri::command]
pub fn menu_keys() -> Vec<t::Key> {
    match this_os() {
        t::Os::Mac => Vec::new(),
        os => t::keys(os),
    }
}

/// The app keys of this system with its own modifier, for the shortcuts help of the page (`azioni-tasti.js`).
#[tauri::command]
pub fn help_keys() -> Vec<t::Key> {
    t::help_keys(this_os())
}

pub fn on_event(app: &AppHandle, id: &str) {
    if let Some(i) = id
        .strip_prefix(RECENT_OPEN)
        .and_then(|n| n.parse::<usize>().ok())
    {
        return crate::recent_cmd::open_from_menu(app, i);
    }
    if id == RECENT_CLEAR {
        return crate::recent_cmd::clear(app);
    }
    if id == QUIT {
        // as the close button: the page asks about unsaved work, then the last window gone ends the app
        return match app.get_webview_window("main").map(|w| w.close()) {
            Some(Ok(())) => {}
            _ => app.exit(0),
        };
    }
    let run = t::items().into_iter().find(|i| i.id == id).map(|i| i.run);
    match run {
        Some(Run::Page) => {
            let _ = app.emit_to("main", "menu-action", id);
        }
        Some(Run::Native) => native(app, id),
        None => {}
    }
}

fn native(app: &AppHandle, id: &str) {
    match id {
        "view.zoom.in" => zoom(app, 1),
        "view.zoom.out" => zoom(app, -1),
        "view.zoom.reset" => zoom(app, 0),
        "help.cite" => cite(app),
        "help.site" => open_url(t::SITE),
        _ => {}
    }
}

fn zoom(app: &AppHandle, dir: i32) {
    let now = f64::from_bits(ZOOM.load(Ordering::Relaxed));
    let next = t::zoom_step(now, dir);
    if let Some(w) = app.get_webview_window("main") {
        if w.set_zoom(next).is_ok() {
            ZOOM.store(next.to_bits(), Ordering::Relaxed);
        }
    }
}

/// The citation text in a dialog, with a button that puts it on the clipboard.
fn cite(app: &AppHandle) {
    let text = mzlab_core::cite::text();
    let copy = text.clone();
    app.dialog()
        .message(format!("If you use mzLab, please cite it:\n\n{text}"))
        .title("How to cite mzLab")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Copy".into(),
            "Close".into(),
        ))
        .show(move |yes| {
            if yes {
                copy_text(&copy);
            }
        });
}

/// The system's own clipboard tool (no extra dependency): `pbcopy`, `clip`, or `wl-copy` / `xclip`.
fn copy_text(text: &str) {
    use std::io::Write;
    let tools: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else if cfg!(target_os = "windows") {
        &[("clip", &[])]
    } else {
        &[("wl-copy", &[]), ("xclip", &["-selection", "clipboard"])]
    };
    for (prog, args) in tools {
        if let Ok(mut c) = Command::new(prog)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut si) = c.stdin.take() {
                let _ = si.write_all(text.as_bytes());
            }
            let _ = c.wait();
            return;
        }
    }
}

/// Opens an address of ours in the system browser.
fn open_url(url: &str) {
    let (prog, args): (&str, Vec<&str>) = if cfg!(target_os = "macos") {
        ("open", vec![url])
    } else if cfg!(target_os = "windows") {
        ("cmd", vec!["/c", "start", "", url])
    } else {
        ("xdg-open", vec![url])
    };
    let _ = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
