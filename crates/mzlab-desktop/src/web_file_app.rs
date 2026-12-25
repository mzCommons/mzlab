//! The page of the window: `web.pack` (`web_file.rs`) behind the `Assets` of Tauri, which has no page of its own (`frontendDist` is null).

use std::borrow::Cow;

use mzlab_desktop::web_file::WebFile;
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

/// The file of the bundle: the two programs of a Mac app share it.
#[cfg(target_os = "macos")]
fn page() -> std::io::Result<WebFile> {
    let exe = std::env::current_exe()?.canonicalize()?;
    WebFile::open(&mzlab_desktop::web_file::beside(&exe).unwrap_or_default())
}

/// Compiled in: the program is one file (portable zip, Microsoft Store). `build.rs` puts it there; empty when `prepare.py` was not run.
#[cfg(not(target_os = "macos"))]
fn page() -> std::io::Result<WebFile> {
    static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/web.pack"));
    WebFile::read(Box::new(PACK))
}

/// Without a page there is no window to show: the program says why and ends (exit 1).
pub fn attach<R: Runtime>(ctx: &mut Context<R>) {
    match page() {
        Ok(p) => drop(ctx.set_assets(Box::new(Page(p)))),
        Err(e) => {
            eprintln!("mzLab: the page of the app cannot be read ({e}). Install mzLab again.");
            std::process::exit(1);
        }
    }
}
