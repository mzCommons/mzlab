//! The `bands` member of a file's `estimates/1`: the features of the file cut into m/z bands of `width` Da, with the count and the median height of each.
//! On a blank this is the level of the background per mass range (a noisy low band shows as a high median); the aggregate over the blank files is
//! `mzlab_core::estimates_blank`. Evidence only: nothing here sets a parameter.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{round, Out};

use crate::axis::{estimate_defect, MassAxis};
use crate::params::{estimate, example, example_picks, median, preview_json};
use crate::table::FileFeatures;
use crate::trace::Params;

/// Default band width, Da (`band_width` of `features.estimate`).
pub const BAND_WIDTH: f64 = 50.0;

/// `"bands":{"width", "rows":[[lo, features, median height], ...]}`, bands in m/z order; a band with no feature has no row.
pub fn bands_json(f: &FileFeatures, width: f64) -> String {
    let w = if width.is_finite() && width > 0.0 {
        width
    } else {
        BAND_WIDTH
    };
    let mut by: std::collections::BTreeMap<i64, Vec<f64>> = std::collections::BTreeMap::new();
    for (mz, h) in f.mz.iter().zip(&f.height) {
        by.entry((mz / w).floor() as i64)
            .or_default()
            .push(f64::from(*h));
    }
    let mut o = Out::default();
    o.raw("{\"width\":").num(w).raw(",\"rows\":[");
    for (k, (b, mut hs)) in by.into_iter().enumerate() {
        o.raw(if k > 0 { ",[" } else { "[" })
            .num(round(b as f64 * w, 4))
            .raw(",")
            .int(hs.len() as i64)
            .raw(",")
            .num(round(median(&mut hs), 0))
            .raw("]");
    }
    o.raw("]}");
    o.0
}

/// The preview of one file (detection with `p`, the estimates, three example traces) and, with a `width`, the `bands` member added at the end of the object.
pub fn preview_banded<R: ReadAt>(
    index: &mut Index<R>,
    p: &Params,
    width: Option<f64>,
) -> Result<String> {
    let mut p = p.clone();
    if let (MassAxis::Da { .. }, Some(si)) = (p.axis, index.survey_of(p.polarity))
        && let Some(defect) = estimate_defect(index, si, p.floor)?
    {
        p.axis = MassAxis::Da { defect };
    }
    let p = &p;
    let f = crate::detect_route::detect(index, p)?;
    let est = estimate(index, p, &f)?;
    let mut ex = Vec::new();
    for i in example_picks(&f) {
        ex.extend(example(index, p, &f, i)?);
    }
    let text = preview_json(&est, &f, &ex);
    Ok(match (width, text.strip_suffix('}')) {
        (Some(w), Some(body)) => format!("{body},\"bands\":{}}}", bands_json(&f, w)),
        _ => text,
    })
}
