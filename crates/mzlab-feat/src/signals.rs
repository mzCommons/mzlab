//! The strongest signals of one detected file (`signals/1`), for a drawing of a run that is still going on: four columns of the `.mzfeatf`, read by offsets.
//! The page (`flow_signals` of the `.wasm`), the app (`flow/batch/signals`) and `mzlab-cli flow signals` give this text.

use crate::sortc::SortC;
use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::jsonb::{floats, text, write, Obj};

use crate::store_read::{open, origin_from_meta};

/// The signals given when the caller names no number.
pub const MOST: usize = 400;

/// `v` with `places` decimals.
fn round(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v * k).round() / k
}

/// The `most` signals of the `.mzfeatf` `r` with the largest area, in the order of their time, and how many the file has.
/// Signals with one area keep the order of the file, so the same file always gives the same text.
pub fn signals_json(r: &mut dyn ReadAt, size: u64, most: usize) -> Result<String> {
    let o = open(r, size, "file")?;
    let mz = o.col(r, size, "mz", "f64", None, f64::from_le_bytes)?;
    let rt = o.col(r, size, "rt", "f32", None, f32::from_le_bytes)?;
    let area = o.col(r, size, "area", "f64", None, f64::from_le_bytes)?;
    if rt.len() != mz.len() || area.len() != mz.len() {
        return Err(crate::store_base::bad());
    }
    let mut ix: Vec<usize> = (0..mz.len()).collect();
    ix.sortc_by(|&a, &b| area[b].total_cmp(&area[a]));
    ix.truncate(most);
    ix.sortc_by(|&a, &b| rt[a].total_cmp(&rt[b]));
    // whole numbers from 100 up; under it as many decimals as a height has
    let tallest = ix.iter().fold(0.0, |m, &i| area[i].max(m));
    let places = if tallest < 100.0 {
        mzlab_core::smallint::shown_decimals(&[tallest])
    } else {
        0
    };
    let pick = |f: &dyn Fn(usize) -> f64| floats(&ix.iter().map(|&i| f(i)).collect::<Vec<_>>());
    let file = origin_from_meta(&o.meta).inputs.into_iter().next();
    let doc = Obj::new()
        .put("schema", text("signals/1"))
        .put("file", text(&file.map_or(String::new(), |f| f.0)))
        .i("count", mz.len() as i64)
        .put("mz", pick(&|i| round(mz[i], 5)))
        .put("rt", pick(&|i| round(f64::from(rt[i]), 4)))
        .put("area", pick(&|i| round(area[i], places as i32)));
    Ok(write(&doc.done()))
}

#[cfg(test)]
#[path = "signals_tests.rs"]
mod tests;
