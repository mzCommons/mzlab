//! The readers of the `screen/1` and `formulas/1` files of `export.annotations` (`flow_export_annot`): suspects and formulas name no reference spectrum,
//! so their rows carry no evidence scope.

use super::{feature_of, num, text, Named, Row, FORMULA};
use mzlab_core::error::Result;
use mzlab_core::json::{self, Value};

/// The candidates of the `screen/1` files: one row per structure of an isomer group, with the fragments found and the lists that name it.
pub(super) fn read_screen(files: &[Named], n: usize, rows: &mut Vec<Row>) -> Result<()> {
    for (name, bytes) in files {
        let doc = json::parse(bytes)?;
        for h in doc.get("hits").map(Value::arr).unwrap_or(&[]) {
            let id = h
                .get("feature")
                .and_then(Value::f64)
                .map_or(String::new(), |f| format!("{}", f as i64));
            let joined = feature_of(&id, n);
            for c in h.get("candidates").map(Value::arr).unwrap_or(&[]) {
                let listed: Vec<String> = c
                    .get("memberships")
                    .map(Value::arr)
                    .unwrap_or(&[])
                    .iter()
                    .map(|m| text(m, "list"))
                    .collect();
                rows.push(Row {
                    feature: joined.unwrap_or(0),
                    method: 3,
                    isomers: String::new(),
                    name: text(c, "name"),
                    inchikey: text(c, "inchikey"),
                    formula: text(h, "formula"),
                    adduct: text(h, "adduct"),
                    score: num(c, "fragments_matched"),
                    score_name: "fragments".into(),
                    delta_ppm: num(h, "delta_ppm"),
                    delta_rt: num(c, "rt_diff_min"),
                    fragments: num(c, "fragments_matched"),
                    listed_in: listed.join("|"),
                    source: if joined.is_some() {
                        name.to_string()
                    } else {
                        format!("{name}:{id}")
                    },
                    ..Row::default()
                });
            }
        }
    }
    Ok(())
}

/// The candidate formulas of `formulas/1` files: `formula.ms1` (one object per feature) and `formula.ms2` (one per spectrum, each candidate naming its feature).
pub(super) fn read_formulas(files: &[Named], n: usize, rows: &mut Vec<Row>) -> Result<()> {
    for (name, bytes) in files {
        let doc = json::parse(bytes)?;
        for f in doc.get("features").map(Value::arr).unwrap_or(&[]) {
            let id = text(f, "id");
            let joined = feature_of(&id, n);
            let list = f.get("result").and_then(|r| r.get("candidates"));
            for c in list.map(Value::arr).unwrap_or(&[]) {
                rows.push(Row {
                    feature: joined.unwrap_or(0),
                    method: 4,
                    formula: text(c, "neutral"),
                    adduct: text(f, "ion"),
                    score: num(c, "score"),
                    score_name: FORMULA[usize::from(c.get("ms1_score").is_some())].into(),
                    delta_ppm: num(c, "error_ppm"),
                    fragments: num(c, "n_explained"),
                    source: if joined.is_some() {
                        name.to_string()
                    } else {
                        format!("{name}:{id}")
                    },
                    ..Row::default()
                });
            }
        }
        for s in doc.get("spectra").map(Value::arr).unwrap_or(&[]) {
            for c in s.get("candidates").map(Value::arr).unwrap_or(&[]) {
                let id = text(c, "feature");
                let joined = feature_of(&id, n);
                rows.push(Row {
                    feature: joined.unwrap_or(0),
                    method: 4,
                    formula: text(c, "formula"),
                    adduct: text(c, "adduct"),
                    score: num(c, "score"),
                    score_name: "formula_ms2".into(),
                    delta_ppm: num(c, "ppm_ion"),
                    fragments: num(c, "n_explained"),
                    source: if joined.is_some() {
                        name.to_string()
                    } else {
                        format!("{name}:{}", text(s, "query"))
                    },
                    ..Row::default()
                });
            }
        }
    }
    Ok(())
}
