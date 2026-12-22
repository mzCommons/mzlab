//! The decisions file as a history: `merge_decisions` adds the review app's new rows to the file (never overwriting an older row, and never letting an
//! `agent` or `auto` row supersede the user's), `write_feature_decisions` gives its text. Split from `feature_decisions` (the reader).

use super::feature_decisions::{
    actor_of, find_feature, with_extra, DecisionTable, FeatureKey, DECISION_FIELDS,
    PROVENANCE_COLUMNS,
};
use super::standards::{DECISION_MZ_PPM, DECISION_RT_MIN};
use crate::attributio::frame::{to_csv, to_num};

/// True when two decision rows are about the same feature: same polarity and either the same feature id with m/z and RT within the decision tolerances, or
/// (the ids of another mzMine run) the same m/z and RT. The rule of `find_feature`, applied between two files.
pub fn same_feature(a: &DecisionTable, ra: usize, b: &DecisionTable, rb: usize) -> bool {
    if a.get(ra, "pol").trim().to_uppercase() != b.get(rb, "pol").trim().to_uppercase() {
        return false;
    }
    let (amz, bmz, art, brt) = (
        to_num(a.get(ra, "mz")),
        to_num(b.get(rb, "mz")),
        to_num(a.get(ra, "rt")),
        to_num(b.get(rb, "rt")),
    );
    let near = match (amz, bmz, art, brt) {
        (Some(am), Some(bm), Some(at), Some(bt)) => {
            (am - bm).abs() / bm * 1e6 <= DECISION_MZ_PPM && (at - bt).abs() <= DECISION_RT_MIN
        }
        _ => true,
    };
    let same_id = a.get(ra, "feature_id").trim() == b.get(rb, "feature_id").trim();
    near && (same_id || (amz.is_some() && art.is_some()))
}

/// The feature of `table` that each row of `d` decides (`find_feature`), `None` when it cannot be told. Two rows of one table can lie within the decision tolerances
/// (close isomers): a decision that names one of them is never taken for a decision on the other.
pub fn owners(table: &[FeatureKey], d: &DecisionTable) -> Vec<Option<i64>> {
    (0..d.len()).map(|r| find_feature(table, d, r)).collect()
}

/// False when the table says that the two decisions belong to different features.
pub fn may_be_one(a: Option<i64>, b: Option<i64>) -> bool {
    a.is_none() || b.is_none() || a == b
}

/// What `merge_decisions` did with the new rows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MergeStats {
    pub replaced: usize,
    pub added: usize,
    pub unchanged: usize,
    /// New rows not written: an `agent` or `auto` row whose feature's last row is the user's (`ERR_USER_DECISION`).
    pub refused: usize,
}

/// `existing` with the rows of `new` (the review app's decisions). The older decisions are never overwritten. For each new row: `unchanged` when the last row
/// of its feature already says the same thing (nothing is written); `replaced` when that last row has the same `decided_on` and `decided_by` (the chemist
/// revises the decision of the day: the row is replaced); `refused` when the new row is not the user's and that last row is (only the user changes a user
/// decision); `added` otherwise (appended after the older ones, which it supersedes). `table` holds the features of the campaign, to tell neighbours apart.
pub fn merge_decisions(
    existing: &DecisionTable,
    new: &DecisionTable,
    table: &[FeatureKey],
) -> (DecisionTable, MergeStats) {
    let cols = with_extra(&existing.columns);
    let mut ex = DecisionTable {
        rows: Vec::new(),
        columns: cols,
    };
    for r in 0..existing.len() {
        let row = ex
            .columns
            .iter()
            .map(|c| existing.get(r, c).to_string())
            .collect();
        ex.rows.push(row);
    }
    // the columns of the run appear in the file with the first row that has a value for them
    for c in PROVENANCE_COLUMNS {
        let given = (0..new.len()).any(|n| !new.get(n, c).trim().is_empty());
        if given && !ex.columns.iter().any(|x| x == c) {
            ex.columns.push(c.to_string());
            ex.rows.iter_mut().for_each(|row| row.push(String::new()));
        }
    }
    let mut stats = MergeStats::default();
    let mut owner = owners(table, &ex);
    for n in 0..new.len() {
        let row: Vec<String> = ex
            .columns
            .iter()
            .map(|c| new.get(n, c).trim().to_string())
            .collect();
        let incoming = DecisionTable {
            columns: ex.columns.clone(),
            rows: vec![row.clone()],
        };
        let own = find_feature(table, &incoming, 0);
        let last = (0..ex.len())
            .rev()
            .find(|&i| may_be_one(owner[i], own) && same_feature(&ex, i, &incoming, 0));
        match last {
            Some(i) if actor_of(&ex, i) == "user" && actor_of(&incoming, 0) != "user" => {
                stats.refused += 1
            }
            Some(i)
                if DECISION_FIELDS
                    .iter()
                    .all(|c| ex.get(i, c).trim() == incoming.get(0, c)) =>
            {
                stats.unchanged += 1
            }
            Some(i)
                if ex.get(i, "decided_on").trim() == incoming.get(0, "decided_on")
                    && ex.get(i, "decided_by").trim() == incoming.get(0, "decided_by")
                    && actor_of(&ex, i) == actor_of(&incoming, 0) =>
            {
                ex.rows[i] = row;
                owner[i] = own;
                stats.replaced += 1;
            }
            _ => {
                ex.rows.push(row);
                owner.push(own);
                stats.added += 1;
            }
        }
    }
    (ex, stats)
}

/// The text of a decisions file (`;`-separated, every known column first, `evidence_checklist` last among them), for the caller to write atomically.
pub fn write_feature_decisions(t: &DecisionTable) -> String {
    let cols = with_extra(&t.columns);
    let rows: Vec<Vec<String>> = (0..t.len())
        .map(|r| cols.iter().map(|c| t.get(r, c).to_string()).collect())
        .collect();
    to_csv(&cols, &rows, ';')
}
