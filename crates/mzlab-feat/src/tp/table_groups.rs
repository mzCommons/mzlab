//! The rows of the table of the products that share a formula, as one group: the best candidate of a shown product says what it is, and two peaks with the
//! same neutral formula are the same product at two times (isomers, or one compound seen twice). The rows stay as they are; a group is a second view of them
//! with every member inside, so a table that wants one line per formula reads `formula_groups`, and one that wants one line per peak ignores it.

use mzlab_core::json::{round, Out};

use super::table::measured;
use super::*;

/// The rows of one formula, in the order of the table.
pub(super) struct FormulaGroup {
    pub formula: String,
    pub rows: Vec<usize>,
}

/// The groups of the shown products among `list`, numbered from 1 by their first row. A row without a candidate formula, or not a product, is in none.
pub(super) fn formula_groups(t: &Aligned, list: &[usize]) -> Vec<FormulaGroup> {
    let mut out: Vec<FormulaGroup> = Vec::new();
    for &r in list {
        if t.tp.status.get(r) != Some(&ST_TP) {
            continue;
        }
        let Some(c) = t.tp.fit_of(r).first() else {
            continue;
        };
        match out.iter_mut().find(|g| g.formula == c.neutral_formula) {
            Some(g) => g.rows.push(r),
            None => out.push(FormulaGroup {
                formula: c.neutral_formula.clone(),
                rows: vec![r],
            }),
        }
    }
    out
}

/// The number of the group of `row` (0 when it is in none).
pub(super) fn group_of(groups: &[FormulaGroup], row: usize) -> u32 {
    groups
        .iter()
        .position(|g| g.rows.contains(&row))
        .map_or(0, |i| i as u32 + 1)
}

/// `"formula_groups"`: for each group its number, formula, the `id` and `rt` of every member, the area of the group at each treated time (the sum of its
/// members, so isomers that elute apart add up), the largest of those and its time.
pub(super) fn groups_json(
    o: &mut Out,
    t: &Aligned,
    groups: &[FormulaGroup],
    treated: &[(f64, usize)],
) {
    o.raw(",\"formula_groups\":[");
    for (i, g) in groups.iter().enumerate() {
        let series: Vec<f64> = treated
            .iter()
            .map(|&(_, k)| round(g.rows.iter().map(|&r| measured(t, r, k)).sum(), 1))
            .collect();
        let (mut max_a, mut tmax) = (0.0, None);
        for (j, &a) in series.iter().enumerate() {
            if a > max_a {
                max_a = a;
                tmax = Some(treated[j].0);
            }
        }
        o.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .int(i as i64 + 1);
        o.raw(",\"formula\":").str(&g.formula).raw(",\"rows\":[");
        for (j, &r) in g.rows.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).int(i64::from(t.id(r)));
        }
        o.raw("],\"rt\":");
        o.floats(
            &g.rows
                .iter()
                .map(|&r| round(t.rt[r], 3))
                .collect::<Vec<_>>(),
        );
        o.raw(",\"series\":").floats(&series);
        o.raw(",\"max_area\":")
            .num(max_a)
            .raw(",\"tmax\":")
            .opt(tmax);
        o.raw("}");
    }
    o.raw("]");
}

#[cfg(test)]
#[path = "table_groups_tests.rs"]
mod tests;
