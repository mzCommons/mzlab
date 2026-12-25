//! The `tablediff/1` document and its CSV: counts of groups and of rows per class, the median area change of the kept pairs, the recipe values that
//! differ, the parameters with the names written, the rule and every automatic choice, then one entry per group (row ids are the tables' `id`).

use mzlab_core::json::{self, Out};

use super::match_rows::{Class, Group, CLASSES};
use super::{recipe_diff, Params, Side};

/// How the comparison was made: the parameter names written, whether both tables are of the same files, whether the blank class was looked at.
pub struct How<'a> {
    pub written: &'a [&'static str],
    pub same: bool,
    pub blank_used: bool,
}

fn opt(o: &mut Out, v: Option<f64>, nd: usize) {
    match v.filter(|x| x.is_finite()) {
        Some(x) => o.num(json::round(x, nd)),
        None => o.raw("null"),
    };
}

fn ids(o: &mut Out, t: &crate::aligned::Aligned, rows: &[usize]) {
    o.raw("[");
    for (k, &r) in rows.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).num(f64::from(t.id(r)));
    }
    o.raw("]");
}

fn counts(o: &mut Out, groups: &[Group], of: impl Fn(&Group) -> usize) {
    o.raw("{");
    for (k, c) in CLASSES.iter().enumerate() {
        let n: usize = groups.iter().filter(|g| g.class == *c).map(&of).sum();
        o.raw(if k > 0 { "," } else { "" })
            .str(c.name())
            .raw(":")
            .num(n as f64);
    }
    o.raw("}");
}

/// The `tablediff/1` text (no final newline).
pub fn write(a: &Side, b: &Side, p: &Params, how: &How, groups: &[Group]) -> String {
    let mut o = Out::default();
    head(&mut o, a, b, p, how);
    o.raw(",\"choices\":[");
    for (k, c) in choices(a, b, p, how).iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(c);
    }
    o.raw("],\"counts\":");
    counts(&mut o, groups, |_| 1);
    o.raw(",\"rows\":{\"a\":");
    counts(&mut o, groups, |g| g.a.len());
    o.raw(",\"b\":");
    counts(&mut o, groups, |g| g.b.len());
    let mut kept: Vec<f64> = groups
        .iter()
        .filter(|g| matches!(g.class, Class::Kept | Class::BlankChanged))
        .filter_map(|g| g.area_pct)
        .collect();
    o.raw("},\"area_change\":{\"pairs\":")
        .num(kept.len() as f64)
        .raw(",\"median_pct\":");
    opt(&mut o, mzlab_core::signal::median_opt(&mut kept), 2);
    o.raw("},\"recipe_diff\":[");
    recipe(&mut o, a, b);
    o.raw("],\"groups\":[");
    list(&mut o, a, b, p, groups);
    o.raw("]}");
    o.0
}

/// The sides, the parameters, the names written and the rule.
fn head(o: &mut Out, a: &Side, b: &Side, p: &Params, how: &How) {
    o.raw("{\"schema\":\"tablediff/1\",\"a\":{\"rows\":")
        .num(a.t.len() as f64);
    o.raw(",\"files\":")
        .num(a.t.n_files as f64)
        .raw("},\"b\":{\"rows\":")
        .num(b.t.len() as f64);
    o.raw(",\"files\":")
        .num(b.t.n_files as f64)
        .raw("},\"same_files\":");
    o.raw(if how.same { "true" } else { "false" });
    o.raw(",\"params\":{\"ppm\":")
        .num(p.ppm)
        .raw(",\"da\":")
        .num(p.da);
    o.raw(",\"rt_tol\":")
        .num(p.rt_tol)
        .raw(",\"move_factor\":")
        .num(p.move_factor);
    o.raw(",\"blank_fold\":").num(p.blank_fold);
    o.raw(",\"allow_other_files\":")
        .raw(if p.allow_other_files { "true" } else { "false" });
    o.raw(",\"list_kept\":")
        .raw(if p.list_kept { "true" } else { "false" })
        .raw("},\"written\":[");
    for (k, w) in how.written.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).str(w);
    }
    o.raw("],\"rule\":").str(
        "rows of A and B are linked when |m/z B - m/z A| <= max(ppm x m/z x 1e-6, da) and |RT B - RT A| <= rt_tol (Q3 too on an MRM table); \
         linked rows form one group: 1 to 1 kept, 1 to many split, many to 1 merged, many to many regrouped; a row alone is lost (A) or gained (B), \
         unless it and one row alone on the other side are each other's only partner at move_factor times the tolerances: moved",
    );
}

fn coverage_note(a: &Side, b: &Side) -> Option<&'static str> {
    [a, b]
        .iter()
        .any(|s| s.t.state.contains(&super::CELL_NA))
        .then_some("Area changes omitted for groups with unmeasured cells in either table.")
}

/// Every automatic choice, in words.
fn choices(a: &Side, b: &Side, p: &Params, how: &How) -> Vec<String> {
    let mut choices: Vec<String> = Vec::new();
    if let Some(note) = coverage_note(a, b) {
        choices.push(note.to_string());
    }
    if a.invalid != 0 || b.invalid != 0 {
        choices.push(format!(
            "excluded rows with invalid coordinates: A={}, B={}",
            a.invalid, b.invalid
        ));
    }
    if a.damaged_areas + b.damaged_areas > 0 {
        choices.push(format!("non-finite areas: A={}, B={}. Affected groups use unweighted centres and omit area changes.", a.damaged_areas, b.damaged_areas));
    }
    if a.unit && b.unit && !how.written.contains(&"da") {
        choices.push(format!("da {}: both tables are unit resolution", p.da));
    }
    choices.push(if how.blank_used {
        format!("blank_changed: a kept pair whose largest blank area x {} reaches its largest sample area in one table only", p.blank_fold)
    } else {
        "blank_changed not looked at: no samples with a blank and a sample for both tables".to_string()
    });
    if !how.same {
        choices.push(
            "the tables are not of the same files: compared anyway (allow_other_files)".to_string(),
        );
    }
    if !p.list_kept {
        choices.push("kept groups are counted, not listed (list_kept=1 lists them)".to_string());
    }
    choices
}

/// The recipe values that differ, as `{name, a, b}` items.
fn recipe(o: &mut Out, a: &Side, b: &Side) {
    for (k, (name, va, vb)) in recipe_diff::differ(&a.recipe, &b.recipe).iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(name)
            .raw(",\"a\":");
        match va {
            Some(v) => o.str(v),
            None => o.raw("null"),
        };
        o.raw(",\"b\":");
        match vb {
            Some(v) => o.str(v),
            None => o.raw("null"),
        };
        o.raw("}");
    }
}

/// The groups listed (the kept ones only with `list_kept`).
fn list(o: &mut Out, a: &Side, b: &Side, p: &Params, groups: &[Group]) {
    let shown = groups
        .iter()
        .filter(|g| p.list_kept || g.class != Class::Kept);
    for (k, g) in shown.enumerate() {
        let (t, r) = g.a.first().map_or_else(|| (&b.t, g.b[0]), |&i| (&a.t, i));
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"class\":")
            .str(g.class.name())
            .raw(",\"a\":");
        ids(o, &a.t, &g.a);
        o.raw(",\"b\":");
        ids(o, &b.t, &g.b);
        o.raw(",\"mz\":");
        opt(o, Some(t.mz[r]), 5);
        o.raw(",\"rt\":");
        opt(o, Some(t.rt[r]), 3);
        o.raw(",\"d_mz_ppm\":");
        opt(o, g.d_mz_ppm, 2);
        o.raw(",\"d_rt\":");
        opt(o, g.d_rt, 3);
        o.raw(",\"area_pct\":");
        opt(o, g.area_pct, 2);
        o.raw("}");
    }
}

fn cell(v: Option<f64>, nd: usize) -> String {
    v.filter(|x| x.is_finite())
        .map_or(String::new(), |x| json::round(x, nd).to_string())
}

/// The CSV of the groups, every group (kept too): `class,a_ids,b_ids,mz,rt,d_mz_ppm,d_rt,area_pct`, ids joined by `;`.
pub fn csv(a: &Side, b: &Side, groups: &[Group]) -> String {
    let mut s = String::from("class,a_ids,b_ids,mz,rt,d_mz_ppm,d_rt,area_pct\n");
    if a.invalid != 0 || b.invalid != 0 {
        s += &format!(
            "# excluded rows with invalid coordinates: A={} B={}\n",
            a.invalid, b.invalid
        );
    }
    if a.damaged_areas + b.damaged_areas > 0 {
        s += &format!(
            "# non-finite areas: A={} B={}. Affected percentages omitted.\n",
            a.damaged_areas, b.damaged_areas
        );
    }
    if let Some(note) = coverage_note(a, b) {
        s += &format!("# {note}\n");
    }
    let join = |t: &crate::aligned::Aligned, rows: &[usize]| {
        rows.iter()
            .map(|&r| t.id(r).to_string())
            .collect::<Vec<_>>()
            .join(";")
    };
    for g in groups {
        let (t, r) = g.a.first().map_or_else(|| (&b.t, g.b[0]), |&i| (&a.t, i));
        s += &format!(
            "{},{},{},{},{},{},{},{}\n",
            g.class.name(),
            join(&a.t, &g.a),
            join(&b.t, &g.b),
            json::round(t.mz[r], 5),
            json::round(t.rt[r], 3),
            cell(g.d_mz_ppm, 2),
            cell(g.d_rt, 3),
            cell(g.area_pct, 2)
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nonfinite_number_is_written_as_null() {
        let mut o = Out::default();
        opt(&mut o, Some(f64::NAN), 5);
        o.raw(",");
        opt(&mut o, Some(f64::INFINITY), 3);
        o.raw(",");
        opt(&mut o, Some(1.23456789), 5);
        assert_eq!(o.0, "null,null,1.23457");
    }
}
