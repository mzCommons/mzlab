//! The part of the provenance of `raw ms2` that says what `find` and `checks` were asked.

use mzlab_core::json::Out;
use mzlab_core::rawms2::Ask;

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
