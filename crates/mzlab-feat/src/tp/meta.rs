//! The meta of the block `tp/2` in the `.mzfeat`: the thresholds used and the counts (with the roles, the rows each reference took out), and back.

use mzlab_core::json::{Out, Value};

use super::*;

/// The measures of the rows of pure background, when any row has them.
fn background_json(j: &mut Out, rows: &[(u32, crate::tp_block::Background)]) {
    if rows.is_empty() {
        return;
    }
    j.raw(",\"background\":[");
    for (i, (row, b)) in rows.iter().enumerate() {
        j.raw(if i > 0 { ",{\"row\":" } else { "{\"row\":" })
            .int(i64::from(*row) + 1)
            .raw(",\"height\":")
            .num(b.height)
            .raw(",\"flank_variation\":")
            .num(b.flank_variation)
            .raw(",\"apex_offset\":")
            .num(b.apex_offset)
            .raw("}");
    }
    j.raw("]");
}

impl TpBlock {
    /// The object `tp` of the meta of the `.mzfeat`: schema, thresholds used, id of the parent and the rows of every status.
    pub fn meta_json(&self) -> String {
        let p = &self.params;
        let mut j = Out::default();
        j.raw("{\"schema\":")
            .str(SCHEMA)
            .raw(",\"parent\":")
            .int(i64::from(self.parent_row) + 1);
        if let Some(mz) = self.parent_mz {
            j.raw(",\"parent_mz\":").num(mz);
        }
        j.raw(",\"params\":{\"ratio\":")
            .num(p.ratio)
            .raw(",\"isf_cv\":")
            .num(p.isf_cv)
            .raw(",\"isf_rt\":")
            .num(p.isf_rt);
        j.raw(",\"isf_points\":")
            .int(p.isf_points as i64)
            .raw(",\"ppm\":")
            .num(p.ppm)
            .raw(",\"purity_min\":")
            .num(p.purity_min);
        j.raw(",\"saturated\":")
            .raw(if p.saturated { "true" } else { "false" })
            .raw("},\"counts\":{\"tp\":");
        j.int(self.count(ST_TP) as i64)
            .raw(",\"control\":")
            .int(self.count(ST_CONTROL) as i64);
        j.raw(",\"isf\":")
            .int(self.count(ST_ISF) as i64)
            .raw(",\"unexplained\":")
            .int(self.count(ST_UNEXPLAINED) as i64);
        if let Some(c) = &self.roles {
            roles_json(&mut j, c);
        }
        j.raw("}");
        if !self.fit_candidates.is_empty() {
            j.raw(",\"fit_candidates\":[");
            for (i, (row, c)) in self.fit_candidates.iter().enumerate() {
                j.raw(if i > 0 { ",{\"row\":" } else { "{\"row\":" })
                    .int(i64::from(*row) + 1)
                    .raw(",\"c\":");
                candidates::candidates_json(&mut j, c);
                j.raw("}");
            }
            j.raw("]");
        }
        background_json(&mut j, &self.background);
        crate::grouped_ions::ions_json(&mut j, &self.ions);
        if let Some((structure, ms2)) = self.scale {
            j.raw(",\"scale\":{\"structure\":")
                .raw(if structure { "true" } else { "false" })
                .raw(",\"ms2\":")
                .raw(if ms2 { "true" } else { "false" })
                .raw("}");
        }
        if !self.network.is_empty() {
            j.raw(",\"network\":[");
            for (i, x) in self.network.iter().enumerate() {
                j.raw(if i > 0 { ",{\"row\":" } else { "{\"row\":" })
                    .int(i64::from(x.row) + 1)
                    .raw(",\"from\":")
                    .int(i64::from(x.from) + 1)
                    .raw(",\"rule\":")
                    .str(&x.rule)
                    .raw(",\"delta\":")
                    .str(&x.delta)
                    .raw("}");
            }
            j.raw("]");
        }
        j.raw("}");
        j.0
    }

    /// The thresholds and the parent from the object `tp` of a meta (the columns are read by the caller).
    pub fn from_meta(v: &Value) -> TpBlock {
        let num = |o: &Value, k: &str, d: f64| o.get(k).and_then(Value::f64).unwrap_or(d);
        let d = TpParams::default();
        let o = v.get("params");
        let get = |k: &str, dv: f64| o.map_or(dv, |o| num(o, k, dv));
        TpBlock {
            parent_row: (num(v, "parent", 0.0) as u32).wrapping_sub(1),
            parent_mz: v.get("parent_mz").and_then(Value::f64),
            params: TpParams {
                ratio: get("ratio", d.ratio),
                isf_cv: get("isf_cv", d.isf_cv),
                isf_rt: get("isf_rt", d.isf_rt),
                isf_points: get("isf_points", d.isf_points as f64) as usize,
                ppm: get("ppm", d.ppm),
                purity_min: get("purity_min", d.purity_min),
                saturated: o
                    .and_then(|o| o.get("saturated"))
                    .and_then(Value::bool)
                    .unwrap_or(false),
            },
            roles: v.get("roles").map(|o| roles_from(v, o)),
            scale: v.get("scale").and_then(|o| {
                Some((
                    o.get("structure").and_then(Value::bool)?,
                    o.get("ms2").and_then(Value::bool)?,
                ))
            }),
            fit_candidates: v
                .get("fit_candidates")
                .map(|a| a.arr())
                .unwrap_or_default()
                .iter()
                .map(|x| {
                    let row = num(x, "row", 1.0) as u32 - 1;
                    (
                        row,
                        candidates::candidates_from(
                            x.get("c").map(|c| c.arr()).unwrap_or_default(),
                        ),
                    )
                })
                .collect(),
            background: v
                .get("background")
                .map(Value::arr)
                .unwrap_or_default()
                .iter()
                .map(|x| {
                    let measured = crate::tp_block::Background {
                        height: num(x, "height", 0.0),
                        flank_variation: num(x, "flank_variation", 0.0),
                        apex_offset: num(x, "apex_offset", 0.0),
                    };
                    ((num(x, "row", 0.0) as u32).wrapping_sub(1), measured)
                })
                .collect(),
            ions: crate::grouped_ions::ions_from(v),
            network: v
                .get("network")
                .map(Value::arr)
                .unwrap_or_default()
                .iter()
                .map(|x| {
                    let text = |k: &str| x.get(k).and_then(Value::str).unwrap_or("").to_string();
                    NetworkLink {
                        row: (num(x, "row", 0.0) as u32).wrapping_sub(1),
                        from: (num(x, "from", 0.0) as u32).wrapping_sub(1),
                        rule: text("rule"),
                        delta: text("delta"),
                    }
                })
                .collect(),
            ..TpBlock::default()
        }
    }
}

/// The counts of gate 1 by role (inside `counts`) and the object `roles`: no t0, parent in the dark over the t0, kinds of the blanks.
fn roles_json(j: &mut Out, c: &RoleCounts) {
    j.raw(",\"dropped_by_blank\":").int(c.by_blank as i64);
    if !c.flat_rows.is_empty() {
        j.raw(",\"dropped_by_flat_cells\":")
            .int(c.flat_rows.len() as i64);
    }
    j.raw(",\"dropped_by_t0\":").int(c.by_t0 as i64);
    j.raw(",\"dropped_by_dark\":").int(c.by_dark as i64);
    j.raw("},\"roles\":{\"no_t0\":")
        .raw(if c.no_t0 { "true" } else { "false" });
    j.raw(",\"dark_over_t0\":")
        .opt(c.dark_over_t0)
        .raw(",\"blank_kinds\":[");
    for (i, k) in c.blank_kinds.iter().enumerate() {
        j.raw(if i > 0 { "," } else { "" }).str(k);
    }
    j.raw("]");
    if !c.flat_rows.is_empty() {
        j.raw(",\"flat_rows\":[");
        for (i, r) in c.flat_rows.iter().enumerate() {
            j.raw(if i > 0 { "," } else { "" }).int(i64::from(*r) + 1);
        }
        j.raw("]");
    }
}

fn roles_from(v: &Value, o: &Value) -> RoleCounts {
    let n = |k: &str| {
        v.get("counts")
            .and_then(|c| c.get(k))
            .and_then(Value::f64)
            .unwrap_or(0.0) as usize
    };
    RoleCounts {
        by_blank: n("dropped_by_blank"),
        flat_rows: o
            .get("flat_rows")
            .map(|a| a.arr())
            .unwrap_or_default()
            .iter()
            .map(|x| (x.f64().unwrap_or(0.0) as u32).wrapping_sub(1))
            .collect(),
        by_t0: n("dropped_by_t0"),
        by_dark: n("dropped_by_dark"),
        no_t0: o.get("no_t0").and_then(Value::bool).unwrap_or(false),
        dark_over_t0: o.get("dark_over_t0").and_then(Value::f64),
        blank_kinds: o
            .get("blank_kinds")
            .map(|a| a.arr())
            .unwrap_or_default()
            .iter()
            .map(|x| x.str().unwrap_or("").to_string())
            .collect(),
    }
}
