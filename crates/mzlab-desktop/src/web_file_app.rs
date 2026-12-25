//! The page read from `web.pack` when the program was compiled without one (macOS, `tauri.macos.conf.json`): `web_file.rs` behind the `Assets` of Tauri.

use std::borrow::Cow;

use mzlab_desktop::web_file::{self, WebFile};
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{Assets, Context, Runtime};

struct Page(WebFile);

impl<R: Runtime> Assets<R> for Page {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        self.0.get(key.as_ref()).map(Cow::Owned)
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(
            self.0
                .names()
                .filter_map(|n| Some((Cow::Borrowed(n), Cow::Owned(self.0.get(n)?)))),
        )
    }

    /// The page carries its own hashes in the CSP of index.html (`dangerousDisableAssetCspModification`).
    fn csp_hashes(&self, _: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

/// Without a page there is no window to show: the program says why and ends (exit 1).
pub fn attach<R: Runtime>(ctx: &mut Context<R>) {
    if ctx.assets().iter().next().is_some() {
        return;
    }
    let page = std::env::current_exe()
        .and_then(|e| e.canonicalize())
        .and_then(|e| WebFile::open(&web_file::beside(&e).unwrap_or_default()));
    match page {
        Ok(p) => drop(ctx.set_assets(Box::new(Page(p)))),
        Err(e) => {
            eprintln!("mzLab: the page of the app cannot be read ({e}). Install mzLab again.");
            std::process::exit(1);
        }
    }
}
