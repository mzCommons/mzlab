//! The folder of the data pointed at by the user (desktop app): the list is the ONE scan of the CLI (`mzlab_cli::folder_cmd`, `mzlab-cli file list`): the compatible
//! files and the folder datasets (.D, .d, Waters .raw) as one row each, like `CartPP.collect` of the page. Only paths relative to the folder travel to the page;
//! `resolve` turns one back into a real path and refuses `..` and absolute paths.

use std::path::{Path, PathBuf};

pub use mzlab_cli::folder_cmd::Item;

/// The rows of the list as the page reads them (`folder/1` items).
pub fn list(root: &Path) -> Vec<serde_json::Value> {
    mzlab_cli::folder_cmd::picked_item(root)
        .map(|item| vec![item])
        .unwrap_or_else(|| mzlab_cli::folder_cmd::list(root))
        .iter()
        .filter_map(|i| serde_json::from_str(&i.to_json()).ok())
        .collect()
}

/// A path of the list as a real path inside `root` (the page has its text: `path_text`); None for `..`, an absolute path or an empty one.
pub fn resolve(root: &Path, rel: &str) -> Option<PathBuf> {
    if rel == "." {
        return mzlab_cli::folder_cmd::picked_kind(root).map(|_| root.to_path_buf());
    }
    mzlab_cli::folder_cmd::resolve(root, rel).map(crate::path_text::real)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn direct_pick_preserves_run_and_rejects_traversal() {
        let t = tempfile::tempdir().unwrap();
        let parent = t.path().join("batch.D");
        for (name, member, kind) in [
            ("Alpha.D", "AcqData/MSScan.bin", "d"),
            ("Bravo.raw", "_FUNC001.DAT", "waters-raw"),
        ] {
            let root = parent.join(name);
            let file = root.join(member);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"sample").unwrap();
            let rows = list(&root);
            assert_eq!(rows.len(), 1);
            let row = &rows[0];
            assert_eq!(row["path"], ".");
            assert_eq!(row["name"], name);
            assert_eq!(row["bundle"], kind);
            assert_eq!(row["size"], 6);
            assert_eq!(resolve(&root, "."), Some(root.clone()));
            for invalid in ["", "..", "../other", "/absolute"] {
                assert!(resolve(&root, invalid).is_none());
            }
        }
        let rows = list(&parent);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["path"], "Alpha.D");
        assert_eq!(rows[1]["path"], "Bravo.raw");
        assert!(resolve(&parent, ".").is_none());
        assert!(resolve(t.path(), ".").is_none());
    }
}
