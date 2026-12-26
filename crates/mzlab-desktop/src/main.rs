//! The window: the web app of `mzlab/web` as it is, a Tauri webview. Files come from the system dialog (or from a drop on the window)
//! as paths and are memory-mapped by the native engine; the page asks for TIC, XIC and scans through `mzlab://` (see `protocol.rs`
//! and `shim/`). The only network code is the update of the web part (`update.rs`: the manifest and the changed files of
//! freeesta.github.io, on request of the user or once a day); no file of the user is ever sent.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod awake_app;
mod blocking;
mod caption_cmd;
#[cfg(windows)]
mod caption_win;
mod data_cmd;
mod lib_auto_cmd;
mod lib_zip_cmd;
mod menu;
mod open;
mod pick;
mod public_cmd;
mod quit_guard;
#[cfg(target_os = "macos")]
mod quit_mac;
mod recent_cmd;
mod selfupdate_app;
mod selfupdate_here;
mod selfupdate_procs;
mod selfupdate_quit;
mod selfupdate_try;
mod selfupdate_wait;
mod smoke;
mod smoke_flow;
mod smoke_quit;
mod startup;
mod update_watch;
mod view_lost_app;
mod web_file_app;
#[cfg(target_os = "linux")]
mod webkit_features;
mod window_keep;
mod window_look_cmd;
mod zoom_app;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mzlab_desktop::dialog;
use mzlab_desktop::download::{self, Policy};
use mzlab_desktop::libraries::{self, Config};
use mzlab_desktop::opening::Pending;
use mzlab_desktop::update::{self, Http, UpdateError};
use mzlab_desktop::{handle_body, State};
use mzlab_desktop::{msstore, release};
use pick::{register, PickedFile};
use serde::Serialize;
use tauri::http::{header, Response};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_dialog::DialogExt;

/// «Scarica mzML»: system save dialog for a converted mzML (by its number); None if the user cancels, otherwise the chosen path.
#[tauri::command]
async fn save_mzml(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    id: u32,
    name: String,
) -> Result<Option<String>, String> {
    // the same dialog saves an mzPeak archive (`rpc_mzpeak.rs`)
    let kind = if name.ends_with(".mzpeak") {
        ("mzPeak", "mzpeak")
    } else {
        ("mzML", "mzML")
    };
    let dlg = app
        .dialog()
        .file()
        .add_filter(kind.0, &[kind.1])
        .set_file_name(name);
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let (st, dest) = (state.inner().clone(), path.clone());
    blocking::blocking(move || st.save_copy(id, &dest))
        .await?
        .map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// «Save mzML files…»: folder dialog, then the ready mzML files go there (None if cancelled, else `{saved, kept, own}`), each under its entry of `names` (route `mzml_names`).
#[tauri::command]
async fn save_mzml_folder(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<State>>,
    names: Option<std::collections::HashMap<String, String>>,
) -> Result<Option<mzlab_desktop::conv_save::Saved>, String> {
    let dlg = dialog::at_desktop(&app);
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let (st, names) = (state.inner().clone(), names.unwrap_or_default());
    blocking::blocking(move || st.conv_save(&path, &names))
        .await?
        .map(Some)
        .map_err(|e| e.to_string())
}

/// Version of this native binary (compared with `desktop_min` of the manifest).
const NATIVE: &str = env!("CARGO_PKG_VERSION");

fn data_dir(app: &AppHandle) -> Result<PathBuf, UpdateError> {
    let d =
        mzlab_desktop::portable::settings_dir(app.path().app_data_dir().ok()).ok_or_else(|| {
            UpdateError {
                key: "update.error.io",
                detail: "Data folder unavailable. Reconnect the drive and retry.".to_string(),
            }
        })?;
    std::fs::create_dir_all(&d).map_err(|e| UpdateError {
        key: "update.error.io",
        detail: e.to_string(),
    })?;
    Ok(d)
}

/// The manifest that came with the binary.
fn embedded_manifest(app: &AppHandle) -> Vec<u8> {
    app.asset_resolver()
        .get(update::MANIFEST.to_string())
        .map(|a| a.bytes.to_vec())
        .unwrap_or_default()
}

fn json_or_error(r: Result<String, UpdateError>) -> String {
    r.unwrap_or_else(|e| e.to_json())
}

fn do_check(app: &AppHandle) -> Result<String, UpdateError> {
    let local = update::local_manifest(&data_dir(app)?, &embedded_manifest(app))?;
    let remote = update::sign::fetch(&Http::new())?;
    serde_json::to_string(&update::check(&local, &remote, NATIVE)).map_err(|e| UpdateError {
        key: "update.error.io",
        detail: e.to_string(),
    })
}

fn do_apply(app: &AppHandle) -> Result<String, UpdateError> {
    let data = data_dir(app)?;
    let local = update::local_manifest(&data, &embedded_manifest(app))?;
    let src = Http::new();
    let remote = update::sign::fetch(&src)?;
    let files = update::apply_refetch(&data, &local, &remote, NATIVE, &src, |p| {
        let _ = app.emit("update-progress", p);
    })?;
    Ok(serde_json::json!({ "status": "ready", "files": files }).to_string())
}

/// Compares the manifest of the site with the app's own (JSON of `update::Check` or `{status:"error", error_key}`).
#[tauri::command]
async fn update_check(app: AppHandle) -> String {
    if msstore::store_install() {
        return msstore::STORE_STATUS.to_string();
    }
    tauri::async_runtime::spawn_blocking(move || json_or_error(do_check(&app)))
        .await
        .unwrap_or_else(|e| {
            UpdateError {
                key: "update.error.io",
                detail: e.to_string(),
            }
            .to_json()
        })
}

/// Downloads and verifies the changed files and swaps the folder; progress as `update-progress` events.
#[tauri::command]
async fn update_apply(app: AppHandle) -> String {
    if msstore::store_install() {
        return msstore::STORE_STATUS.to_string();
    }
    tauri::async_runtime::spawn_blocking(move || json_or_error(do_apply(&app)))
        .await
        .unwrap_or_else(|e| {
            UpdateError {
                key: "update.error.io",
                detail: e.to_string(),
            }
            .to_json()
        })
}

/// Is there a newer stable release of the app? JSON `{status:"newer", version, url}` or `{status:"none"}` (always in a Store install); never an error.
#[tauri::command]
async fn release_check() -> String {
    if msstore::store_install() {
        return r#"{"status":"none"}"#.to_string();
    }
    tauri::async_runtime::spawn_blocking(|| {
        release::check_any(&[release::API_NEW, release::API], env!("CARGO_PKG_VERSION"))
    })
    .await
    .unwrap_or_else(|_| r#"{"status":"none"}"#.to_string())
}

/// Opt-in: is there a build of main newer than this binary? JSON `{status:"newer", commit, date, url}` or `{status:"none"}`; never an error.
#[tauri::command]
async fn build_check() -> String {
    if msstore::store_install() {
        return r#"{"status":"none"}"#.to_string();
    }
    tauri::async_runtime::spawn_blocking(|| {
        release::check_build(release::BUILD_API, release::binary_commit())
    })
    .await
    .unwrap_or_else(|_| r#"{"status":"none"}"#.to_string())
}

#[tauri::command]
fn update_restart(app: AppHandle) {
    mzlab_desktop::crash_note::closed();
    app.restart();
}

/// The folder of the libraries and the switch of the external downloads, as the page shows them in the window «Librerie» and in the settings.
#[derive(Serialize)]
struct LibConfig {
    dir: String,
    default: bool,
    external: bool,
}

fn lib_config(app: &AppHandle, state: &State) -> LibConfig {
    let c = data_dir(app)
        .map(|d| libraries::read_config(&d))
        .unwrap_or_default();
    LibConfig {
        dir: state.libs.root().to_string_lossy().into_owned(),
        default: c.cartella.is_none(),
        external: c.esterne,
    }
}

fn save_config(app: &AppHandle, f: impl FnOnce(&mut Config)) -> Result<(), String> {
    let d = data_dir(app).map_err(|e| e.detail)?;
    let mut c = libraries::read_config(&d);
    f(&mut c);
    libraries::write_config(&d, &c).map_err(|e| e.key.to_string())
}

#[tauri::command]
fn lib_get_config(app: AppHandle, state: tauri::State<'_, Arc<State>>) -> LibConfig {
    lib_config(&app, &state)
}

/// System dialog to choose the folder of the libraries; the path is kept in `config.json`. None if the user cancels.
#[tauri::command]
async fn lib_choose_dir(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
) -> Result<Option<String>, String> {
    let dlg = dialog::at_desktop(&app);
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    let text = path.to_string_lossy().into_owned();
    save_config(&app, |c| c.cartella = Some(text.clone()))?;
    state.libs.set_root(path);
    Ok(Some(text))
}

/// The switch «Scarica librerie pubbliche da fonti esterne» (off until the user turns it on).
#[tauri::command]
fn lib_set_external(app: AppHandle, on: bool) -> Result<bool, String> {
    save_config(&app, |c| c.esterne = on)?;
    Ok(on)
}

/// Set by `lib_cancel`, read between the pieces of a download.
struct Cancel(Arc<AtomicBool>);

fn err_json(key: &str, detail: &str) -> String {
    serde_json::json!({"status": "error", "error_key": key, "detail": detail}).to_string()
}

/// The list of the public packages of the site (a network call, only when the user asks for it).
#[tauri::command]
async fn lib_catalog() -> String {
    tauri::async_runtime::spawn_blocking(|| match download::fetch_catalog_raw(&Http::new()) {
        Ok((_, raw)) => serde_json::json!({"status": "ok", "catalog": raw}).to_string(),
        Err(e) => e.to_json(),
    })
    .await
    .unwrap_or_else(|e| err_json("lib.dl.err.io", &e.to_string()))
}

fn do_download(app: &AppHandle, state: &State, cancel: &AtomicBool, ids: Vec<String>) -> String {
    cancel.store(false, Ordering::Relaxed);
    let src = Http::new();
    let cat = match download::fetch_catalog(&src) {
        Ok(c) => c,
        Err(e) => return e.to_json(),
    };
    let (mut done, mut failed) = (Vec::new(), Vec::new());
    for id in ids {
        let Some(pkg) = cat.libraries.iter().find(|p| p.id == id) else {
            failed.push(
                serde_json::json!({"id": id, "error_key": "lib.dl.err.catalog", "detail": id}),
            );
            continue;
        };
        match download::download_package(&state.libs, &src, pkg, cancel, &mut |p| {
            let _ = app.emit("lib-progress", p);
        }) {
            Ok(()) => done.push(id),
            Err(e) => {
                let stop = e.key == "lib.dl.err.cancelled";
                failed.push(serde_json::json!({"id": id, "error_key": e.key, "detail": e.detail}));
                if stop {
                    break;
                }
            }
        }
    }
    serde_json::json!({"status": "ok", "done": done, "failed": failed}).to_string()
}

/// Downloads and verifies the packages the user ticked; progress as `lib-progress` events.
#[tauri::command]
async fn lib_download(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    cancel: tauri::State<'_, Cancel>,
    ids: Vec<String>,
) -> Result<String, String> {
    let (st, flag) = (state.inner().clone(), cancel.0.clone());
    let hold = mzlab_desktop::busy::downloading();
    tauri::async_runtime::spawn_blocking(move || {
        let _hold = hold;
        do_download(&app, &st, &flag, ids)
    })
    .await
    .map_err(|e| e.to_string())
}

/// An external public source (GNPS, MassBank): ONLY with the switch «Scarica librerie pubbliche da fonti esterne» on, only from the listed hosts.
#[tauri::command]
async fn lib_download_external(
    app: AppHandle,
    state: tauri::State<'_, Arc<State>>,
    cancel: tauri::State<'_, Cancel>,
    id: String,
) -> Result<String, String> {
    let (st, flag, hold) = (
        state.inner().clone(),
        cancel.0.clone(),
        mzlab_desktop::busy::downloading(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        let _hold = hold;
        if !data_dir(&app)
            .map(|d| libraries::read_config(&d).esterne)
            .unwrap_or(false)
        {
            return err_json("lib.dl.err.externalOff", "");
        }
        flag.store(false, Ordering::Relaxed);
        let cat = match download::fetch_catalog(&Http::new()) {
            Ok(c) => c,
            Err(e) => return e.to_json(),
        };
        let Some(ext) = cat.external.iter().find(|e| e.id == id) else {
            return err_json("lib.dl.err.catalog", &id);
        };
        match download::download_external(&st.libs, ext, &Policy::default(), &flag, &mut |p| {
            let _ = app.emit("lib-progress", p);
        }) {
            Ok(sha) => serde_json::json!({"status": "ok", "sha256": sha}).to_string(),
            Err(e) => e.to_json(),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn lib_cancel(cancel: tauri::State<'_, Cancel>) {
    cancel.0.store(true, Ordering::Relaxed);
}

/// One `mzlab://` request, answered by the engine off the thread of the webview.
fn serve(
    state: Arc<State>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    std::thread::spawn(move || {
        let _busy = smoke::Engine::enter();
        let uri = request.uri();
        // only the app's own page: a foreign origin gets a 403 and the route never runs (`links::allow_origin`)
        let Some(allow) = mzlab_desktop::links::allow_origin(
            request
                .headers()
                .get(header::ORIGIN)
                .map(|o| o.to_str().unwrap_or("null")),
        ) else {
            return responder.respond(
                Response::builder()
                    .status(403)
                    .body(Vec::new())
                    .unwrap_or_default(),
            );
        };
        let r = handle_body(
            &state,
            uri.path(),
            uri.query().unwrap_or(""),
            request.body(),
        );
        responder.respond(
            Response::builder()
                .status(r.status)
                .header(header::CONTENT_TYPE, r.content_type)
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, allow)
                .body(r.body)
                .unwrap_or_default(),
        );
    });
}

fn main() {
    mzlab_desktop::panic_exit::install();
    // no window: `mzlab cli ...` (the CLI and the MCP server), or the old copy that a self-update starts to watch the new one
    if let Some(code) = mzlab_desktop::cli_mode::dispatch_env()
        .map(i32::from)
        .or_else(selfupdate_procs::watch_mode)
    {
        std::process::exit(code);
    }
    // portable on Windows: a `webview2` folder beside the program is the web view (for a PC without one); set before any thread starts
    #[cfg(windows)]
    if let Some(d) = mzlab_desktop::portable::runtime() {
        mzlab_desktop::portable::grant_runtime(&d);
        // SAFETY: the program is still single-threaded here, nothing else reads the environment yet
        unsafe { std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", d) };
    }
    #[cfg(target_os = "linux")]
    webkit_features::before_window();
    // an app started from the Finder may hold 256 files: a Flow run needs one per sample
    mzlab_lettori::folder::allow_open_files();
    let state = Arc::new(State::for_app());
    let for_protocol = state.clone();
    let mut ctx = tauri::generate_context!();
    web_file_app::attach(&mut ctx);
    let builder = tauri::Builder::default()
        .plugin(open::single_instance())
        .plugin(tauri_plugin_dialog::init());
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(view_lost_app::on_mac);
    let app = selfupdate_app::register(builder, &mut ctx)
        .manage(state.clone())
        .manage(Pending::default())
        .manage(Cancel(Arc::new(AtomicBool::new(false))))
        .manage(mzlab_desktop::dropped::Dropped::from_env())
        .on_window_event(pick::on_drop)
        .invoke_handler(tauri::generate_handler![
            pick::pick_files,
            lib_auto_cmd::lib_auto_plan,
            lib_zip_cmd::lib_install_zip,
            pick::pick_folder,
            public_cmd::public_list,
            public_cmd::public_open,
            public_cmd::public_stop,
            pick::register_paths,
            recent_cmd::recent_list,
            recent_cmd::recent_open,
            recent_cmd::recent_clear,
            recent_cmd::session_cmd::session_last,
            recent_cmd::session_cmd::session_reopen,
            save_mzml,
            save_mzml_folder,
            update_check,
            update_apply,
            update_restart,
            update_watch::trial_report,
            update_watch::prev_state,
            update_watch::prev_restore,
            release_check,
            build_check,
            selfupdate_app::selfupdate_check,
            selfupdate_app::selfupdate_install,
            selfupdate_app::selfupdate_prefetch,
            selfupdate_wait::selfupdate_install_alone,
            selfupdate_wait::selfupdate_busy,
            selfupdate_wait::selfupdate_install_now,
            selfupdate_wait::selfupdate_install_when_idle,
            selfupdate_wait::selfupdate_wait_cancel,
            selfupdate_app::selfupdate_ok,
            data_cmd::data_choose_dir,
            data_cmd::data_get_dir,
            data_cmd::data_list,
            data_cmd::data_register,
            data_cmd::data_register_folder,
            data_cmd::data_forget,
            lib_get_config,
            lib_choose_dir,
            lib_set_external,
            lib_catalog,
            lib_download,
            lib_download_external,
            lib_cancel,
            open::take_opened,
            open::page_again,
            quit_guard::quit_guard,
            quit_guard::quit_confirmed,
            quit_guard::quit_jobs_ok,
            quit_guard::quit_jobs_ask,
            menu::menu_keys,
            menu::help_keys,
            open::assoc_get,
            open::assoc_answer,
            open::assoc_reset,
            window_look_cmd::window_look,
            smoke::smoke_report,
            smoke::smoke_mark,
            smoke::smoke_caption,
            smoke_quit::smoke_quit,
            caption_cmd::caption_place,
            caption_cmd::caption_menu,
            zoom_app::ui_zoom,
            startup::export_saved_app::export_reveal,
            view_lost_app::view_back,
            view_lost_app::page_missing,
            view_lost_app::crash_notes
        ])
        .setup(startup::setup)
        .register_asynchronous_uri_scheme_protocol("mzlab", move |_ctx, request, responder| {
            let state = for_protocol.clone();
            // the engine can take long on a big file: never on the thread of the webview
            serve(state, request, responder);
        })
        .build(ctx)
        .expect("mzlab: the window could not start");
    app.run(move |handle, event| {
        open::run_event(handle, &event);
        window_keep::run_event(handle, &event);
        if !quit_guard::run_event(handle, &event) {
            selfupdate_quit::run_event(handle, &event);
        }
        if let RunEvent::Exit = event {
            state.cleanup();
            mzlab_desktop::crash_note::closed();
        }
    });
}
