//! MZmine source evidence. Never feed reported lipid names or scores into structure checks or level assignment.

use super::delim::{cell, txt, Cols};
use super::model::{Rec, Table, V};
use std::collections::HashSet;

/// Do not resolve repeated identifiers by input order.
fn ambiguous(t: &Table) -> HashSet<String> {
    let mut seen = HashSet::new();
    t.features
        .iter()
        .filter(|f| !seen.insert(&f.id))
        .map(|f| f.id.clone())
        .collect()
}

/// Preserve the raw fields too, including unfamiliar columns and non-numeric scores.
pub(super) fn evidence(
    source: (&str, &str),
    row: usize,
    headers: &[String],
    cells: &[String],
    feature: Option<usize>,
) -> Rec {
    let c = Cols::new(headers);
    let field = |names: &[&str]| V::s(cell(cells, c.pick(names)));
    let mut row = Rec(vec![
        ("file", V::s(source.0)),
        ("sha256", V::s(source.1)),
        ("row", V::Num(row as f64)),
        ("id", V::s(txt(cell(cells, c.pick(&["id"]))))),
        ("featureIndex", V::opt(feature.map(|i| i as f64))),
        ("method", field(&["method"])),
        ("name", field(&["compound_name"])),
        (
            "level",
            field(&[
                "lipid_annotation_level",
                "annotation_level",
                "identification_level",
                "level",
            ]),
        ),
        ("adduct", field(&["adduct", "ionization_type"])),
        ("score", field(&["score", "msms_score", "ms_ms_score"])),
        ("columns", V::List(headers.to_vec())),
        ("values", V::List(cells.to_vec())),
    ]);
    row.0.extend(super::lipid_structure::fields(
        row.text("name"),
        row.text("level"),
    ));
    row
}

pub(super) fn link(t: &Table, id: &str, repeated: &mut Option<HashSet<String>>) -> Option<usize> {
    let duplicates = repeated.get_or_insert_with(|| ambiguous(t));
    t.feature(id)
        .filter(|_| !id.is_empty() && !duplicates.contains(id))
}

/// Each annotations sidecar contributes to the same table report.
pub(super) fn totals(t: &mut Table, rows: f64, merged: f64, unlinked: f64) {
    t.stat(
        "annotationRows",
        rows + t.stat_of("annotationRows").unwrap_or_default(),
    );
    t.stat("lipidRowsDropped", 0.0);
    if !t.lipid_annotations.is_empty() {
        t.stat("lipidRowsRetained", t.lipid_annotations.len() as f64);
        t.stat(
            "lipidRowsUnlinked",
            unlinked + t.stat_of("lipidRowsUnlinked").unwrap_or_default(),
        );
    }
    t.stat(
        "annotationsMerged",
        merged + t.stat_of("annotationsMerged").unwrap_or_default(),
    );
}
