//! The spectra of an isotope batch over the rows of a feature table (`ion fit`, ISO-FIT-TABLE): the table read as the views of `core` read it, the MS1 at
//! the apex of each row in each file from the `.mzidx` of the series. One function for the site (`table_row_iso_spectra`), the app and the CLI.

use super::core::load_with_look;
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

/// The spectra of an isotope batch over the rows `ids` (empty = every row): `{"spectra":[..]}`, the MS1 at the apex of each row in each file with a peak,
/// labelled `row id · file` (`mzlab_feat::rowset::iso_spectra`). With `formula`, `adduct` and the other members of `ion fit` it is its request.
pub fn row_iso_spectra_text<R: ReadAt, I: ReadAt>(
    r: &mut R,
    size: u64,
    samples_json: &str,
    ids: &[u32],
    open: impl FnMut(usize) -> Result<Index<I>>,
) -> Result<String> {
    let (t, s, look) = load_with_look(r, size, samples_json, 0.0)?;
    mzlab_feat::rowset::iso_spectra(&t, &s, ids, open, look)
}
