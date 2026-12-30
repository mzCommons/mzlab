//! The table's side of the UV-Vis slot of the feature view (`feature-uv/1`): the query of one row for `mzlab_core::uvfeat`, the table read as the views of `core` read it.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;
use mzlab_feat::samples;
use mzlab_feat::store::read_table_from;

/// The query of the UV-Vis slot of the row with `id` (`mzlab_feat::uvquery`): its time and the rows that may co-elute. The samples are put in the order of the files of
/// the table by source identity and must be one per file (`error.badView`), as in `core`.
pub fn uv_query_json<R: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    id: u32,
) -> Result<String> {
    let (t, meta) = read_table_from(r, size)?;
    let text = super::pol::ordered(samples_json, &meta)?;
    let s = samples::from_json(text.as_bytes())?;
    if s.len() != t.n_files {
        return Err(Error::new("error.badView"));
    }
    mzlab_feat::uvquery::uv_query(&t, &s, id)
}
