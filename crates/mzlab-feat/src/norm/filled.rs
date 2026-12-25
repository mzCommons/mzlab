//! The files whose internal standard has no peak of its own: the gap filling gave the cell the area of whatever the trace holds there, and the factor of
//! the file comes from it. The values stay (a weak or late peak is a real one); the counts name each file with how far its standard is from the median.

use mzlab_core::json::{parse, Out, Value};

use crate::aligned::{Aligned, CELL_FILLED};
use crate::samples::Sample;

/// The files listed; the total counts all of them.
const CAP: usize = 200;

/// The `istd_filled` object of the counts, `None` when every standard was found in every file it scales. `stds`: per standard its row and one factor per
/// file. `ratio` is the area of the standard in the file over its median (1 / factor): a value far from 1 says the area is not the standard.
pub(crate) fn to_json(t: &Aligned, samples: &[Sample], stds: &[(usize, &[f64])]) -> Option<String> {
    let mut found = Vec::new();
    for &(row, factors) in stds {
        let filled = |&k: &usize| t.state[t.cell(row, k)] == CELL_FILLED && factors[k].is_finite();
        found.extend(
            (0..t.n_files)
                .filter(filled)
                .map(|k| (row, k, 1.0 / factors[k])),
        );
    }
    if found.is_empty() {
        return None;
    }
    let mut j = Out::default();
    j.raw("{\"total\":")
        .int(found.len() as i64)
        .raw(",\"files\":[");
    for (n, &(row, k, ratio)) in found.iter().take(CAP).enumerate() {
        j.raw(if n > 0 { ",{\"id\":" } else { "{\"id\":" });
        j.int(i64::from(t.id(row)))
            .raw(",\"file\":")
            .str(&samples[k].file);
        j.raw(",\"ratio\":").num(ratio).raw("}");
    }
    j.raw("]}");
    Some(j.0)
}

/// The `warn.*` keys a `view/1` text earns, the step still `ok`: `flow run` and the browser (`table_view_warnings`) both call this.
pub fn warnings(view: &str) -> Vec<String> {
    let doc = parse(view.as_bytes()).ok();
    let filled = (doc.as_ref())
        .and_then(|d| d.get("counts"))
        .and_then(|c| c.get("istd_filled"))
        .is_some_and(|f: &Value| f.get("total").is_some());
    Vec::from_iter(filled.then(|| "warn.flow.filter.istdFilled".to_string()))
}
