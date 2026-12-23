//! The line of the Structure section that says what links a product to its parent: the modification with its formula, on which ion of the row it was read
//! or through which row of the network, or why the product has no formula (`change` and `why` of `interp/1`).

use mzlab_core::json::Value;

use super::{num, text, H};

pub(super) struct Change<'a> {
    change: Option<&'a Value>,
    why: Option<&'a Value>,
}

impl<'a> Change<'a> {
    pub fn of(docs: &'a Value) -> Self {
        let get = |k| docs.get(k).filter(|v| !v.is_null());
        Change {
            change: get("change"),
            why: get("why"),
        }
    }

    /// Whether the row has a formula: the slot is then filled.
    pub fn has_formula(&self) -> bool {
        self.change.is_some()
    }

    pub fn line(&self, o: &mut H) {
        if let Some(c) = self.change {
            o.p(false)
                .t("Modification ")
                .e(text(c, "delta").unwrap_or(""))
                .t(", ")
                .e(text(c, "neutral_formula").unwrap_or(""));
            o.t(" (").n(num(c, "ppm"), 1).t(" ppm)");
            if let Some(on) = c.get("on") {
                o.t(", read on the ion at m/z ").n(num(on, "mz"), 4);
                o.t(match text(on, "role") {
                    Some("M") => " (main ion)",
                    Some("adduct") => " (adduct)",
                    Some("isf") => " (in-source fragment)",
                    Some("dimer") => " (dimer)",
                    _ => "",
                });
            }
            from(o, c);
            o.t("</p>");
        } else if let Some(w) = self.why {
            o.p(false).t("No formula: ").t(match text(w, "by") {
                Some("ms2") => "linked by its MS2 only",
                Some("network") => "linked by the network",
                _ => "its hypothesis has no formula within the tolerance",
            });
            from(o, w);
            o.t("</p>");
        }
    }
}

/// The arc of the network, weaker evidence than a hypothesis on the ion.
fn from(o: &mut H, v: &Value) {
    if let Some(row) = num(v, "from") {
        o.t(", through the network from row ").n(Some(row), 0);
        o.t(" by the rule ").e(text(v, "rule").unwrap_or(""));
    }
}
