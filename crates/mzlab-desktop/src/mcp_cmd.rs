//! Commands of the window «Use mzLab in an AI app» (`ai-apps.js`): the AI apps of this computer, the one folder they may use, connect and disconnect.
//! The work is `mzlab_cli::cmd::mcp::apps`, the same as `mzlab-cli mcp --apps`; here are only the folder dialog, the remembered folder and the opening
//! of the extension file, which Claude Desktop installs after asking the person.

use mzlab_cli::cmd::mcp::apps;
use mzlab_core::error::Error;
use mzlab_desktop::{dialog, libraries, links};
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::blocking::blocking;
use crate::{data_dir, save_config};

/// An error as the page reads it: its key and parameters.
fn told(e: &Error) -> Value {
    let p: serde_json::Map<String, Value> = e
        .params
        .iter()
        .map(|(k, v)| (k.to_string(), json!(v.to_string())))
        .collect();
    json!({ "key": e.key.to_string(), "params": p })
}

fn plain(text: String) -> Value {
    json!({ "key": "err.mcp.apps.file", "params": { "file": "mzLab", "why": text } })
}

fn root(app: &AppHandle) -> Option<String> {
    let d = data_dir(app).ok()?;
    let r = libraries::read_config(&d).ai_root?;
    std::path::Path::new(&r).is_dir().then_some(r)
}

fn state(app: &AppHandle) -> Result<Value, Value> {
    let root = root(app);
    let home = apps::home().map_err(|e| told(&e))?;
    let list = apps::list_json(&apps::list(&home, root.as_deref()));
    let mut v: Value = serde_json::from_str(&list).map_err(|e| plain(e.to_string()))?;
    v["root"] = json!(root);
    Ok(v)
}

/// The apps found, connected and last used (`mcp-apps/1`), and the folder chosen for them.
#[tauri::command]
pub(crate) async fn mcp_apps(app: AppHandle) -> Result<Value, Value> {
    blocking(move || state(&app)).await.map_err(plain)?
}

/// The system dialog for the folder of the AI apps; the state after it, unchanged when the user cancels.
#[tauri::command]
pub(crate) async fn mcp_choose_dir(app: AppHandle) -> Result<Value, Value> {
    let dlg = dialog::at_desktop(&app);
    blocking(move || {
        if let Some(p) = dlg.blocking_pick_folder().and_then(|f| f.into_path().ok()) {
            let p = p.to_string_lossy().into_owned();
            save_config(&app, |c| c.ai_root = Some(p)).map_err(plain)?;
        }
        state(&app)
    })
    .await
    .map_err(plain)?
}

/// Connects (`on`) or disconnects the app `id`, then gives the state.
#[tauri::command]
pub(crate) async fn mcp_connect(app: AppHandle, id: String, on: bool) -> Result<Value, Value> {
    blocking(move || {
        let home = apps::home().map_err(|e| told(&e))?;
        if !on {
            apps::disconnect(&home, &id, false).map_err(|e| told(&e))?;
            return state(&app);
        }
        let root = root(&app).ok_or_else(|| told(&Error::new("err.mcp.apps.folder")))?;
        let ask = apps::Ask {
            root,
            share: "summary".into(),
            peaks: false,
        };
        // the server is this program: it needs `cli` first
        mzlab_cli::entry::via_app();
        let folder = data_dir(&app).map_err(|e| plain(e.detail))?;
        let done = apps::connect(&home, &id, &ask, &folder, false).map_err(|e| told(&e))?;
        if id == "claude" {
            links::open_file(&done.file).map_err(|e| plain(e.to_string()))?;
        }
        state(&app)
    })
    .await
    .map_err(plain)?
}
