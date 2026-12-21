//! The folder of the open files for «Group by» → Folder: only the native side knows the paths, so it adds them to the question of the page
//! (`lr_samples`, cop `variables`); the answer holds the short names of the folders, the page never sees a path.

use mzlab_core::Result;
use serde_json::Value;

use crate::engine::State;

impl State {
    /// `body` of `variables` with the `folder` of every file of the store; a file the app made itself (converted, sent as bytes) has none.
    pub(crate) fn with_folders(&self, body: &str) -> Result<String> {
        let Ok(mut v) = serde_json::from_str::<Value>(body) else {
            return Ok(body.to_string()); // the engine words the error
        };
        let mut store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let own = store.own_dir()?;
        for f in v["files"].as_array_mut().into_iter().flatten() {
            let Some(e) = f["name"].as_str().and_then(|n| store.get(n)) else {
                continue;
            };
            if e.path.starts_with(&own) || self.is_temp(&e.path) {
                continue;
            }
            if let Some(d) = e.path.parent() {
                f["folder"] = Value::String(d.to_string_lossy().into_owned());
            }
        }
        Ok(v.to_string())
    }
}

#[cfg(test)]
#[path = "folder_facts_tests.rs"]
mod tests;
