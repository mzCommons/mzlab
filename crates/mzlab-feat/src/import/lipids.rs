//! MZmine source evidence. Never feed reported lipid names or scores into structure checks or level assignment.

use super::chem::norm_adduct;
use super::delim::{cell, txt, Cols};
use super::model::{Rec, Table, V};
use std::collections::{HashMap, HashSet};

/// Do not resolve repeated identifiers by input order.
fn ambiguous(t: &Table) -> HashSet<String> {
    let mut seen = HashSet::new();
    t.features
        .iter()
        .filter(|f| !seen.insert(&f.id))
        .map(|f| f.id.clone())
        .collect()
}

/// The columns of the lipid type in the full table; mzMine writes there only the first lipid of a feature.
pub(super) const GROUP: &str = "lipid_annotations";

/// Where a source row stands: its file and digest, its number, and the feature it is linked to.
pub(super) struct Place<'a> {
    pub source: (&'a str, &'a str),
    pub row: usize,
    pub id: &'a str,
    pub method: &'a str,
    pub feature: Option<usize>,
}

impl<'a> Place<'a> {
    pub fn new(
        source: (&'a str, &'a str),
        row: usize,
        id: &'a str,
        method: &'a str,
        feature: Option<usize>,
    ) -> Place<'a> {
        Place {
            source,
            row,
            id,
            method,
            feature,
        }
    }
}

/// The method mzMine writes on a lipid of the annotations file.
pub(super) fn is_lipid(method: &str) -> bool {
    method.to_lowercase().contains("matchedlipid")
}

/// Preserve the raw fields too, including unfamiliar columns and non-numeric scores.
pub(super) fn evidence(at: &Place, c: &Cols, headers: &[String], cells: &[String]) -> Rec {
    let field = |names: &[&str]| V::s(cell(cells, c.pick(names)));
    let mut row = Rec(vec![
        ("file", V::s(at.source.0)),
        ("sha256", V::s(at.source.1)),
        ("row", V::Num(at.row as f64)),
        ("id", V::s(at.id)),
        ("featureIndex", V::opt(at.feature.map(|i| i as f64))),
        ("method", V::s(at.method)),
        ("name", field(&["compound_name", GROUP])),
        (
            "level",
            field(&[
                "lipid_annotation_level",
                "annotation_level",
                "identification_level",
                "level",
            ]),
        ),
        (
            "adduct",
            field(&["adduct", "ionization_type", "ion_adduct"]),
        ),
        (
            "score",
            field(&[
                "score",
                "msms_score",
                "ms_ms_score",
                "lipid_overall_quality_score",
                "explained_intensity_percent",
            ]),
        ),
        ("columns", V::List(headers.to_vec())),
        ("values", V::List(cells.to_vec())),
    ]);
    if let Some(i) = c.pick(&["comment"]) {
        row.set("comment", V::s(cell(cells, Some(i))));
    }
    row.0.extend(super::lipid_structure::fields(
        row.text("name"),
        row.text("level"),
    ));
    row
}

/// The `lipid_annotations:*` columns of the full table.
pub(super) struct InTable {
    pub at: Vec<usize>,
    names: Vec<String>,
    cols: Cols,
}

impl InTable {
    pub fn new(h: &[String]) -> InTable {
        let part = |c: &str| {
            let (group, name) = c.split_once(':')?;
            group.eq_ignore_ascii_case(GROUP).then(|| name.to_string())
        };
        let at: Vec<usize> = (0..h.len()).filter(|i| part(&h[*i]).is_some()).collect();
        let short: Vec<String> = at.iter().filter_map(|i| part(&h[*i])).collect();
        InTable {
            names: at.iter().map(|i| h[*i].clone()).collect(),
            cols: Cols::new(&short),
            at,
        }
    }

    /// The lipid of a line of the full table, if it has one; a line that is not a feature keeps it without a link.
    pub fn take(&self, t: &mut Table, r: &[String], row: usize, id: &str, feature: Option<usize>) {
        let cells: Vec<String> = self.at.iter().map(|i| cell(r, Some(*i)).into()).collect();
        if cells.iter().all(|c| txt(c).is_empty()) {
            return;
        }
        let name = std::mem::take(&mut t.name);
        let at = Place::new((&name, ""), row, id, GROUP, feature);
        let found = evidence(&at, &self.cols, &self.names, &cells);
        t.lipid_annotations.push(found);
        t.name = name;
    }
}

fn from_table(r: &Rec) -> bool {
    r.text("method") == GROUP
}

/// One lipid written in both files is one annotation: the row of the annotations file keeps the cells of the full table, which alone say
/// whether the match rests on the precursor mass only. A different name or adduct stays a row of its own.
fn join_table(t: &mut Table) {
    let same = |r: &Rec| {
        r.num("featureIndex").map(|i| {
            let adduct = norm_adduct(r.text("adduct"));
            (i as usize, txt(r.text("name")).to_string(), adduct)
        })
    };
    let mut first: HashMap<_, usize> = HashMap::new();
    for (i, r) in t.lipid_annotations.iter().enumerate() {
        if let Some(k) = same(r).filter(|_| !from_table(r)) {
            first.entry(k).or_insert(i);
        }
    }
    let mut gone = HashSet::new();
    for i in 0..t.lipid_annotations.len() {
        let r = &t.lipid_annotations[i];
        let Some(&to) = same(r)
            .filter(|_| from_table(r))
            .and_then(|k| first.get(&k))
        else {
            continue;
        };
        let r = r.clone();
        for (k, from) in [
            ("comment", "comment"),
            ("tableRow", "row"),
            ("tableColumns", "columns"),
            ("tableValues", "values"),
        ] {
            if let Some(v) = r.get(from) {
                t.lipid_annotations[to].set(k, v.clone());
            }
        }
        gone.insert(i);
    }
    let mut i = 0;
    t.lipid_annotations.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
}

pub(super) fn link(t: &Table, id: &str, repeated: &mut Option<HashSet<String>>) -> Option<usize> {
    let duplicates = repeated.get_or_insert_with(|| ambiguous(t));
    t.feature(id)
        .filter(|_| !id.is_empty() && !duplicates.contains(id))
}

/// The lipid counts of the table as it stands.
pub(super) fn count(t: &mut Table) {
    if t.lipid_annotations.is_empty() {
        return;
    }
    let n = |f: &dyn Fn(&Rec) -> bool| t.lipid_annotations.iter().filter(|r| f(r)).count() as f64;
    let (all, own) = (n(&|_| true), n(&from_table));
    let unlinked = n(&|r| r.num("featureIndex").is_none());
    t.stat("lipidRowsRetained", all);
    t.stat("lipidRowsUnlinked", unlinked);
    if own > 0.0 || t.stat_of("lipidRowsInTable").is_some() {
        t.stat("lipidRowsInTable", own);
    }
}

/// Each annotations sidecar contributes to the same table report.
pub(super) fn totals(t: &mut Table, rows: f64, merged: f64) {
    t.stat(
        "annotationRows",
        rows + t.stat_of("annotationRows").unwrap_or_default(),
    );
    t.stat("lipidRowsDropped", 0.0);
    join_table(t);
    count(t);
    t.stat(
        "annotationsMerged",
        merged + t.stat_of("annotationsMerged").unwrap_or_default(),
    );
}
