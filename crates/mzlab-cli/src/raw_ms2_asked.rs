//! The part of the provenance of `raw ms2` that says what `find` and `checks` were asked.

use std::path::Path;

use mzlab_core::error::Result;
use mzlab_core::json::Out;
use mzlab_core::rawms2::Ask;

use crate::extract;

/// The flags that become keys of the route question, in the order they are written.
pub(super) const FLAG_KEYS: [(&str, &str); 17] = [
    ("--rt", "rt"),
    ("--tol", "tol"),
    ("--ppm", "ppm"),
    ("--precursor", "precursor"),
    ("--ce", "ce"),
    ("--top", "top"),
    ("--bin", "bin"),
    ("--product", "product"),
    ("--da", "da"),
    ("--ion", "ion"),
    ("--loss", "loss"),
    ("--formula", "formula"),
    ("--at", "at"),
    ("--parent", "parent"),
    ("--ions", "ions"),
    ("--alpha", "alpha"),
    ("--min-rel", "min_rel"),
];

/// The `(precursor, rt)` of every MS2 scan of the reference run of `parent`.
pub(super) fn reference_seen(f: &Path, pol: Option<i8>) -> Result<Vec<(f64, f64)>> {
    extract::with_tmp("rawref", |tmp| {
        let mut r = extract::open_sample(f, None, tmp)?;
        r.routes.pol = pol;
        r.routes.ms2_seen()
    })
}

/// The `find` and `checks` members of `provenance.params`: the targets of `find`, the ion formulas of `checks`, `null` for the other operations.
pub(super) fn find_checks_json(o: &mut Out, k: &Ask) {
    o.raw(",\"find\":");
    match &k.find {
        Some(f) => o
            .raw("{\"frag\":")
            .floats(&f.frag)
            .raw(",\"loss\":")
            .floats(&f.loss)
            .raw(",\"min_rel\":")
            .num(f.min_rel)
            .raw("}"),
        None => o.raw("null"),
    };
    o.raw(",\"parent\":");
    match &k.parent {
        Some(p) => o
            .raw("{\"mz\":")
            .num(p.mz)
            .raw(",\"ions\":")
            .floats(&p.ions)
            .raw(",\"alpha\":")
            .num(p.alpha)
            .raw(",\"min_rel\":")
            .num(p.min_rel)
            .raw("}"),
        None => o.raw("null"),
    };
    o.raw(",\"checks\":");
    match &k.checks {
        Some(c) => {
            o.raw("{\"formulas\":[");
            for (i, f) in c.formulas.iter().enumerate() {
                if i > 0 {
                    o.raw(",");
                }
                o.str(f);
            }
            o.raw("]");
            if let Some(at) = c.at {
                o.raw(",\"at\":").num(at);
            }
            o.raw("}")
        }
        None => o.raw("null"),
    };
}
