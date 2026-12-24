//! Drift of the RT between the files of a series: the anchors that each file offers for its measure (`params::Estimate`).

use mzlab_core::json::{round, Out};

use crate::table::FileFeatures;

/// Anchors a file offers for the RT drift between files: its strongest features.
const ANCHORS: usize = 40;

/// `"anchors":[[mz, rt, height], ...]`: the strongest features of the file (apex RT in minutes), the evidence the drift between files is measured on.
pub fn anchors_json<'a>(o: &'a mut Out, f: &FileFeatures) -> &'a mut Out {
    o.raw(",\"anchors\":[");
    for (k, i) in crate::params::strongest(f, ANCHORS).into_iter().enumerate() {
        o.raw(if k > 0 { ",[" } else { "[" })
            .num(round(f.mz[i], 5))
            .raw(",")
            .num(round(f64::from(f.rt[i]), 4))
            .raw(",")
            .num(round(f64::from(f.height[i]), 0))
            .raw("]");
    }
    o.raw("]")
}
