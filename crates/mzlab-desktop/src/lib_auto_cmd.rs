//! The weekly update of the installed library packages (LIB-UPDATE-AUTO): the page asks `lib_auto_plan` when the Libraries window has its catalog, and downloads the
//! packages it names with `lib_download` (so `download_package`, with all its checks). There is no switch: the update is always on. Rules: `download/auto.rs`.

use std::sync::Arc;

use mzlab_desktop::download::auto;
use mzlab_desktop::update::Http;
use mzlab_desktop::State;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// `{status:"ok", skipped, ids, removed}`: why nothing is to be done (or empty) and the packages to download again.
#[tauri::command]
pub(crate) async fn lib_auto_plan(state: tauri::State<'_, Arc<State>>) -> Result<String, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut v =
            serde_json::to_value(auto::plan(&st.libs, &Http::new(), now_ms())).unwrap_or_default();
        v["status"] = "ok".into();
        v.to_string()
    })
    .await
    .map_err(|e| e.to_string())
}
