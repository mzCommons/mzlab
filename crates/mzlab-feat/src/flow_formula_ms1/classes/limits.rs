//! What the user sets for `formula.classes@1`: element and ratio limits, and whether a first formula of several counts. A formula outside them is kept in the table with its
//! own status and counted apart, never dropped.

use super::Descriptor;
use mzlab_core::composition::{parse_elements, Ranges};
use mzlab_core::elements::parse_formula;
use mzlab_core::error::Result;
use mzlab_core::json::Value;
use std::collections::BTreeMap;

/// The text that stands for "no element limit".
pub const ANY: &str = "any";

#[derive(Debug, Default)]
pub struct Limits {
    elements: Option<Ranges>,
    oc_max: f64,
    hc_min: f64,
    hc_max: f64,
    /// Count the first formula of a feature that has several (off: counted apart).
    pub(super) count_first: bool,
}

impl Limits {
    /// The parameters of the step. An absent or zero ratio is no limit; `elements` as `C:0-40,H:0-80`, `any` or empty.
    pub fn from_params(params: &[(String, Value)]) -> Result<Limits> {
        let get = |name: &str| params.iter().find(|(k, _)| k == name).map(|(_, v)| v);
        let ratio = |name| get(name).and_then(Value::f64).unwrap_or(0.0);
        let text = get("elements").and_then(Value::str).unwrap_or("").trim();
        Ok(Limits {
            elements: match text {
                "" | ANY => None,
                t => Some(parse_elements(t)?),
            },
            oc_max: ratio("oc_max"),
            hc_min: ratio("hc_min"),
            hc_max: ratio("hc_max"),
            count_first: matches!(get("count_first"), Some(Value::Bool(true))),
        })
    }

    /// Ratio limits apply to formulas with carbon: the others have no ratio. With element limits, an element that is not
    /// listed is not allowed; isotopes count as their element.
    pub(super) fn allows(&self, d: &Descriptor) -> Result<bool> {
        let ratio_out = |value: Option<f64>, min: f64, max: f64| {
            value.is_some_and(|v| (min > 0.0 && v < min) || (max > 0.0 && v > max))
        };
        if ratio_out(d.oc, 0.0, self.oc_max) || ratio_out(d.hc, self.hc_min, self.hc_max) {
            return Ok(false);
        }
        let Some(ranges) = &self.elements else {
            return Ok(true);
        };
        let base = |symbol: &str| match symbol.trim_start_matches(|c: char| c.is_ascii_digit()) {
            "D" => "H".to_owned(),
            s => s.to_owned(),
        };
        let mut counts = BTreeMap::new();
        for (symbol, n) in parse_formula(&d.formula)? {
            *counts.entry(base(&symbol)).or_insert(0i64) += n as i64;
        }
        // one by one, not `collect`: a `collect` into a map carries its own copy of the std sort (about 4 KB of `.wasm`)
        let mut listed: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        listed.extend(ranges.iter().map(|(s, r)| (base(s), *r)));
        Ok(listed.iter().all(|(s, (lo, hi))| {
            let n = counts.get(s).copied().unwrap_or(0);
            n >= *lo && n <= *hi
        }) && counts
            .iter()
            .all(|(s, n)| *n == 0 || listed.contains_key(s)))
    }
}
