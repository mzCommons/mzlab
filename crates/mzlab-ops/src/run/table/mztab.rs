//! `export.mztab` with the evidence section: the table file of `core::table_file_to` with the library hits and the levels of the plan. Called by `flow run`
//! (`mzlab-cli`) and by the `table` `.wasm` of the site.

use super::core::{ctx, load, view_of};
use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_feat::export_mztab_evidence::Files;

/// `export.mztab` with the library hits and the levels of the plan (`export_mztab_evidence`), in pieces through `emit`; `kind` is `mztab` or `mztab_state`.
/// Without those files the bytes are the ones of `table_file_to`.
#[allow(clippy::too_many_arguments)]
pub fn mztab_file_to<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    spec: &str,
    table_sha256: &str,
    polarity: i32,
    kind: &str,
    files: &Files,
    emit: &mut dyn FnMut(&str),
) -> Result<()> {
    let (t, s) = load(r, size, samples_json)?;
    let v = view_of(&t, &s, spec)?;
    let c = ctx(&t, &s, v.as_ref(), table_sha256, polarity);
    mzlab_feat::export_mztab::mztab_evidence_to(&c, kind == "mztab_state", files, emit)
}
