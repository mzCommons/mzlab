//! The ions of the MS2 of the parent that `tp.fragscan` looks for when the plan writes none: the strongest peaks of its level-2 spectra in the infusion
//! (`parent.msn` of the meta of a `.mzfeat`, `parentmsn/1`). Plain reading of the table, so the site (`hr` .wasm), the app and the CLI give the same ions.

use mzlab_core::json::{round, Value};

/// Peaks of two spectra are the same peak inside this tolerance (ppm).
const PPM: f64 = 5.0;
/// The ions of `ions_of`: the precursor of the spectrum is the parent ion inside this (Da), the peak is at least this share of the base peak (percent), nothing
/// within this (Da) of the precursor, and at most this many.
const PRECURSOR_DA: f64 = 0.02;
const ION_MIN_REL: f64 = 5.0;
const NEAR_PRECURSOR: f64 = 1.5;
const ION_TOP: usize = 12;

/// The ions of the MS2 of the parent that `tp.fragscan` looks for when the plan writes none: peaks of the level-2 spectra of the infusion whose precursor is the
/// ion of the parent (within `PRECURSOR_DA`), at the highest share each has in any of them, at least `ION_MIN_REL` percent of the base peak and under the precursor
/// (nothing within `NEAR_PRECURSOR` of it: its isotopes are no fragment). The `ION_TOP` strongest, in order of m/z, to five decimals. Empty without such a spectrum.
pub fn ions_of(meta: &Value, parent_mz: f64) -> Vec<f64> {
    let list = meta
        .get("interp")
        .and_then(|i| i.get("parent"))
        .and_then(|p| p.get("msn"))
        .map_or(&[][..], Value::arr);
    let mut best: Vec<(f64, f64)> = Vec::new();
    for s in list.iter().filter(|s| {
        s.get("level").and_then(Value::f64) == Some(2.0)
            && s.get("precursor_mz")
                .and_then(Value::f64)
                .is_some_and(|p| (p - parent_mz).abs() <= PRECURSOR_DA)
    }) {
        for pk in s.get("peaks").map_or(&[][..], Value::arr) {
            let (Some(mz), Some(rel)) = (
                pk.arr().first().and_then(Value::f64),
                pk.arr().get(1).and_then(Value::f64),
            ) else {
                continue;
            };
            if rel < ION_MIN_REL || mz >= parent_mz - NEAR_PRECURSOR {
                continue;
            }
            match best
                .iter_mut()
                .find(|b| (b.0 - mz).abs() <= PPM * 1e-6 * mz)
            {
                Some(b) => b.1 = b.1.max(rel),
                None => best.push((mz, rel)),
            }
        }
    }
    mzlab_core::sortc::slice_by(&mut best, |a, b| {
        b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0))
    });
    best.truncate(ION_TOP);
    let mut ions: Vec<f64> = best.iter().map(|b| round(b.0, 5)).collect();
    mzlab_core::sortc::slice_by(&mut ions, |a, b| a.total_cmp(b));
    ions
}

/// `ions_of` for the bytes of a `.mzfeat`, as the comma list `raw ms2 parent --ions` reads; the error says there is no spectrum of this parent in the table.
pub fn ions_text_of_table(bytes: &[u8], parent_mz: f64) -> mzlab_core::error::Result<String> {
    let (meta, _, _) = crate::store::read_meta_mz_rt(bytes)?;
    let ions = ions_of(&meta, parent_mz);
    if ions.is_empty() {
        return Err(mzlab_core::error::Error::new("err.raw.ms2.param")
            .with("name", "table")
            .with("value", "no MSn spectrum of the parent"));
    }
    Ok(ions
        .iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(","))
}

#[cfg(test)]
#[path = "parent_ions_tests.rs"]
mod tests;
