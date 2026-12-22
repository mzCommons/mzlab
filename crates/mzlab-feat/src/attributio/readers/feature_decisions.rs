// Ported from Attributio readers/feature_decisions.py.
//! The chemist's decisions on single features of a campaign: one `;`-separated file declared in `[curation] feature_decisions`, with the columns
//! `pol;feature_id;mz;rt;level;name;identity;decided_on;decided_by;justification` and the optional ones (`group`, the evidence, `rt_check`, the provenance of
//! the review, and `evidence_checklist`: the checks the chemist ticked before a 2b, separated by `|`; read if there, always written last), then `plan_sha256` and
//! `engine_version` of the Flow run the decision comes from (only in files that have a value for them). `actor` (`user`, `auto`, `agent`) says who decided.
//! `level` `2b` (probable structure from diagnostic fragments, in-silico spectra or an unambiguous chemical context; only the chemist writes it, needs
//! `justification`), `3a` (few positional/isomeric candidates among homologues), `3b` (a generic class with many plausible isomers), `3` (a Level 2 goes to
//! Level 3 without saying which; never raises a level), `2` (a record) or empty; `name` replaces the
//! feature's name before curation; `group` `ambiguous` takes the identity out of every count. The file is a history: the rows of one feature apply in file
//! order and a later row supersedes the earlier ones; a decision is per FEATURE (found again by m/z and RT when mzMine is re-run), never per name.

use super::standards::{DECISION_MZ_PPM, DECISION_RT_MIN};
use crate::attributio::error::{py_list, CampaignError, Result};
use crate::attributio::frame::{to_num, Frame};
use crate::sortc::SortC;
use std::collections::BTreeSet;

pub use super::decision_merge::{
    may_be_one, merge_decisions, owners, same_feature, write_feature_decisions, MergeStats,
};

pub const COLUMNS: [&str; 10] = [
    "pol",
    "feature_id",
    "mz",
    "rt",
    "level",
    "name",
    "identity",
    "decided_on",
    "decided_by",
    "justification",
];
pub const EVIDENCE_COLUMNS: [&str; 8] = [
    "evidence_type",
    "evidence_library",
    "evidence_entry",
    "evidence_cosine",
    "evidence_matched",
    "evidence_delta_mz",
    "evidence_delta_formula",
    "evidence_note",
];
pub const OPTIONAL_COLUMNS: [&str; 17] = [
    "group",
    "evidence_type",
    "evidence_library",
    "evidence_entry",
    "evidence_cosine",
    "evidence_matched",
    "evidence_delta_mz",
    "evidence_delta_formula",
    "evidence_note",
    "rt_check",
    "app_version",
    "settings_hash",
    "settings_used",
    "evidence_ref_hash",
    "evidence_ref_source",
    "actor",
    "evidence_checklist",
];
/// Who made a decision (`actor`): the person, the programme by itself, or an assistant or external agent (the `tp.review` words).
pub const ACTORS: [&str; 3] = ["user", "auto", "agent"];
/// The key of the refusal: a later `agent` or `auto` row never supersedes the user's decision of the same feature.
pub const ERR_USER_DECISION: &str = "err.flow.review.user_decision";

/// The actor of row `r`: its `actor` cell, or for a row written before the column existed `auto` when `decided_by` is `auto`, else `user`.
pub fn actor_of(t: &DecisionTable, r: usize) -> &str {
    match t.get(r, "actor").trim() {
        "" if t.get(r, "decided_by").trim() == "auto" => "auto",
        "" => "user",
        a => a,
    }
}
/// The run a decision comes from, copied from `prov/1` (`plan_sha256`, `agent.version`) when it was made from a Flow run: read if there, written last, and only
/// once a row has a value, so a file without them is read and written back as it was.
pub const PROVENANCE_COLUMNS: [&str; 2] = ["plan_sha256", "engine_version"];
/// The fields a decision is compared on when the review app saves one.
pub const DECISION_FIELDS: [&str; 14] = [
    "level",
    "name",
    "group",
    "justification",
    "evidence_type",
    "evidence_library",
    "evidence_entry",
    "evidence_cosine",
    "evidence_matched",
    "evidence_delta_mz",
    "evidence_delta_formula",
    "evidence_note",
    "rt_check",
    "evidence_checklist",
];

/// The Italian names of the four columns in the files saved before they were renamed: accepted when a file is read, never written.
pub const LEGACY_COLUMNS: [(&str, &str); 4] = [
    ("livello", "level"),
    ("nome", "name"),
    ("identita", "identity"),
    ("motivazione", "justification"),
];

/// The name of a column as the program knows it: a legacy Italian name becomes the English one unless the file already has that one.
fn current_name(have: &[String], c: &str) -> String {
    match LEGACY_COLUMNS.iter().find(|(old, _)| *old == c) {
        Some((_, new)) if !have.iter().any(|x| x == new) => (*new).to_string(),
        _ => c.to_string(),
    }
}

/// Every column of the file, in the order it is written.
pub fn all_columns() -> Vec<String> {
    COLUMNS
        .iter()
        .chain(&OPTIONAL_COLUMNS)
        .map(|s| s.to_string())
        .collect()
}

/// The known columns followed by the others a file holds.
pub(super) fn with_extra(have: &[String]) -> Vec<String> {
    let mut cols = all_columns();
    for c in have {
        if !cols.contains(c) {
            cols.push(c.clone());
        }
    }
    cols
}

/// The decisions as text, the way the file holds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DecisionTable {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl DecisionTable {
    pub fn empty() -> DecisionTable {
        DecisionTable {
            columns: all_columns(),
            rows: Vec::new(),
        }
    }
    pub fn get(&self, r: usize, col: &str) -> &str {
        self.columns
            .iter()
            .position(|c| c == col)
            .and_then(|k| self.rows[r].get(k))
            .map_or("", |s| s.as_str())
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    fn set(&mut self, r: usize, col: &str, value: &str) {
        if let Some(k) = self.columns.iter().position(|c| c == col) {
            self.rows[r][k] = value.to_string();
        }
    }
}

fn bad_values(t: &DecisionTable, col: &str, allowed: &[&str]) -> Vec<String> {
    let set: BTreeSet<&str> = (0..t.len())
        .map(|r| t.get(r, col))
        .filter(|v| !allowed.contains(v))
        .collect();
    set.into_iter().map(String::from).collect()
}

fn check_values(
    t: &DecisionTable,
    path: &str,
    col: &str,
    allowed: &[&str],
    what: &str,
) -> Result<()> {
    let bad = bad_values(t, col, allowed);
    if bad.is_empty() {
        return Ok(());
    }
    Err(CampaignError::value(format!(
        "{path}: {what}, found {}",
        py_list(&bad)
    )))
}

/// The values the chemist may write in the closed columns, and the justification a Level 2b decision needs.
fn check_decisions(t: &DecisionTable, path: &str) -> Result<()> {
    check_values(
        t,
        path,
        "level",
        &["", "2", "2b", "3", "3a", "3b"],
        "level must be '2b', '3a', '3b', '3', '2' or empty",
    )?;
    check_values(
        t,
        path,
        "group",
        &["", "ambiguous"],
        "group must be 'ambiguous' or empty",
    )?;
    check_values(
        t,
        path,
        "evidence_type",
        &["", "library", "analog", "fragments", "in_silico", "context"],
        "evidence_type must be library, analog, fragments, in_silico, context or empty",
    )?;
    check_values(
        t,
        path,
        "rt_check",
        &["", "peak", "isomer"],
        "rt_check must be 'peak', 'isomer' or empty",
    )?;
    check_values(
        t,
        path,
        "actor",
        &["", "user", "auto", "agent"],
        "actor must be 'user', 'auto', 'agent' or empty",
    )?;
    let unjustified: Vec<String> = (0..t.len())
        .filter(|&r| t.get(r, "level") == "2b" && t.get(r, "justification").trim().is_empty())
        .map(|r| format!("{} {}", t.get(r, "pol"), t.get(r, "feature_id")))
        .collect();
    if !unjustified.is_empty() {
        return Err(CampaignError::value(format!(
            "{path}: a Level 2b decision needs 'justification' ({})",
            unjustified.join(", ")
        )));
    }
    Ok(())
}

/// The decisions file, or the empty table when there is no file. `text` is the file, `path` its name in messages.
pub fn load_feature_decisions(text: Option<&str>, path: &str) -> Result<DecisionTable> {
    let Some(text) = text else {
        return Ok(DecisionTable::empty());
    };
    let mut f = Frame::parse(text, ';')?;
    let have = f.columns().to_vec();
    f.rename_columns(|c| current_name(&have, c));
    let missing: Vec<&str> = COLUMNS
        .iter()
        .copied()
        .filter(|c| f.col(c).is_none())
        .collect();
    if !missing.is_empty() {
        let mut m = missing;
        m.sortc();
        return Err(CampaignError::value(format!(
            "{path}: missing columns {}",
            py_list(&m)
        )));
    }
    let mut t = DecisionTable {
        columns: f.columns().to_vec(),
        rows: Vec::new(),
    };
    for r in 0..f.len() {
        t.rows.push(
            (0..f.columns().len())
                .map(|k| f.cell(r, k).to_string())
                .collect(),
        );
    }
    for c in OPTIONAL_COLUMNS {
        if !t.columns.iter().any(|x| x == c) {
            t.columns.push(c.to_string());
            t.rows.iter_mut().for_each(|row| row.push(String::new()));
        }
    }
    let strip = ["pol", "level", "name"].into_iter().chain(OPTIONAL_COLUMNS);
    for c in strip {
        let k = t.columns.iter().position(|x| x == c).unwrap_or(0);
        for row in t.rows.iter_mut() {
            row[k] = if c == "pol" {
                row[k].trim().to_uppercase()
            } else {
                row[k].trim().to_string()
            };
        }
    }
    check_decisions(&t, path)?;
    Ok(t)
}

/// A feature of the loaded table: polarity, id, m/z, RT.
#[derive(Clone, Debug, PartialEq)]
pub struct FeatureKey {
    pub pol: String,
    pub id: i64,
    pub mz: Option<f64>,
    pub rt: Option<f64>,
}

/// The feature id of decision `r` among `table`: (pol, feature_id) when its m/z and RT agree with the file (or the file has none), otherwise m/z + RT alone when
/// exactly one feature fits; `None` when no feature fits or several do.
pub fn find_feature(table: &[FeatureKey], d: &DecisionTable, r: usize) -> Option<i64> {
    let xmz = to_num(d.get(r, "mz"));
    let xrt = to_num(d.get(r, "rt"));
    let pol = d.get(r, "pol");
    let t: Vec<&FeatureKey> = table.iter().filter(|f| f.pol == pol).collect();
    let near = |f: &FeatureKey| match (xmz, xrt) {
        (Some(m), Some(t)) => {
            f.mz.is_some_and(|v| (v - m).abs() / m * 1e6 <= DECISION_MZ_PPM)
                && f.rt.is_some_and(|v| (v - t).abs() <= DECISION_RT_MIN)
        }
        _ => true,
    };
    let fid = to_num(d.get(r, "feature_id"));
    if let Some(f) = t.iter().find(|f| fid == Some(f.id as f64) && near(f)) {
        return Some(f.id);
    }
    if xmz.is_some() && xrt.is_some() {
        let fits: Vec<&&FeatureKey> = t.iter().filter(|f| near(f)).collect();
        if fits.len() == 1 {
            return Some(fits[0].id);
        }
    }
    None
}

/// A decision that applies to a feature of the loaded table.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchedDecision {
    pub row: usize,
    pub level: String,
    pub name: String,
    pub justification: String,
    pub group: String,
    /// `decided_by` of the row: `auto` for the 2b rows of the programme (`review::auto2b`).
    pub by: String,
    pub evidence: Vec<(String, String)>,
}

/// For each decision the index of its feature in `feat`. A decision is looked up in `all_features` (every feature of the merged tables; `feat` itself when
/// `None`) and warns only when the feature does not exist there; it applies when that feature is among the loaded ones.
pub fn match_decisions(
    feat: &[FeatureKey],
    d: &DecisionTable,
    all_features: Option<&[FeatureKey]>,
    warnings: &mut Vec<String>,
) -> Vec<MatchedDecision> {
    let reference = all_features.unwrap_or(feat);
    let mut out = Vec::new();
    for r in 0..d.len() {
        let Some(fid) = find_feature(reference, d, r) else {
            warnings.push(format!(
                "feature decision not applied (feature not found or not unique): {} {} {} -- check feature_decisions.csv",
                d.get(r, "pol"),
                d.get(r, "feature_id"),
                d.get(r, "identity")
            ));
            continue;
        };
        let Some(row) = feat
            .iter()
            .position(|f| f.pol == d.get(r, "pol") && f.id == fid)
        else {
            continue;
        };
        out.push(MatchedDecision {
            row,
            level: d.get(r, "level").into(),
            name: d.get(r, "name").into(),
            justification: d.get(r, "justification").into(),
            group: d.get(r, "group").into(),
            by: d.get(r, "decided_by").trim().into(),
            evidence: EVIDENCE_COLUMNS
                .iter()
                .map(|c| (c.to_string(), d.get(r, c).to_string()))
                .collect(),
        });
    }
    out
}

impl DecisionTable {
    /// Sets one cell by column name (the column must exist).
    pub fn put(&mut self, r: usize, col: &str, value: &str) {
        self.set(r, col, value);
    }
}
