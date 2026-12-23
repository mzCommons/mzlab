//! The window and the polarity of the traces of a row (`row_traces/2`): read from the recipe text stored in the table, so a unit-resolution table draws its XIC
//! in Da and a table detected in negative mode draws the negative scans.
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Out;

/// The MS1 section a trace reads and its polarity: the one the table was detected in (`want`), else the first the file has, positive before negative.
pub(crate) fn section_pol<R: ReadAt>(
    index: &mut Index<R>,
    level: u8,
    want: Option<i8>,
) -> Option<(usize, i8)> {
    let order = want.map_or([1i8, -1].to_vec(), |p| vec![p]);
    order.into_iter().find_map(|p| {
        let si = match level {
            1 => index.survey_of(Some(p)),
            _ => index.section_of(level, Some(p)),
        };
        si.map(|si| (si, p))
    })
}

/// The window and the polarity of the traces of a table: `tol` is ppm if positive and minus Da if negative (`axis::half`), `pol` the polarity it was detected in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub tol: f64,
    pub pol: Option<i8>,
}

/// The default window of the XIC at high resolution, ppm: the window of the summaries of the row (`rowmeta::WINDOW_PPM`), so the chart and the numbers beside it
/// describe the same peak (it was 5 ppm, and an ion that wanders 8 ppm showed a thin XIC beside a full summary).
pub const DEFAULT_PPM: f64 = crate::rowmeta::WINDOW_PPM;

/// The `Look` of a table from the `recipe` text of its meta: `ppm` asked (positive ppm, negative Da) wins; `0` or a value that is not finite asks for the window of the
/// table, which is the Da of the alignment on a unit-resolution table and `DEFAULT_PPM` on the other.
pub fn look(recipe: &str, ppm: f64) -> Look {
    let tol = if ppm.is_finite() && ppm != 0.0 {
        ppm
    } else {
        crate::recipe::unit_window_text(recipe).unwrap_or(DEFAULT_PPM)
    };
    Look {
        tol,
        pol: crate::recipe::polarity_text(recipe),
    }
}

/// The head of `row_traces/2` up to the opening of `xic`: the window as asked (`ppm`, signed) and named (`window`).
pub(crate) fn head(o: &mut Out, schema: &str, id: u32, mz: f64, look: Look) {
    o.raw("{\"schema\":")
        .str(schema)
        .raw(",\"id\":")
        .int(i64::from(id))
        .raw(",\"mz\":")
        .num(mz)
        .raw(",\"ppm\":")
        .num(look.tol)
        .raw(",\"window\":{\"value\":")
        .num(look.tol.abs())
        .raw(",\"unit\":")
        .str(if look.tol < 0.0 { "Da" } else { "ppm" })
        .raw("},\"xic\":[");
}
