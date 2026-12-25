//! The rows of the table of the products that share a formula, as one group: the best candidate of a shown product says what it is, and two peaks with the
//! same neutral formula are the same product at two times (isomers, or one compound seen twice). The rows stay as they are; a group is a second view of them
//! with every member inside, so a table that wants one line per formula reads `formula_groups`, and one that wants one line per peak ignores it.

use mzlab_core::json::{round, Out};

use super::*;

/// The shown products among `list` grouped by the best neutral formula, numbered from 1 by their first row, each with its rows in the order of the table. A row
/// without a candidate formula, or not a product, is in none.
pub(super) fn formula_groups<'a>(t: &'a Aligned, list: &[usize]) -> Vec<(&'a str, Vec<usize>)> {
    let mut out: Vec<(&str, Vec<usize>)> = Vec::new();
    for &r in list.iter().filter(|&&r| t.tp.status.get(r) == Some(&ST_TP)) {
        let Some(c) = t.tp.fit_of(r).first() else {
            continue;
        };
        match out.iter_mut().find(|g| g.0 == c.neutral_formula) {
            Some(g) => g.1.push(r),
            None => out.push((&c.neutral_formula, vec![r])),
        }
    }
    out
}

/// The number of the group of `row` (0 when it is in none).
pub(super) fn group_of(groups: &[(&str, Vec<usize>)], row: usize) -> u32 {
    groups
        .iter()
        .position(|g| g.1.contains(&row))
        .map_or(0, |i| i as u32 + 1)
}

/// `"formula_groups"`: for each group its number, formula and the `id` and `rt` of every member. The areas of the members are in their rows (`series`), which
/// stay in `rows`; a consumer that wants the area of the formula adds them by time.
pub(super) fn groups_json(o: &mut Out, t: &Aligned, groups: &[(&str, Vec<usize>)]) {
    o.raw(",\"formula_groups\":[");
    for (i, g) in groups.iter().enumerate() {
        o.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .int(i as i64 + 1);
        o.raw(",\"formula\":").str(g.0).raw(",\"rows\":[");
        for (j, &r) in g.1.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).int(i64::from(t.id(r)));
        }
        o.raw("],\"rt\":[");
        for (j, &r) in g.1.iter().enumerate() {
            o.raw(if j > 0 { "," } else { "" }).num(round(t.rt[r], 3));
        }
        o.raw("]}");
    }
    o.raw("]");
}

#[cfg(test)]
#[path = "table_groups_tests.rs"]
mod tests;
