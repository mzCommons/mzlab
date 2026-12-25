//! The ceiling of the engine's cache in the app: the maps, tables and blocks the routes keep for the files already looked at, all read again from the
//! indexes when asked (`mzlab_core::routes::trim_cache`, same answers). The site empties it after every answer (`mzlab-wasm/src/cache.rs`); without the
//! same step every file opened on the map stayed in memory for the whole session, some tens of MB each.

use std::sync::OnceLock;

use crate::rpc::Eng;

const MB: f64 = 1048576.0;

/// Bytes of cache for a budget of `auto_mb` (a quarter of the memory of the computer): a quarter of it, from 256 MB to the 512 MB of the site. A table of
/// scans is at most 64 MB, so the smallest ceiling still holds the maps of the files compared on one screen.
fn cap_of(auto_mb: f64) -> usize {
    ((auto_mb / 4.0).clamp(256.0, 512.0) * MB) as usize
}

fn cap() -> usize {
    static CAP: OnceLock<usize> = OnceLock::new();
    *CAP.get_or_init(|| cap_of(crate::ram::native_budget_mb()))
}

/// Drops the entries used longest ago until the cache fits; called after every answer of the engine.
pub(crate) fn trim(eng: &mut Eng) {
    let cap = eng.cache_cap.unwrap_or_else(cap);
    mzlab_core::routes::trim_cache(&mut eng.idx, cap);
}

#[cfg(test)]
#[path = "engine_cache_tests.rs"]
mod tests;
