//! Results of other programs read back into the rows of a table: the tables of SIRIUS 6 (`structure_identifications.tsv`, `formula_identifications.tsv`,
//! `canopus_structure_summary.tsv`, `spectral_matches.tsv`) and of GNPS2 (`merged_results_with_gnps.tsv`), each given as text and known by its columns. The answer is a `candidates/1`
//! whose hits say where they come from (`program`, `source`); the feature id of both programs is the row id, so nothing is matched by m/z and RT.
//! A CSI:FingerID structure is a prediction (`source: insilico`): the level step never reads it as library evidence, so it cannot raise a level alone.
//! The readers of the Attributio campaign (`attributio::readers`) parse the same columns from a folder; they live behind a feature this module must not
//! need (the site's table module is built without it), so only the name cleaner is shared (`hit_name`), and the CLI tests compare the two readings.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out};

use super::hit_name::clean_library_hit_name;
use crate::sortc::SortC;

/// Most unknown row ids named in a report; the count is always whole.
const MAX_UNKNOWN: usize = 20;
/// GNPS2 hits within this mass error are the compound itself, the others are analogues (the tolerance of the campaign default).
const GNPS_TOL_PPM: f64 = 10.0;

/// The columns that hold the precursor m/z of a feature.
const MASS: [&str; 3] = ["ionMass", "SpecMZ", "precursorMz"];

fn unreadable() -> Error {
    Error::new("err.attrib.return")
}

/// A delimited text: the header and the records, quotes and Windows line ends read, a byte-order mark dropped.
struct Table {
    cols: Vec<String>,
    rows: Vec<Vec<String>>,
}

fn records(text: &str, sep: char) -> Vec<Vec<String>> {
    let (mut out, mut rec, mut cell) = (Vec::new(), Vec::new(), String::new());
    let (mut quoted, mut any) = (false, false);
    let mut it = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .chars()
        .peekable();
    while let Some(c) = it.next() {
        any = true;
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => rec.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                rec.push(std::mem::take(&mut cell));
                out.push(std::mem::take(&mut rec));
                any = false;
            }
            c => cell.push(c),
        }
    }
    if any {
        rec.push(cell);
        out.push(rec);
    }
    out.retain(|r| !(r.len() == 1 && r[0].is_empty()));
    out
}

impl Table {
    fn parse(text: &str) -> Result<Table> {
        let sep = if text.lines().next().is_some_and(|l| l.contains('\t')) {
            '\t'
        } else {
            ','
        };
        let mut r = records(text, sep).into_iter();
        let cols = r.next().ok_or_else(unreadable)?;
        let width = cols.len();
        let rows: Vec<Vec<String>> = r.collect();
        // a record wider than the header is a damaged file, a shorter one is padded
        if rows.iter().any(|x| x.len() > width) {
            return Err(unreadable());
        }
        Ok(Table { cols, rows })
    }

    fn has(&self, col: &str) -> bool {
        self.cols.iter().any(|c| c == col)
    }

    /// The text of a cell; empty and `nan` are missing.
    fn text(&self, r: usize, col: &str) -> Option<&str> {
        let k = self.cols.iter().position(|c| c == col)?;
        let v = self.rows[r].get(k)?.trim();
        (!v.is_empty() && !v.eq_ignore_ascii_case("nan")).then_some(v)
    }

    /// The number of a cell; missing, `Infinity` and `-Infinity` give `None`.
    fn num(&self, r: usize, col: &str) -> Option<f64> {
        self.text(r, col)?
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }

    /// The feature id of a row: a whole number, from the first of the columns the table has. `feature_7`, the name of a row in a `.ms` file, is 7.
    fn id(&self, r: usize, cols: &[&str]) -> Option<i64> {
        let c = cols.iter().find(|c| self.has(c))?;
        let text = self.text(r, c)?;
        let v: f64 = text.strip_prefix("feature_").unwrap_or(text).parse().ok()?;
        (v.is_finite() && v.fract() == 0.0).then_some(v as i64)
    }
}

/// What a file is, from its columns.
#[derive(Clone, Copy)]
enum Kind {
    Structure,
    Formula,
    Canopus,
    Spectral,
    Gnps,
}

const SIRIUS_ID: [&str; 2] = ["mappingFeatureId", "SIRIUS_mappingFeatureId"];
/// The score columns of the formula table: the first is on 0 to 1, older versions of SIRIUS 6 have only the second.
const SCORE: [&str; 2] = ["SiriusScoreNormalized", "SiriusScore"];

impl Kind {
    fn of(t: &Table) -> Option<Kind> {
        if t.has("#Scan#") && t.has("Compound_Name") {
            Some(Kind::Gnps)
        } else if !SIRIUS_ID.iter().any(|c| t.has(c)) {
            None
        } else if t.has("NPC#pathway") {
            Some(Kind::Canopus)
        } else if t.has("referenceName") && t.has("similarity") {
            Some(Kind::Spectral)
        } else if t.has("molecularFormula") && t.has("smiles") {
            Some(Kind::Structure)
        } else if t.has("molecularFormula") && SCORE.iter().any(|c| t.has(c)) {
            Some(Kind::Formula)
        } else {
            None
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Structure => "structure_identifications",
            Kind::Formula => "formula_identifications",
            Kind::Canopus => "canopus_structure_summary",
            Kind::Spectral => "spectral_matches",
            Kind::Gnps => "merged_results_with_gnps",
        }
    }
}

/// The ids a file names, whether each is a row of the table or not.
struct Report {
    kind: Kind,
    rows: usize,
    matched: usize,
    unknown: Vec<i64>,
    /// Ids that are rows of the table but whose precursor m/z is not the row's (a file of the other polarity or of another table): never put on the row.
    mismatch: Vec<i64>,
}

impl Report {
    /// Counts one id; true when it is a row of the table (`1..=n`, the ids `features fbmn` and the SIRIUS export write).
    fn see(&mut self, id: Option<i64>, n_rows: usize) -> Option<i64> {
        self.rows += 1;
        match id {
            Some(i) if i >= 1 && (i as u64) <= n_rows as u64 => {
                self.matched += 1;
                Some(i)
            }
            Some(i) => {
                self.unknown.push(i);
                None
            }
            None => {
                self.unknown.push(0);
                None
            }
        }
    }

    fn write(&self, o: &mut Out) {
        o.raw("{\"file\":")
            .str(self.kind.name())
            .raw(",\"rows\":")
            .int(self.rows as i64)
            .raw(",\"matched\":")
            .int(self.matched as i64)
            .raw(",\"unknown\":")
            .int(self.unknown.len() as i64)
            .raw(",\"unknown_ids\":[");
        for (i, id) in self.unknown.iter().take(MAX_UNKNOWN).enumerate() {
            o.raw(if i > 0 { "," } else { "" }).int(*id);
        }
        o.raw("],\"mismatch\":")
            .int(self.mismatch.len() as i64)
            .raw(",\"mismatch_ids\":[");
        for (i, id) in self.mismatch.iter().take(MAX_UNKNOWN).enumerate() {
            o.raw(if i > 0 { "," } else { "" }).int(*id);
        }
        o.raw("]}");
    }
}

/// One hit of the answer, before it is written.
struct Hit {
    id: i64,
    name: String,
    source: &'static str,
    program: &'static str,
    table: &'static str,
    algorithm: &'static str,
    inchikey: String,
    smiles: String,
    formula: String,
    score: Option<f64>,
    score_exact: Option<f64>,
    shared: Option<f64>,
    delta: f64,
}

impl Hit {
    fn write(&self, o: &mut Out) {
        o.raw("{\"query\":")
            .str(&self.id.to_string())
            .raw(",\"name\":")
            .str(&self.name)
            .raw(",\"source\":")
            .str(self.source)
            .raw(",\"program\":")
            .str(self.program)
            .raw(",\"table\":")
            .str(self.table)
            .raw(",\"algorithm\":")
            .str(self.algorithm)
            .raw(",\"inchikey\":")
            .str(&self.inchikey)
            .raw(",\"smiles\":")
            .str(&self.smiles)
            .raw(",\"formula\":")
            .str(&self.formula)
            .raw(",\"score\":")
            .opt(self.score.map(|v| round(v, 6)))
            .raw(",\"score_exact\":")
            .opt(self.score_exact.map(|v| round(v, 6)))
            .raw(",\"shared\":")
            .opt(self.shared)
            .raw(",\"precursor_delta\":")
            .num(self.delta)
            .raw("}");
    }
}

fn base(id: i64, kind: Kind, t: &Table, r: usize) -> Hit {
    let s = |c: &str| t.text(r, c).unwrap_or("").to_string();
    Hit {
        id,
        name: String::new(),
        source: "sirius_library",
        program: if matches!(kind, Kind::Gnps) {
            "gnps2"
        } else {
            "sirius"
        },
        table: kind.name(),
        algorithm: "",
        inchikey: s("InChIkey2D"),
        smiles: String::new(),
        formula: String::new(),
        score: None,
        score_exact: None,
        shared: None,
        delta: 0.0,
    }
}

/// CSI:FingerID: the structure SIRIUS proposes. The Approximate confidence is the score (the one gated by COSMIC), the Exact one is kept beside it.
fn structure(t: &Table, r: usize, id: i64) -> Hit {
    let s = |c: &str| t.text(r, c).unwrap_or("").to_string();
    Hit {
        name: s("name"),
        source: "insilico",
        algorithm: "csi_fingerid",
        smiles: s("smiles"),
        formula: s("molecularFormula"),
        score: t.num(r, "ConfidenceScoreApproximate"),
        score_exact: t.num(r, "ConfidenceScoreExact"),
        ..base(id, Kind::Structure, t, r)
    }
}

/// The molecular formula SIRIUS ranks first, a prediction with no name and no structure.
fn formula(t: &Table, r: usize, id: i64) -> Hit {
    Hit {
        source: "insilico",
        algorithm: "sirius_formula",
        formula: t.text(r, "molecularFormula").unwrap_or("").to_string(),
        score: t.num(r, "SiriusScoreNormalized"),
        ..base(id, Kind::Formula, t, r)
    }
}

fn spectral(t: &Table, r: usize, id: i64) -> Hit {
    Hit {
        name: t.text(r, "referenceName").unwrap_or("").to_string(),
        algorithm: "sirius_similarity",
        score: t.num(r, "similarity"),
        shared: t.num(r, "sharedPeaks"),
        ..base(id, Kind::Spectral, t, r)
    }
}

/// GNPS2: a hit with a mass shift is an analogue of the library compound, not the compound.
fn gnps(t: &Table, r: usize, id: i64) -> (Hit, bool) {
    let md = t.num(r, "MassDiff").map(f64::abs);
    let exact = match (md, t.num(r, "SpecMZ")) {
        (Some(m), Some(mz)) => m / mz * 1e6 <= GNPS_TOL_PPM,
        _ => false,
    };
    let ik = ["InChIKey-Planar", "InChIKey"]
        .into_iter()
        .find_map(|c| t.text(r, c))
        .unwrap_or("");
    let name = clean_library_hit_name(t.text(r, "Compound_Name").unwrap_or("nan"));
    let h = Hit {
        name,
        source: "gnps2",
        algorithm: if exact { "cosine" } else { "modified_cosine" },
        inchikey: ik.to_string(),
        smiles: t.text(r, "Smiles").unwrap_or("").to_string(),
        score: t.num(r, "MQScore"),
        shared: t.num(r, "SharedPeaks"),
        delta: if exact { 0.0 } else { md.unwrap_or(0.0) },
        ..base(id, Kind::Gnps, t, r)
    };
    (h, exact)
}

/// The best of each feature: exact matches first, then the higher score (the first of equals stays).
fn best_per_id(mut v: Vec<(Hit, bool)>) -> Vec<Hit> {
    v.sortc_by(|a, b| {
        b.1.cmp(&a.1).then(
            b.0.score
                .unwrap_or(f64::NEG_INFINITY)
                .partial_cmp(&a.0.score.unwrap_or(f64::NEG_INFINITY))
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    let mut seen = Vec::new();
    v.into_iter()
        .filter(|(h, _)| {
            let new = !seen.contains(&h.id);
            seen.push(h.id);
            new
        })
        .map(|(h, _)| h)
        .collect()
}

fn class_entry(o: &mut Out, t: &Table, r: usize, id: i64) {
    const NAMES: [&str; 5] = [
        "NPC#pathway",
        "NPC#superclass",
        "NPC#class",
        "ClassyFire#superclass",
        "ClassyFire#class",
    ];
    // the column of a probability is the class column and ` Probability` (ClassyFire#superclass has a lower-case one)
    let prob = |c: &str| {
        t.num(r, &format!("{c} Probability"))
            .or_else(|| t.num(r, &format!("{c} probability")))
    };
    o.raw("{\"query\":")
        .str(&id.to_string())
        .raw(",\"classes\":[");
    for (i, c) in NAMES.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(t.text(r, c).unwrap_or(""))
            .raw(",\"probability\":")
            .opt(prob(c).map(|v| round(v, 6)))
            .raw("}");
    }
    o.raw("]}");
}

/// A `candidates/1` from the texts of result tables of SIRIUS and GNPS2. `n_rows` is the size of the table the ids must belong to; an id outside it is
/// counted and named in `report`, never dropped in silence. A text that is none of the five tables is `err.attrib.return`.
/// `mz_ok(row_id, mz)` says whether `mz` is a precursor of that row of the table (its own m/z, or one of the ions of its family): a hit whose file names a precursor
/// that the row does not have is counted as `mismatch` and not returned, so a table of the other polarity cannot put its names on the wrong rows.
pub fn candidates_from(
    texts: &[&str],
    n_rows: usize,
    mz_ok: &dyn Fn(i64, f64) -> bool,
) -> Result<String> {
    let (mut hits, mut classes, mut reports) = (Vec::new(), Out::default(), Vec::new());
    let mut c_first = true;
    for text in texts {
        let t = Table::parse(text)?;
        let kind = Kind::of(&t).ok_or_else(unreadable)?;
        let mut rep = Report {
            kind,
            rows: 0,
            matched: 0,
            unknown: Vec::new(),
            mismatch: Vec::new(),
        };
        let ids: &[&str] = if matches!(kind, Kind::Gnps) {
            &["#Scan#"]
        } else {
            &SIRIUS_ID
        };
        let mut found = Vec::new();
        for r in 0..t.rows.len() {
            let Some(id) = rep.see(t.id(r, ids), n_rows) else {
                continue;
            };
            let off = MASS
                .iter()
                .find_map(|c| t.num(r, c))
                .filter(|&m| !mz_ok(id, m));
            if off.is_some() {
                rep.matched -= 1;
                rep.mismatch.push(id);
                continue;
            }
            match kind {
                Kind::Structure => hits.push(structure(&t, r, id)),
                Kind::Formula => hits.push(formula(&t, r, id)),
                Kind::Spectral => found.push((spectral(&t, r, id), true)),
                Kind::Gnps => found.push(gnps(&t, r, id)),
                Kind::Canopus => {
                    classes.raw(if std::mem::take(&mut c_first) {
                        ""
                    } else {
                        ","
                    });
                    class_entry(&mut classes, &t, r, id);
                }
            }
        }
        // SIRIUS keeps the best similarity per feature, GNPS2 the best by exactness and score
        if matches!(kind, Kind::Spectral) {
            found.sortc_by(|a, b| {
                b.0.score
                    .unwrap_or(f64::NEG_INFINITY)
                    .partial_cmp(&a.0.score.unwrap_or(f64::NEG_INFINITY))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        hits.extend(best_per_id(found));
        reports.push(rep);
    }
    let mut o = Out::default();
    o.raw("{\"format\":\"candidates/1\",\"step\":\"attrib.return@1\",\"algorithm\":\"external\",\"hits\":[");
    for (i, h) in hits.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        h.write(&mut o);
    }
    o.raw("],\"classes\":[")
        .raw(&classes.0)
        .raw("],\"report\":[");
    for (i, r) in reports.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        r.write(&mut o);
    }
    o.raw("]}");
    Ok(o.0)
}
