//! Shared: the campaign folders under a folder.

use std::path::{Path, PathBuf};

pub fn find_campaigns(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if dir.join("campaign.toml").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut subs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && !p
                        .file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            })
            .collect();
        subs.sort();
        subs.iter().for_each(|s| find_campaigns(s, depth - 1, out));
    }
}
