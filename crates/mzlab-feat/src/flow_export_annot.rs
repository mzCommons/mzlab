//! The text of `export.annotations@1`: one CSV with, for every feature, the candidates of every identification method of the plan side by side (standard, library, in silico, suspect, formula)
//! with the level and the evidence `annot.level` decided. Bytes in, text out: `flow run` (`mzlab-cli`) and the browser module `flowtab` (`mzlab-feat-wasm`) both call it, so they write the same bytes. It adds no identity and raises no level. A candidate joins its feature by id, the rule of `annot.level` (query id = feature id as text); a row that cannot be joined keeps an empty `feature_id`.

use crate::aligned::Aligned;
use crate::sortc;
use crate::store::read_table;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, round, Value};

/// A file the step reads: its name and its bytes.
pub type Named<'a> = (&'a str, &'a [u8]);

const LEVELS: &str = include_str!("../data/livelli-1.json");
const FORMULA: [&str; 2] = ["formula_ms1", "formula_ms2"]; // of a candidate alone, and ordered by its MS2
const HEADER: [&str; 18] = [
    "feature_id",
    "mz",
    "rt_min",
    "level",
    "level_why",
    "method",
    "rank",
    "name",
    "inchikey",
    "formula",
    "adduct",
    "score",
    "score_name",
    "delta_ppm",
    "delta_rt_min",
    "matched_fragments",
    "listed_in",
    "source_file",
];
/// The methods in the order the rows are written.
const METHODS: [&str; 5] = ["standard", "library", "in silico", "suspect", "formula"];

/// The parameters of the step.
#[derive(Clone, Debug)]
pub struct Params {
    pub top_per_method: usize,
    /// Only features at or above this level are written; empty = all.
    pub min_level: String,
    pub separator: char,
}

impl Params {
    /// From the resolved parameters of the step (or the object the page sends); a missing one has the default of the descriptor.
    pub fn from_params(p: &[(String, Value)]) -> Params {
        let get = |n: &str| p.iter().find(|(k, _)| k == n).map(|(_, v)| v);
        Params {
            top_per_method: get("top_per_method")
                .and_then(Value::f64)
                .filter(|v| *v >= 1.0)
                .map_or(10, |v| v as usize),
            min_level: get("min_level")
                .and_then(Value::str)
                .unwrap_or("")
                .to_string(),
            separator: match get("separator").and_then(Value::str) {
                Some("semicolon") => ';',
                _ => ',',
            },
        }
    }
}

/// The files of the plan; every port but `table` may be empty.
#[derive(Default)]
pub struct Inputs<'a> {
    pub table: &'a [u8],
    /// `candidates/1` files: the method is read from `step` and `algorithm` of each.
    pub candidates: &'a [Named<'a>],
    pub screen: &'a [Named<'a>],
    pub formulas: &'a [Named<'a>],
    pub annot: Option<Named<'a>>,
}

/// The CSV and how many rows could not be joined to a feature of the table.
pub struct Made {
    pub csv: String,
    pub unjoined: usize,
}

/// One candidate before it is written.
#[derive(Default)]
struct Row {
    /// 1-based row of the table; 0 = not joined (the query id is in `source`).
    feature: usize,
    method: usize,
    isomers: String,
    name: String,
    inchikey: String,
    formula: String,
    adduct: String,
    score: Option<f64>,
    score_name: String,
    delta_ppm: Option<f64>,
    delta_rt: Option<f64>,
    fragments: Option<f64>,
    listed_in: String,
    source: String,
}

/// What `annot/1` decided for a feature.
struct Decision {
    level: String,
    why: String,
    /// The InChIKey of the name and the regulatory lists that have it (`annot.regulatory`), empty without them.
    entry: String,
    listed: String,
}

/// The lists of the `regulatory` field of a row, each once.
fn lists_of(row: &Value) -> String {
    let all = row.get("regulatory").map_or(&[][..], Value::arr);
    let mut out: Vec<String> = Vec::new();
    for list in all.iter().filter_map(|m| m.get("membership")) {
        let id = text(list, "list");
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out.join("|")
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64).filter(|x| x.is_finite())
}

/// A number with `d` decimals, without trailing zeros; empty when absent.
fn fmt(v: Option<f64>, d: usize) -> String {
    v.filter(|x| x.is_finite())
        .map_or(String::new(), |x| format!("{}", round(x, d) + 0.0))
}

/// True for a bare 14-letter connectivity key or a full 27-char InChIKey (`14-10-1`).
fn is_inchikey(raw: &str) -> bool {
    let s = raw.trim().to_ascii_uppercase();
    mzlab_core::molecules::is_inchikey(&s)
        || (s.len() == 14 && s.bytes().all(|b| b.is_ascii_uppercase()))
}

/// The feature a query id names: the id of a row of the table as text (`annot.level` keys its rows the same way); None for anything else.
fn feature_of(id: &str, n: usize) -> Option<usize> {
    id.parse::<usize>()
        .ok()
        .filter(|k| (1..=n).contains(k) && k.to_string() == id)
}

/// Position of `level` in the scale of `livelli-1.json` (the best first).
fn level_rank(level: &str) -> Option<usize> {
    json::parse(LEVELS.as_bytes())
        .ok()?
        .get("levels")?
        .arr()
        .iter()
        .position(|l| l.str() == Some(level))
}

// Keep the engine's RT-gated alternatives together, never as ranked hits.
fn standard_isomers(row: &Value, standard: &Value) -> String {
    let mut out = json::Out::default();
    if row.get("level").and_then(Value::str) == Some("1")
        && let Some(items) = standard.get("isomers")
        && !items.arr().is_empty()
    {
        json::write_value(&mut out, items);
    }
    out.0
}

fn quote(s: &str, sep: char) -> String {
    let s = &*mzlab_core::csv_safe::safe_cell(s);
    if s.contains([sep, '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The decisions of the `annot/1` file by feature (index = feature - 1) and the standard rows it carries.
fn read_annot(file: Option<Named>, n: usize, rows: &mut Vec<Row>) -> Result<Vec<Option<Decision>>> {
    let mut out: Vec<Option<Decision>> = (0..n).map(|_| None).collect();
    let Some((name, bytes)) = file else {
        return Ok(out);
    };
    let doc = json::parse(bytes)?;
    for r in doc.get("rows").map(Value::arr).unwrap_or(&[]) {
        let id = text(r, "id");
        let Some(k) = feature_of(&id, n) else {
            continue;
        };
        out[k - 1] = Some(Decision {
            level: text(r, "level"),
            why: text(r, "why"),
            entry: text(r, "entry"),
            listed: lists_of(r),
        });
        if let Some(s) = r.get("standard") {
            let gate = |g: &str| {
                s.get("gates")
                    .map(Value::arr)
                    .unwrap_or(&[])
                    .iter()
                    .find(|x| {
                        x.get("id")
                            .and_then(Value::str)
                            .is_some_and(|i| i.starts_with(g))
                    })
                    .and_then(|x| num(x, "value"))
            };
            let std_ik = text(s, "inchikey");
            let entry = text(r, "entry");
            let inchikey = if !std_ik.trim().is_empty() {
                std_ik
            } else if text(r, "why") == "standard" && is_inchikey(&entry) {
                entry
            } else {
                String::new()
            };
            rows.push(Row {
                feature: k,
                method: 0,
                isomers: standard_isomers(r, s),
                name: text(s, "name"),
                inchikey,
                adduct: text(s, "adduct"),
                score: gate("stdscore"),
                score_name: if gate("stdscore_cos").is_some() {
                    "cosine"
                } else {
                    "spectral_entropy"
                }
                .into(),
                delta_ppm: gate("stdppm"),
                delta_rt: gate("stdrt"),
                source: name.to_string(),
                ..Row::default()
            });
        }
    }
    Ok(out)
}

/// The hits of the `candidates/1` files: library or in silico by the `step` of the file, else by the `source` of the hit.
fn read_candidates(files: &[Named], n: usize, rows: &mut Vec<Row>) -> Result<()> {
    for (name, bytes) in files {
        let doc = json::parse(bytes)?;
        let file_silico = text(&doc, "step").starts_with("spectra.insilico");
        for h in doc.get("hits").map(Value::arr).unwrap_or(&[]) {
            let query = text(h, "query");
            let silico = file_silico || text(h, "source") == "insilico";
            let algorithm = match text(h, "algorithm") {
                a if !a.is_empty() => a,
                _ => text(&doc, "algorithm"),
            };
            let joined = feature_of(&query, n);
            // a library hit has its ion beside the scan it matched, an in silico one in `ion`
            let ion = h.get("spectrum").map(|s| text(s, "adduct"));
            let inchikey = match text(h, "inchikey") {
                k if !k.trim().is_empty() => k,
                _ => h
                    .get("reference")
                    .map_or(String::new(), |r| text(r, "inchikey")),
            };
            rows.push(Row {
                feature: joined.unwrap_or(0),
                method: if silico { 2 } else { 1 },
                name: text(h, "name"),
                inchikey,
                formula: text(h, "formula"),
                adduct: ion.unwrap_or_else(|| text(h, "ion")),
                score: num(h, "score"),
                score_name: if silico {
                    "insilico".to_string()
                } else {
                    algorithm
                },
                delta_ppm: num(h, "mass_ppm"),
                delta_rt: num(h, "rt_delta_min"),
                fragments: num(h, "shared"),
                source: if joined.is_some() {
                    name.to_string()
                } else {
                    format!("{name}:{query}")
                },
                ..Row::default()
            });
        }
    }
    Ok(())
}

/// The candidates of the `screen/1` files: one row per structure of an isomer group, with the fragments found and the lists that name it.
fn read_screen(files: &[Named], n: usize, rows: &mut Vec<Row>) -> Result<()> {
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
                });
            }
        }
    }
    Ok(())
}

/// The candidate formulas of `formulas/1` files: `formula.ms1` (one object per feature) and `formula.ms2` (one per spectrum, each candidate naming its feature).
fn read_formulas(files: &[Named], n: usize, rows: &mut Vec<Row>) -> Result<()> {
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

/// The best first by the own score of the method; the order of the file breaks a tie.
fn best_first(a: &Row, b: &Row) -> std::cmp::Ordering {
    let s = |r: &Row| r.score.unwrap_or(f64::NEG_INFINITY);
    s(b).total_cmp(&s(a))
}

/// The 18 cells of one row, in the order of `HEADER`.
fn cells_of(r: &Row, d: Option<&Decision>, rank: usize, table: &Aligned) -> [String; 18] {
    let at = r.feature.checked_sub(1);
    let (mz, rt) = (at.map(|i| table.mz[i]), at.map(|i| table.rt[i]));
    [
        if r.feature > 0 {
            r.feature.to_string()
        } else {
            String::new()
        },
        fmt(mz, 6),
        fmt(rt, 4),
        d.map_or(String::new(), |d| d.level.clone()),
        d.map_or(String::new(), |d| d.why.clone()),
        METHODS[r.method].to_string(),
        rank.to_string(),
        r.name.clone(),
        r.inchikey.clone(),
        r.formula.clone(),
        r.adduct.clone(),
        fmt(r.score, 6),
        r.score_name.clone(),
        fmt(r.delta_ppm, 3),
        fmt(r.delta_rt, 3),
        fmt(r.fragments, 0),
        r.listed_in.clone(),
        r.source.clone(),
    ]
}

fn ranked_indices(rows: &[Row]) -> Vec<usize> {
    // stable sort: feature, method, then the score; rank counts inside (feature, method)
    // sortc::by needs Copy data: sort the indices, then walk the rows in that order
    let key = |r: &Row| (r.feature.wrapping_sub(1), r.method);
    let mut order: Vec<usize> = (0..rows.len()).collect();
    sortc::by(&mut order, |&a, &b| {
        let (x, y) = (&rows[a], &rows[b]);
        key(x).cmp(&key(y)).then_with(|| best_first(x, y))
    });
    order
}

/// `export.annotations`: the CSV of the inputs under `p`.
pub fn export_made(p: &Params, inp: &Inputs) -> Result<Made> {
    let min =
        if p.min_level.is_empty() {
            None
        } else {
            Some(level_rank(&p.min_level).ok_or_else(|| {
                Error::new("err.flow.annotations.level").with("level", &p.min_level)
            })?)
        };
    let (table, _) = read_table(inp.table)?;
    let n = table.len();
    let mut rows: Vec<Row> = Vec::new();
    let decisions = read_annot(inp.annot, n, &mut rows)?;
    read_candidates(inp.candidates, n, &mut rows)?;
    read_screen(inp.screen, n, &mut rows)?;
    read_formulas(inp.formulas, n, &mut rows)?;
    // the lists go to the rows of the exact validated InChIKey they were looked up for, a suspect already has its own
    for r in rows.iter_mut().filter(|r| r.feature > 0 && r.method < 3) {
        if let Some(d) = &decisions[r.feature - 1]
            && is_inchikey(&d.entry)
            && d.entry.trim().eq_ignore_ascii_case(r.inchikey.trim())
        {
            r.listed_in.clone_from(&d.listed);
        }
    }
    let sep = p.separator;
    let mut csv = HEADER.join(&sep.to_string());
    let has_isomers = rows.iter().any(|r| !r.isomers.is_empty());
    if has_isomers {
        csv.push(sep);
        csv.push_str("standard_isomers");
    }
    csv.push('\n');
    let (mut unjoined, mut last, mut rank) = (0, (usize::MAX, usize::MAX, ""), 0);
    for i in ranked_indices(&rows) {
        let r = &rows[i];
        let d = (r.feature > 0)
            .then(|| decisions[r.feature - 1].as_ref())
            .flatten();
        if let Some(m) = min
            && !d.and_then(|d| level_rank(&d.level)).is_some_and(|k| k <= m)
        {
            continue;
        }
        let key = (
            r.feature,
            r.method,
            if r.feature == 0 {
                r.source.as_str()
            } else {
                ""
            },
        );
        rank = if key == last { rank + 1 } else { 1 };
        last = key;
        if rank > p.top_per_method {
            continue;
        }
        if r.feature == 0 {
            unjoined += 1;
        }
        let cells = cells_of(r, d, rank, &table);
        let line: Vec<String> = cells.iter().map(|c| quote(c, sep)).collect();
        csv.push_str(&line.join(&sep.to_string()));
        if has_isomers {
            csv.push(sep);
            csv.push_str(&quote(&r.isomers, sep));
        }
        csv.push('\n');
    }
    Ok(Made { csv, unjoined })
}

#[path = "flow_export_annot_pack.rs"]
mod pack;
pub use pack::{export_text_packed, unpack};

#[cfg(test)]
#[path = "flow_export_annot_tests.rs"]
mod tests;
