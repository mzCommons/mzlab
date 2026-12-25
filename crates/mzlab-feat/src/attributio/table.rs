//! The table of levels of a campaign folder (`run`) and its three renderings: JSON for the page, CSV with `;` and the rows of a spreadsheet. The folder is read
//! through `Io` (closures, no disk); the renderings hand their text to an `emit` callback in pieces so that a caller can write it to a sink at offsets.

use super::annotate::{
    annotations_fingerprint, gnps_comparer, load_annotations, AnnotationSettings, Feature,
};
use super::campaign::Env;
use super::curation::TableCuration;
use super::error::{CampaignError, Result};
use super::io::Io;
use super::readers::feature_decisions::DecisionTable;
use super::review::auto2b::with_auto;
use super::sources::load_sources;
use super::Campaign;
use mzlab_core::csv_out::csv_cell;
use mzlab_core::json::Out;
use std::collections::BTreeMap;

/// Columns of the table, in order. The last three are the best MS2 Engine hit of the feature: evidence beside the level, empty without a hit.
pub const COLUMNS: [&str; 14] = [
    "pol",
    "id",
    "mz",
    "rt",
    "level",
    "sub",
    "basis",
    "name",
    "identity",
    "reasons",
    "engine_name",
    "engine_score",
    "engine_agrees",
    "origin",
];

/// One run: the features with their levels, the warnings, the fingerprint of the files and settings, and the count per level (`1`, `2a`, `3b`, `4`, `0`).
pub struct Run {
    pub features: Vec<Feature>,
    pub warnings: Vec<String>,
    pub fingerprint: String,
    pub settings: AnnotationSettings,
    pub counts: BTreeMap<String, usize>,
}

impl Run {
    /// `{n_features, by_level, fingerprint, settings, warnings}`: the small answer that goes to the page, the notebook and the `.mzflow` (no data of the campaign).
    pub fn summary(&self) -> String {
        let mut o = Out::default();
        o.raw("{\"n_features\":").int(self.features.len() as i64);
        o.raw(",\"by_level\":{");
        for (i, (k, v)) in self.counts.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" })
                .str(k)
                .raw(":")
                .int(*v as i64);
        }
        o.raw("},\"fingerprint\":").str(&self.fingerprint);
        let s = &self.settings;
        o.raw(",\"settings\":{");
        let nums = [
            ("spec_sim_min", s.spec_sim_min),
            ("spec_peaks_min", s.spec_peaks_min),
            ("cosmic_min", s.cosmic_min),
            ("canopus_min", s.canopus_min),
            ("library_conflict_margin", s.library_conflict_margin),
            ("rt_group_tol_min", s.rt_group_tol_min),
        ];
        for (i, (k, v)) in nums.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(k).raw(":").num(*v);
        }
        o.raw("},\"warnings\":[");
        for (i, w) in self.warnings.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(w);
        }
        o.raw("]}");
        o.0
    }
}

/// The cells of one feature as a JSON array body, closing bracket included.
fn row_json(o: &mut Out, f: &Feature) {
    o.str(&f.pol)
        .raw(",")
        .int(f.id)
        .raw(",")
        .opt(f.mz)
        .raw(",")
        .opt(f.rt);
    o.raw(",").int(f.level as i64).raw(",").str(&f.level_sub);
    o.raw(",").str(&f.level_basis).raw(",");
    o.opt_str(f.name());
    o.raw(",");
    o.opt_str(f.identity());
    o.raw(",").str(&f.level_why).raw(",");
    o.opt_str(f.engine.name.as_deref());
    o.raw(",").opt(f.engine.score).raw(",");
    o.raw(agrees_word(f, ["true", "false", "null"])).raw(",");
    o.str(f.origin()).raw("]");
}

/// The words for "the MS2 Engine hit names the same compound as the cascade": agrees, differs, no hit to compare.
fn agrees_word(f: &Feature, words: [&'static str; 3]) -> &'static str {
    match f.engine_agrees() {
        Some(true) => words[0],
        Some(false) => words[1],
        None => words[2],
    }
}

/// The levels of the campaign whose `campaign.toml` is at the root of `io` (`root` is the name of the folder).
pub fn run(io: &Io, root: &str) -> Result<Run> {
    run_auto(io, root, None)
}

/// `run` with the decision rows of the programme (`review::auto2b`) placed in front of the chemist's own.
pub fn run_auto(io: &Io, root: &str, auto: Option<&DecisionTable>) -> Result<Run> {
    let text = io
        .text("campaign.toml")
        .ok_or_else(|| CampaignError::not_found("campaign.toml is not in the folder"))?;
    let c = Campaign::from_toml(&text, "campaign.toml", root, Env::default())?;
    let mut src = load_sources(&c, io)?;
    if let Some(auto) = auto {
        src.decisions = with_auto(&src.decisions, auto);
    }
    let cur = TableCuration::load(&c, io)?;
    let a = load_annotations(&c, &src, None, &cur, &gnps_comparer)?;
    let settings = AnnotationSettings::for_campaign(&c)?;
    let sites: Vec<String> = c.site_keys().iter().map(|s| s.to_string()).collect();
    let fingerprint = annotations_fingerprint(&c, io, &sites, &settings);
    let counts = level_counts(&a.features);
    Ok(Run {
        features: a.features,
        warnings: a.warnings,
        fingerprint,
        settings,
        counts,
    })
}

impl Run {
    /// `{"columns":[...],"rows":[[...],...]}`, one row at a time.
    pub fn json_to(&self, emit: &mut dyn FnMut(&str)) {
        let mut o = Out::default();
        o.raw("{\"columns\":[");
        for (i, c) in COLUMNS.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(c);
        }
        o.raw("],\"rows\":[");
        emit(&std::mem::take(&mut o.0));
        for (k, f) in self.features.iter().enumerate() {
            o.raw(if k > 0 { ",[" } else { "[" });
            row_json(&mut o, f);
            emit(&std::mem::take(&mut o.0));
        }
        emit("]}");
    }

    /// The table as text with `;` between cells (a cell with `;`, a quote or a line break between quotes), UTF-8.
    pub fn csv_to(&self, emit: &mut dyn FnMut(&str)) {
        emit(&format!("{}\n", COLUMNS.join(";")));
        for f in &self.features {
            let line: Vec<String> = csv_cells(f).iter().map(|c| csv_cell(c, ';')).collect();
            emit(&format!("{}\n", line.join(";")));
        }
    }

    /// `{"hojas":[{"nombre":"Attributio","filas":[[header],[row]...]}]}`, the model of `mzlab_feat::export::xlsx_rows` (the page zips it into an XLSX).
    pub fn xlsx_rows_to(&self, emit: &mut dyn FnMut(&str)) {
        let mut o = Out::default();
        o.raw("{\"hojas\":[{\"nombre\":\"Attributio\",\"filas\":[[");
        for (i, c) in COLUMNS.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(c);
        }
        o.raw("]");
        emit(&std::mem::take(&mut o.0));
        for f in &self.features {
            o.raw(",[");
            row_json(&mut o, f);
            emit(&std::mem::take(&mut o.0));
        }
        emit("]}]}");
    }
}

/// Features per level, keyed by level and sublevel ("2a", "3b", "4"); a 2b set by the programme (`[levels] auto_2b`) is counted apart, as "2b-auto".
fn level_counts(features: &[Feature]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for f in features {
        let auto = if f.decision.auto_2b { "-auto" } else { "" };
        *counts
            .entry(format!("{}{}{auto}", f.level, f.level_sub))
            .or_insert(0) += 1;
    }
    counts
}

/// The cells of one feature as text, in the order of `COLUMNS`.
fn csv_cells(f: &Feature) -> [String; 14] {
    [
        f.pol.clone(),
        f.id.to_string(),
        num_text(f.mz),
        num_text(f.rt),
        f.level.to_string(),
        f.level_sub.clone(),
        f.level_basis.clone(),
        f.name().unwrap_or("").to_string(),
        f.identity().unwrap_or("").to_string(),
        f.level_why.clone(),
        f.engine.name.clone().unwrap_or_default(),
        num_text(f.engine.score),
        agrees_word(f, ["yes", "no", ""]).to_string(),
        f.origin().to_string(),
    ]
}

fn num_text(v: Option<f64>) -> String {
    v.filter(|v| v.is_finite())
        .map_or(String::new(), |v| v.to_string())
}

impl Run {
    /// The audit log as text with `;`: one row per change of the chemist over what the programme chose (`auto` is the automatic value, `chosen` the final one).
    pub fn audit_csv_to(&self, emit: &mut dyn FnMut(&str)) {
        emit("pol;id;field;auto;chosen;reason\n");
        for f in &self.features {
            for e in &f.audit {
                let cells = [
                    f.pol.as_str(),
                    &f.id.to_string(),
                    e.field,
                    &e.auto,
                    &e.chosen,
                    &e.reason,
                ]
                .map(|c| csv_cell(c, ';'));
                emit(&format!("{}\n", cells.join(";")));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributio::annotate::types::EngineEvidence;

    fn feature(id: i64, name: Option<&str>, score: Option<f64>, disp: Option<&str>) -> Feature {
        Feature {
            pol: "POS".into(),
            id,
            engine: EngineEvidence {
                name: name.map(String::from),
                score,
                ..Default::default()
            },
            disp_name: disp.map(String::from),
            ..Default::default()
        }
    }

    fn table_of(features: Vec<Feature>) -> Run {
        Run {
            features,
            warnings: vec![],
            fingerprint: String::new(),
            settings: AnnotationSettings::default(),
            counts: BTreeMap::new(),
        }
    }

    #[test]
    fn the_engine_columns_carry_the_hit_and_whether_it_agrees() {
        let r = table_of(vec![
            feature(1, Some("Caffeine"), Some(0.91), Some("caffeine")),
            feature(2, Some("Atrazine"), Some(0.5), Some("Diuron")),
            feature(3, None, None, Some("Diuron")),
        ]);
        let mut csv = String::new();
        r.csv_to(&mut |t| csv.push_str(t));
        let lines: Vec<Vec<&str>> = csv.lines().map(|l| l.split(';').collect()).collect();
        assert_eq!(
            lines[0][10..13],
            ["engine_name", "engine_score", "engine_agrees"]
        );
        assert_eq!(lines[1][10..], ["Caffeine", "0.91", "yes", "auto"]);
        assert_eq!(lines[2][10..], ["Atrazine", "0.5", "no", "auto"]);
        assert_eq!(lines[3][10..], ["", "", "", "auto"]);
        let mut json = String::new();
        r.json_to(&mut |t| json.push_str(t));
        assert!(json.contains("\"Caffeine\",0.91,true,\"auto\"]"), "{json}");
        assert!(json.contains("\"Atrazine\",0.5,false,\"auto\"]"), "{json}");
        assert!(json.contains("null,null,null,\"auto\"]"), "{json}");
    }
}
