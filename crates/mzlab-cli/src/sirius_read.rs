//! What the SIRIUS 6 open on this computer found, read back over its local REST service: the best formula, structure and compound classes of each feature,
//! as the texts of the tables SIRIUS itself writes (`structure_identifications`, `formula_identifications`, `canopus_structure_summary`). They go through the
//! one route that reads those files (`attrib` op `return`), so a result read here and the same result read from a file land on the same row in the same way.
//! It only asks: no project is opened or made, no computation is started, and no account data is read.

use super::delivery::{plain, port_file, Service, PROJECT};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{Out, Value};
use std::fmt::Write;

/// Features asked for at a time.
const PAGE: usize = 200;

const STRUCTURE: &str = "mappingFeatureId\tionMass\tname\tmolecularFormula\tsmiles\tInChIkey2D\tConfidenceScoreExact\tConfidenceScoreApproximate\n";
const FORMULA: &str =
    "mappingFeatureId\tionMass\tmolecularFormula\tadduct\tSiriusScoreNormalized\n";
const CLASSES: [&str; 5] = [
    "NPC#pathway",
    "NPC#superclass",
    "NPC#class",
    "ClassyFire#superclass",
    "ClassyFire#class",
];

/// The result tables of one project, only those with a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub project: String,
    pub files: Vec<String>,
}

/// The value at a path of keys; a missing key and a `null` are both `None`.
fn at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter()
        .try_fold(v, |v, k| v.get(k))
        .filter(|v| !v.is_null())
}

/// A text as one cell: no tab and no line end, quotes doubled.
fn cell(v: Option<&Value>) -> String {
    let text = v.and_then(Value::str).unwrap_or("");
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if flat.contains('"') {
        format!("\"{}\"", flat.replace('"', "\"\""))
    } else {
        flat
    }
}

/// A number as one cell, empty when SIRIUS has none.
fn number(v: Option<&Value>) -> String {
    v.and_then(Value::f64)
        .filter(|x| x.is_finite())
        .map(|x| x.to_string())
        .unwrap_or_default()
}

/// The row id a feature was sent with: `7`, or `feature_7` in a `.ms` file. A feature without one is of no table.
fn row_id(f: &Value) -> Option<u32> {
    let name = f.get("externalFeatureId").and_then(Value::str)?;
    name.strip_prefix("feature_").unwrap_or(name).parse().ok()
}

/// The five classes of a feature, in the order of `CLASSES`: name and probability.
fn classes(top: &Value) -> Option<String> {
    let all = at(top, &["compoundClassAnnotation"])?;
    let lineage = all.get("classyFireLineage").map_or(&[][..], Value::arr);
    let level = |name: &str| {
        lineage.iter().find(|c| {
            let l = c.get("level").and_then(Value::str);
            l.is_some_and(|l| l.eq_ignore_ascii_case(name))
        })
    };
    let five = [
        all.get("npcPathway"),
        all.get("npcSuperclass"),
        all.get("npcClass"),
        level("superclass"),
        level("class"),
    ];
    let mut o = String::new();
    for c in five {
        let get = |k: &str| c.and_then(|c| c.get(k));
        let _ = write!(o, "\t{}\t{}", cell(get("name")), number(get("probability")));
    }
    o.contains(|c: char| c != '\t').then_some(o)
}

/// Adds `line` to a table once: the same spectra sent twice and computed twice say one thing.
fn add(rows: &mut Vec<String>, line: String) {
    if !rows.contains(&line) {
        rows.push(line);
    }
}

/// The tables of the features of a project (`AlignedFeature` of the REST service, with `topAnnotations`).
pub fn tables(features: &[Value]) -> Vec<String> {
    let (mut structures, mut formulas, mut kinds) = (Vec::new(), Vec::new(), Vec::new());
    for f in features {
        let (Some(id), Some(top)) = (row_id(f), at(f, &["topAnnotations"])) else {
            continue;
        };
        let head = format!("{id}\t{}", number(f.get("ionMass")));
        let best = at(top, &["structureAnnotation"]);
        let get = |k: &str| best.and_then(|b| at(b, &[k]));
        let best = best.filter(|_| get("smiles").or(get("inchiKey")).is_some());
        let sum = |v: Option<&Value>| cell(v.and_then(|v| v.get("molecularFormula")));
        let (mut own, first) = (sum(best), sum(top.get("formulaAnnotation")));
        // SIRIUS 6.6 names the formula of a structure only by its id: the first formula is the one of the structure unless the two ids differ
        let rank_one = at(top, &["formulaAnnotation", "formulaId"]).and_then(Value::str);
        let other = get("formulaId").and_then(Value::str).zip(rank_one);
        if own.is_empty() && other.is_none_or(|(a, b)| a == b) {
            own.clone_from(&first);
        }
        if best.is_some() {
            // the key of the constitution, the only part a spectrum can tell
            let key: String = cell(get("inchiKey")).chars().take(14).collect();
            let line = format!(
                "{head}\t{}\t{own}\t{}\t{key}\t{}\t{}",
                cell(get("structureName")),
                cell(get("smiles")),
                number(top.get("confidenceExactMatch")),
                number(top.get("confidenceApproxMatch")),
            );
            add(&mut structures, line);
        }
        // the formula of the structure is already said with it
        if !first.is_empty() && (best.is_none() || own != first) {
            let a = |k: &str| at(top, &["formulaAnnotation", k]);
            let (adduct, score) = (cell(a("adduct")), number(a("siriusScoreNormalized")));
            add(&mut formulas, format!("{head}\t{first}\t{adduct}\t{score}"));
        }
        if let Some(c) = classes(top) {
            add(&mut kinds, format!("{head}{c}"));
        }
    }
    let mut kinds_head = String::from("mappingFeatureId\tionMass");
    for c in CLASSES {
        let _ = write!(kinds_head, "\t{c}\t{c} Probability");
    }
    kinds_head.push('\n');
    [
        (STRUCTURE, structures),
        (FORMULA, formulas),
        (&kinds_head, kinds),
    ]
    .into_iter()
    .filter(|(_, rows)| !rows.is_empty())
    .map(|(head, rows)| format!("{head}{}\n", rows.join("\n")))
    .collect()
}

impl Service {
    /// The open project to read: the one asked for, else the only one open, else `PROJECT`. A guess would put the names of another study on the rows.
    fn open_project(&self, asked: Option<&str>) -> Result<String> {
        let open = self.projects()?;
        let has = |n: &str| open.iter().any(|p| p == n);
        let name = match (asked, open.as_slice()) {
            (Some(n), _) => Some(n).filter(|n| has(n)),
            (None, [only]) => Some(only.as_str()),
            (None, _) => Some(PROJECT).filter(|n| has(n)),
        };
        name.map(str::to_string)
            .ok_or_else(|| Error::new("err.sirius.which").with("open", open.len().to_string()))
    }

    /// What SIRIUS found for the features of an open project. A project with no result yet is an error that says so.
    pub fn results(&self, project: Option<&str>) -> Result<Found> {
        if project.is_some_and(|p| !plain(p)) {
            return Err(Error::new("err.sirius.project"));
        }
        self.ready()?;
        let project = self.open_project(project)?;
        let mut all = Vec::new();
        for page in 0u32.. {
            let path = format!("/projects/{project}/aligned-features/page?page={page}&size={PAGE}&optFields=topAnnotations");
            let v = self.json("GET", &path, None)?;
            let Some(Value::Arr(list)) = v.get("content") else {
                return Err(Error::new("err.sirius.other"));
            };
            all.extend(list.iter().cloned());
            let pages = at(&v, &["page", "totalPages"]).or(at(&v, &["totalPages"]));
            let last = match pages.and_then(Value::f64) {
                Some(n) => f64::from(page) + 1.0 >= n,
                None => list.len() < PAGE,
            };
            if last || list.is_empty() {
                break;
            }
        }
        let files = tables(&all);
        if files.is_empty() {
            return Err(Error::new("err.sirius.noresult").with("project", project));
        }
        Ok(Found { project, files })
    }
}

/// The button of the app: the tables of the open project, as `{"project": NAME, "files": [TEXT...]}`.
pub fn read_back() -> Result<String> {
    let found = Service::find(None, port_file().as_deref())?.results(None)?;
    let mut o = Out::default();
    o.raw("{\"project\":").str(&found.project);
    o.raw(",\"files\":[");
    for (i, f) in found.files.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(f);
    }
    o.raw("]}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "sirius_read_tests.rs"]
mod tests;
