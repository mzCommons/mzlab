//! Start of the app (`setup` of the builder in `main.rs`): the folders of the engine, the files given on the command line, and the window, which
//! answers from the updated web part (if any) before the embedded copy.

use super::{data_dir, open, smoke, NATIVE};

#[path = "export_saved_app.rs"]
pub mod export_saved_app;
#[path = "flow_migration.rs"]
mod flow_migration;
use mzlab_desktop::libraries;
use mzlab_desktop::links;
use mzlab_desktop::update;
use mzlab_desktop::State;
use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::http::{header, StatusCode};
use tauri::{App, Manager, WebviewUrl, WebviewWindowBuilder};

/// True when the webview may load `url` itself; an outside link is opened by the system here.
fn leave(url: &str) -> bool {
    match links::decide(url) {
        links::Verdict::Stay => true,
        links::Verdict::Outside(u) => {
            if let Err(e) = links::open_outside(&u) {
                mzlab_cli::stderr::put(format_args!(
                    "mzlab: the link {u} could not be opened: {e}\n"
                ));
            }
            false
        }
        links::Verdict::Refuse => {
            mzlab_cli::stderr::put(format_args!("mzlab: refused to open {url}\n"));
            false
        }
    }
}

/// The main window before the per-system title bar: title and the rule of the outside links. The window shows only the app:
/// a link to the outside goes to the system browser, anything else foreign is refused (`links.rs`).
fn base_window(app: &App) -> WebviewWindowBuilder<'_, tauri::Wry, App> {
    let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::default());
    // portable: the web view keeps its own files on the stick too
    let win = match mzlab_desktop::portable::active() {
        Some(d) => win.data_directory(d.join("webview")),
        None => win,
    };
    win.title("mzlab")
        .initialization_script(include_str!("../shim/start-again.js"))
        .on_navigation(|url| leave(url.as_str()))
        .on_new_window(|url, _features| {
            leave(url.as_str());
            tauri::webview::NewWindowResponse::Deny
        })
}

/// The folders of the engine: indexes, converted files, the data folder and the library root.
fn folders(app: &App) {
    // the indexes (.mzidx) built natively live in the cache folder of the app, where the system may clear them (they are rebuilt)
    if let Some(cache) = mzlab_desktop::portable::cache_dir(app.path().app_cache_dir().ok()) {
        let _ = app
            .state::<Arc<State>>()
            .set_index_folder(cache.join("mzidx"));
        app.state::<Arc<State>>()
            .set_convert_folder(cache.join("mzml"));
        // the last results: of this user alone, and there after a restart of the computer. They were in the system temp folder, shared and cleared
        let flow = cache.join("flow");
        let old = std::env::temp_dir().join("mzlab-flow");
        if let Err(e) = flow_migration::migrate(&old, &cache) {
            use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
            app.dialog()
                .message(format!(
                    "mzLab could not move your previous Flow results. Copy them from {} before temporary files are cleared. {e}",
                    old.display()
                ))
                .title("mzLab")
                .kind(MessageDialogKind::Warning)
                .show(|_| {});
        }
        app.state::<Arc<State>>().set_flow_folder(flow);
    }
    if let Some(dir) = data_dir(app.handle())
        .ok()
        .and_then(|d| libraries::read_config(&d).cartella)
    {
        app.state::<Arc<State>>().libs.set_root(PathBuf::from(dir));
    }
}

/// From here on an end by an error leaves a note beside the settings.
fn crash_notes(app: &App) {
    let Ok(d) = data_dir(app.handle()) else {
        return;
    };
    let about = format!(
        "mzLab {}, {} {}, web view {}",
        app.package_info().version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        tauri::webview_version().unwrap_or_else(|_| "?".into())
    );
    mzlab_desktop::crash_note::start(&d, &about);
}

pub fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    crate::selfupdate_app::arm_first(app.handle());
    let Some(session) = mzlab_desktop::portable::session_dir(data_dir(app.handle()).ok()) else {
        crate::view_lost_app::close(app.handle(), "mzLab cannot open its data folder. Check that the drive is connected and the folder is writable, then open mzLab again.");
        return Ok(());
    };
    app.state::<Arc<State>>().set_data_folder(session);
    open::queue_command_line(app.handle());
    folders(app);
    crash_notes(app);
    // the updated web part (if any) answers before the embedded copy; a damaged folder, or one for a newer binary, is set aside first
    // CI gate only (MZLAB_SMOKE_WEB): a new site applied as an update before the window opens
    smoke::apply_web(app.handle());
    let web = data_dir(app.handle()).map(|d| {
        let embedded = app
            .asset_resolver()
            .get(update::MANIFEST.to_string())
            .map(|a| a.bytes.to_vec())
            .unwrap_or_default();
        update::recover_for(&d, NATIVE, &embedded);
        d.join("web")
    });
    // fills the screen it was closed on (not full screen, unless closed so); window.json keeps the size underneath
    let win = base_window(app);
    let (win, plan) = crate::window_keep::apply(app, data_dir(app.handle()).ok(), win);
    // the page's colours from the last run: no white flash in a dark theme (window_look_cmd.rs)
    let mut win = crate::window_look_cmd::apply(win, data_dir(app.handle()).ok().as_deref());
    // macOS: the page's header is on the title bar line; lights_mac.rs keeps the three window buttons level with its controls
    #[cfg(target_os = "macos")]
    {
        win = win
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            // the first press on an inactive window reaches the page: the header drags it at once, as a system title bar does
            .accept_first_mouse(true);
    }
    // Windows and Linux: no system bar either; the page draws minimise / maximise / close on the right of its toolbar (desktop-shim.js); on Windows caption_win.rs gives them the manners of the system's
    #[cfg(not(target_os = "macos"))]
    {
        win = win.decorations(false);
    }
    win = win.on_web_resource_request(move |request, response| {
        let path = request.uri().path();
        if smoke::lose(path) {
            *response.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
            *response.body_mut() = Cow::Borrowed(b"");
            return;
        }
        if let Some(csp) = update::frame_csp(path) {
            if let Ok(v) = header::HeaderValue::from_str(csp) {
                response
                    .headers_mut()
                    .insert(header::CONTENT_SECURITY_POLICY, v);
            }
        }
        let Ok(web) = &web else { return };
        if let Some((body, ctype)) = update::serve_override(web, path) {
            *response.status_mut() = StatusCode::OK;
            response.headers_mut().remove(header::CONTENT_LENGTH);
            response.headers_mut().insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static(ctype),
            );
            *response.body_mut() = Cow::Owned(body);
        }
    });
    win = export_saved_app::hook(win);
    let win = win.build()?;
    crate::window_keep::start(&win, plan);
    crate::zoom_app::start(app, &win)?;
    #[cfg(target_os = "macos")]
    crate::lights_mac::start(&win);
    crate::awake_app::start(app.handle());
    after_build(app, &win)
}

/// What starts once the window exists: the update trial, the self-update probe, the smoke gate, the menu bar.
fn after_build(
    app: &mut App,
    win: &tauri::WebviewWindow,
) -> Result<(), Box<dyn std::error::Error>> {
    // after an update of the web part: the first starts are a trial, confirmed once the engine is up
    crate::update_watch::start(win);
    crate::selfupdate_app::probe(app.handle(), win);
    crate::selfupdate_try::start(app.handle(), win);
    smoke::start(win);
    crate::smoke_quit::start(win);
    crate::menu::install(app.handle())?;
    #[cfg(target_os = "macos")]
    if !crate::quit_mac::install(app.handle()) {
        eprintln!("mzlab: Quit from the Dock will not ask about unsaved work");
    }
    #[cfg(windows)]
    crate::caption_cmd::start(app.handle(), win)?;
    #[cfg(windows)]
    {
        let handle = app.handle().clone();
        win.with_webview(move |w| {
            if let Err(e) = crate::view_lost_app::watch(&handle, &w) {
                mzlab_cli::stderr::put(format_args!(
                    "mzlab: a lost page will not come back: {e}\n"
                ));
            }
        })?;
    }
    #[cfg(target_os = "linux")]
    {
        let handle = app.handle().clone();
        win.with_webview(move |w| {
            crate::view_lost_app::watch(&handle, &w.inner());
            crate::webkit_features::enable(&w.inner());
        })?;
    }
    Ok(())
}
