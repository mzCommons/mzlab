//! Packed manifest/blob helpers for `export.annotations@1` (shared between WASM and `flow_export_annot`).

use super::{export_made, num, text, Inputs, Named, Params};
use mzlab_core::error::{Error, Result};
use mzlab_core::json;

/// The files the page packs as `manifest` (a JSON list of `{"port","name","len"}`) over the concatenated bytes `blob`: port, name and bytes of each.
pub fn unpack<'a>(manifest: &str, blob: &'a [u8]) -> Result<Vec<(String, String, &'a [u8])>> {
    let bad = || Error::new("err.flow.annotations.manifest");
    let list = json::parse(manifest.as_bytes())?;
    let (mut at, mut files) = (0usize, Vec::new());
    for f in list.arr() {
        let len = num(f, "len").ok_or_else(bad)? as usize;
        let bytes = at
            .checked_add(len)
            .and_then(|end| blob.get(at..end))
            .ok_or_else(bad)?;
        files.push((text(f, "port"), text(f, "name"), bytes));
        at += len;
    }
    Ok(files)
}

/// The CSV text for the page: `params_json` (the resolved parameters), the table, and the other files packed as `manifest` (a JSON list of `{"port","name","len"}`, ports `candidates`,
/// `screen`, `formulas`, `annot`) over the concatenated bytes `blob`, so that the names reach `source_file` as they do in `flow run`.
pub fn export_text_packed(
    params_json: &str,
    table: &[u8],
    manifest: &str,
    blob: &[u8],
) -> Result<String> {
    let params = Params::from_params(&crate::flow_ms2::json_params(params_json)?);
    let files = unpack(manifest, blob)?;
    let of = |port: &str| -> Vec<Named> {
        files
            .iter()
            .filter(|f| f.0 == port)
            .map(|f| (f.1.as_str(), f.2))
            .collect()
    };
    let (candidates, screen, formulas, annot) =
        (of("candidates"), of("screen"), of("formulas"), of("annot"));
    let inputs = Inputs {
        table,
        candidates: &candidates,
        screen: &screen,
        formulas: &formulas,
        annot: annot.first().copied(),
    };
    Ok(export_made(&params, &inputs)?.csv)
}
