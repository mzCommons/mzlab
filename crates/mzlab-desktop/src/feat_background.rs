//! `feat/table` `background`: the `background/1` of the held table (`mzlab_feat::background`), the bytes of `table.background` in `flow run` and in the page's `flowtab` `.wasm`.
//! The lists are the file the site serves, embedded; `samples` (the `samples/1` of the session, empty = no blank rule) gives the blank fold,
//! `spectra` (the MGF of the best MS2 of the rows, empty = none) the fragment evidence.

use mzlab_core::error::Result;
use serde_json::Value;

/// The lab list of background ions (one file for the page and the program).
const LISTS: &[u8] = include_bytes!("../../../mzlab/web/contaminanti.json");

pub(crate) fn text(table: &[u8], p: &Value) -> Result<String> {
    let samples = p["samples"].as_str().unwrap_or("");
    let spectra = p["spectra"].as_str().unwrap_or("").as_bytes();
    mzlab_feat::background::background_text_full(
        &[],
        table,
        samples.as_bytes(),
        LISTS,
        None,
        &[],
        spectra,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No table is an engine error with its key, never a panic.
    #[test]
    fn a_table_that_is_not_a_table_is_refused() {
        assert!(text(b"not a table", &serde_json::json!({})).is_err());
    }
}
