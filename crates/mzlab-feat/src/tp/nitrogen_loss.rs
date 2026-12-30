//! What the MS2 of a product with a new N-O2 group loses, written next to its formula and never weighed. A nitro compound and a nitrite ester have the same
//! formula. The meaning of each loss is from the literature, not measured by mzLab (#9297): NO2 or HNO2 from a nitro group (10.1021/acsomega.4c04923), NO2 or
//! HNO3 from a nitrate ester (10.1255/ejms.787), NO from a nitroso group (10.1021/acs.analchem.6c01934) but also from a nitro group that rearranges to the
//! nitrite first (10.1021/jp0534986). So NO alone does not tell the two apart.

use mzlab_core::elements::{mass, parse_formula, Formula};

use super::Counts;

/// The losses read, the one that says most first.
const LOSSES: [&str; 4] = ["HNO3", "NO2", "HNO2", "NO"];

/// The first of `LOSSES` that `seen` finds, for a formula with at least one N and two O more than the parent.
pub(super) fn of(c: &Counts, parent: &Formula, seen: impl Fn(f64) -> bool) -> Option<&'static str> {
    let more = |e: &str| {
        let has = c.iter().find(|x| x.0 == e).map_or(0, |x| x.1);
        has - parent.iter().find(|x| x.0 == e).map_or(0, |x| x.1 as i64)
    };
    if more("N") < 1 || more("O") < 2 {
        return None;
    }
    LOSSES
        .into_iter()
        .find(|f| parse_formula(f).is_ok_and(|f| seen(mass(&f))))
}
