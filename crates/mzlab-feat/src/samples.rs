//! The samples of a series as the table of features reads them: a type, a time, a replicate, a group and a concentration for every file. It is a reduced
//! view of the `samples/1` document (`docs/schemi/samples-1.json`), the only format on disk and on the wire: `to_json` writes one, `from_json` reads one.
//! It is proposed from the file names by `mzlab_core::samples::propose` (the one parser of `samples/1`) and edited by the user; the SHA-256 of its canonical JSON goes in the `.mzflow`.
//! Changing a metadatum does not change the detection (the `.mzfeat` is the same): only the views and the identities read it.

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::project::guess_sample;
use mzlab_core::samples;

use crate::store_base::Origin;

/// Types of a sample, in the order of the schema.
pub const KINDS: [&str; 7] = ["sample", "blank", "dark", "t0", "qc", "std", "calibration"];

/// One file of the series.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub file: String,
    pub sha256: String,
    /// One of `KINDS`.
    pub kind: String,
    pub time_min: Option<f64>,
    /// 1-based among the files with the same type, time and concentration (with its unit: 1 ppb and 1 ppm are two levels).
    pub replicate: u32,
    pub group: String,
    /// The group the user gave the file, else its series: with the role, the concentration and the time, the condition whose files are replicates.
    pub condition: String,
    pub conc: Option<f64>,
    pub unit: Option<String>,
    /// 1-based position of the injection.
    pub order: u32,
    /// The file is an internal standard (normalisation by the standard).
    pub istd: bool,
    pub note: String,
    /// The file is a second injection of the vial of another file (`-R` / `_R` in the ID): not an independent replicate.
    pub reinjection: bool,
    /// The sample the file belongs to, as `samples/1` gives it (a re-injection shares it with its first injection).
    pub sample_id: String,
    /// The series (experiment) as `samples/1` gives it: with the role and the sample ID it ties a re-injection to its first injection.
    pub series: String,
    /// Of a blank, as `samples/1` gives it: `solvent`, `procedure` or `wash`.
    pub blank_kind: Option<String>,
}

impl Sample {
    /// The unit of the concentration, none without one.
    pub fn conc_unit(&self) -> Option<&str> {
        self.conc.and(self.unit.as_deref())
    }
}

/// The metadata proposed for `files` (`(name, SHA-256)` in the order of injection, as in the table): the roles and times of
/// `mzlab_core::samples::propose` in the vocabulary of `samples/1` (an infusion takes the type and time of the old rules, a QC its time; no series; replicates by type, time and concentration).
pub fn propose(files: &[(String, String)]) -> Vec<Sample> {
    let named: Vec<(String, String, String)> = files
        .iter()
        .map(|(n, s)| (n.clone(), s.clone(), String::new()))
        .collect();
    let mut out: Vec<Sample> = Vec::with_capacity(files.len());
    for c in samples::propose(&named) {
        let (kind, time_min) = match c.kind.as_str() {
            "infusion" => (
                samples::table_kind_of_name(&c.file),
                guess_sample(&c.file).1,
            ),
            "qc" => ("qc", guess_sample(&c.file).1),
            k => (k, c.time_min),
        };
        let replicate = 1 + out
            .iter()
            .filter(|s| {
                s.kind == kind
                    && s.time_min == time_min
                    && s.conc == c.conc
                    && s.conc_unit() == c.conc_unit()
            })
            .count() as u32;
        let group = if matches!(kind, "sample" | "std" | "calibration") {
            ""
        } else {
            kind
        };
        out.push(Sample {
            kind: kind.to_string(),
            time_min,
            replicate,
            group: group.to_string(),
            condition: String::new(),
            conc: c.conc,
            unit: c.unit,
            order: c.order,
            istd: false,
            note: String::new(),
            reinjection: false,
            sample_id: String::new(),
            series: c.series,
            blank_kind: c.blank_kind,
            file: c.file,
            sha256: c.sha256,
        });
    }
    out
}

/// Whether every file the samples know has a place of its own in the run (0 = not known).
pub fn in_run_order<'a>(files: impl IntoIterator<Item = &'a Sample>) -> bool {
    let known = files.into_iter().filter(|s| s.kind != "other");
    let mut places: Vec<u32> = known.map(|s| s.order).collect();
    crate::sortc::by(&mut places, |a, b| a.cmp(b));
    places.first().is_some_and(|p| *p > 0) && places.windows(2).all(|w| w[0] != w[1])
}

/// The `samples/1` entry of one sample (a time is written by the user, so confirmed).
fn core_of(s: &Sample) -> samples::Sample {
    let mut c = samples::Sample::new(&s.file, &s.sha256, s.order);
    c.kind = s.kind.clone();
    c.set_time(s.time_min, "min");
    c.time_confirmed = s.time_min.is_some();
    c.replicate = s.replicate;
    c.conc = s.conc;
    c.unit = s.unit.clone();
    c.istd = s.istd;
    c.note = s.note.clone();
    c.reinjection = s.reinjection;
    c.sample_id = s.sample_id.clone();
    c.blank_kind = s.blank_kind.clone();
    c
}

/// The canonical `samples/1` of the samples (the group is derived from the type when read back, so it is not written).
pub fn to_json(samples: &[Sample]) -> String {
    samples::to_json(&samples.iter().map(core_of).collect::<Vec<_>>())
}

/// The `samples/1` proposed for `files`: `propose`, with the series the names tell when the samples are of two or more. Without it the files of two
/// series at the same time would count as replicates. One series, or none, is written as `propose` gives it.
pub fn propose_json(files: &[(String, String)]) -> String {
    let mut list: Vec<_> = propose(files).iter().map(core_of).collect();
    let named: Vec<_> = files
        .iter()
        .map(|(n, s)| (n.clone(), s.clone(), String::new()))
        .collect();
    let told = samples::propose(&named);
    let mut series: Vec<&str> = told
        .iter()
        .filter(|c| c.role() == "sample" && c.time_min.is_some())
        .map(|c| c.series.as_str())
        .collect();
    crate::sortc::slice_ord(&mut series);
    series.dedup();
    if series.len() > 1 {
        for (c, t) in list.iter_mut().zip(&told) {
            if series.contains(&t.series.as_str()) {
                c.series.clone_from(&t.series);
            }
        }
        samples::number_replicates(&mut list);
    }
    samples::to_json(&list)
}

/// SHA-256 of the canonical JSON: what the `samples` operation of the `.mzflow` records and what the identities (L8) are tied to.
pub fn digest(samples: &[Sample]) -> String {
    sha256_hex(to_json(samples).as_bytes())
}

fn bad() -> Error {
    Error::new("error.badSamples")
}

/// Reads a `samples/1` document as the table of features sees it: an infusion takes the type its name would give (the table has no infusion role) and the
/// group is the type, but for a sample, a standard or a calibration; a pool goes with the QC files, as in `per_tp`; a type outside `KINDS` is `error.badSamples`.
pub fn from_json(bytes: &[u8]) -> Result<Vec<Sample>> {
    let mut out = Vec::new();
    for c in samples::from_json(bytes)? {
        let kind = match c.kind.as_str() {
            "infusion" => samples::table_kind_of_name(&c.file).to_string(),
            "pool" => "qc".to_string(),
            k => k.to_string(),
        };
        if !KINDS.contains(&kind.as_str()) {
            return Err(bad());
        }
        let group = if matches!(kind.as_str(), "sample" | "std" | "calibration") {
            String::new()
        } else {
            kind.clone()
        };
        out.push(Sample {
            file: c.file,
            sha256: c.sha256,
            kind,
            time_min: c.time_min,
            replicate: c.replicate,
            group,
            series: c.series.clone(),
            condition: if c.group.is_empty() {
                c.series
            } else {
                c.group
            },
            conc: c.conc,
            unit: c.unit,
            order: c.order,
            istd: c.istd,
            note: c.note,
            reinjection: c.reinjection,
            sample_id: c.sample_id,
            blank_kind: c.blank_kind,
        });
    }
    Ok(out)
}

/// The samples of the file as the engine of the statistics reads them: the role in `kind`, the condition (`series`) in `group`.
pub fn samples_of(bytes: &[u8]) -> Result<Vec<Sample>> {
    Ok(samples::from_json(bytes)?
        .into_iter()
        .map(|c| Sample {
            kind: c.role().to_string(),
            group: c.series.clone(),
            series: c.series,
            condition: String::new(),
            file: c.file,
            sha256: c.sha256,
            time_min: c.time_min,
            replicate: c.replicate,
            conc: c.conc,
            unit: c.unit,
            order: c.order,
            istd: c.istd,
            note: c.note,
            reinjection: c.reinjection,
            sample_id: c.sample_id,
            blank_kind: c.blank_kind,
        })
        .collect())
}

/// Why a column has no sure row in the samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    /// The row with its name is of the file of another column (its SHA-256 says so): the names were exchanged.
    Exchanged,
    /// Several rows fit it and give different roles, times or conditions.
    Ambiguous,
}

/// The rows of column `k` of a table with the columns `inputs` (name, SHA-256; empty when unknown): the SHA-256 decides, else the name. A row with the name but
/// another SHA-256 still counts, because a table made from a converted copy keeps the name of the original and the SHA-256 of the copy
/// (`by_name_only` marks it; `inputs_in` gives a centroided copy the SHA-256 of its original first); never when that SHA-256 is the one of another column. `id` gives the name and the SHA-256 of a row. No row is an empty list.
pub(crate) fn rows_of<'a, T>(
    all: &'a [T],
    id: impl Fn(&T) -> (&str, &str),
    inputs: &[(String, String)],
    k: usize,
) -> std::result::Result<Vec<&'a T>, Doubt> {
    let (name, sha) = &inputs[k];
    let named: Vec<&T> = all.iter().filter(|s| id(s).0 == name).collect();
    // a table made without a SHA-256 can hold the name in its place
    if !sha.is_empty() && sha != name {
        let same = |s: &&T| id(s).1 == sha;
        let both: Vec<&T> = named.iter().copied().filter(same).collect();
        if !both.is_empty() {
            return Ok(both);
        }
        let same: Vec<&T> = all.iter().filter(same).collect();
        if !same.is_empty() {
            return Ok(same);
        }
    }
    not_of_other(named, |s| id(s).1, inputs, k)
}

/// The rows found by name for column `k` without those whose SHA-256 is the one of another column; `Exchanged` when no row is left.
fn not_of_other<'a, T>(
    rows: Vec<&'a T>,
    sha: impl Fn(&T) -> &str,
    inputs: &[(String, String)],
    k: usize,
) -> std::result::Result<Vec<&'a T>, Doubt> {
    let of_other = |s: &&T| {
        let row = sha(s);
        !row.is_empty() && (0..inputs.len()).any(|j| j != k && inputs[j].1 == row)
    };
    let known = !rows.is_empty();
    let free: Vec<&T> = rows.into_iter().filter(|s| !of_other(s)).collect();
    if known && free.is_empty() {
        return Err(Doubt::Exchanged);
    }
    Ok(free)
}

/// Whether the row `file`, `row_sha` was given to the column `name`, `sha` by its name against its SHA-256: a converted copy, or a file that was replaced.
pub(crate) fn by_name_only((name, sha): (&str, &str), (file, row_sha): (&str, &str)) -> bool {
    file == name && !sha.is_empty() && sha != name && !row_sha.is_empty() && row_sha != sha
}

/// The columns of a table as the `samples/1` document `samples` knows them (name, SHA-256): a copy whose SHA-256 is in no row goes by the one of the file it was
/// made from, so a centroided series matches the samples of its files. Every other column keeps its own; a document that cannot be read is for its reader to refuse.
pub fn inputs_in(origin: Origin, samples: &[u8]) -> Vec<(String, String)> {
    if (0..origin.inputs.len()).all(|k| origin.original(k).is_none()) {
        return origin.inputs;
    }
    let rows = samples::from_json(samples).unwrap_or_default();
    identities(&origin, |sha| rows.iter().any(|s| s.sha256 == sha))
}

/// The inputs of `origin`, each with its own SHA-256 when `known` has it or there is no other, else with the one of the file it is a copy of.
pub(crate) fn identities(origin: &Origin, known: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let inputs = origin.inputs.iter().enumerate();
    inputs
        .map(|(k, (name, sha))| {
            let original = origin.original(k).filter(|_| !known(sha));
            (name.clone(), original.unwrap_or(sha).to_string())
        })
        .collect()
}

/// The names of the columns `cols` (the rows `columns` gave to `inputs`) taken by name against their SHA-256.
pub(crate) fn taken_by_name<'a>(inputs: &'a [(String, String)], cols: &[Sample]) -> Vec<&'a str> {
    let pairs = inputs.iter().zip(cols);
    pairs
        .filter(|((name, sha), c)| by_name_only((name, sha), (&c.file, &c.sha256)))
        .map(|((name, _), _)| name.as_str())
        .collect()
}

/// Adds `files_by_name` (the names of `taken_by_name`) to the JSON object `text`; the same bytes when there is none.
pub(crate) fn with_by_name(mut text: String, names: &[&str]) -> String {
    if names.is_empty() || text.pop() != Some('}') {
        return text;
    }
    let mut o = mzlab_core::json::Out::default();
    o.raw(",\"files_by_name\":[");
    for (i, n) in names.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" }).str(n);
    }
    o.raw("]}");
    text + &o.0
}

/// The one row of a column by `rows_of`. `like` finds the rows whose name is the same but for the extension (a converted file),
/// asked last and never when their SHA-256 is the one of another column.
pub fn row_of<'a>(
    all: &'a [Sample],
    inputs: &[(String, String)],
    k: usize,
    like: impl Fn(&Sample) -> bool,
) -> std::result::Result<Option<&'a Sample>, Doubt> {
    let mut rows = rows_of(all, |s| (&s.file, &s.sha256), inputs, k)?;
    if rows.is_empty() {
        let named = all.iter().filter(|s| like(s)).collect();
        rows = not_of_other(named, |s| &s.sha256, inputs, k)?;
    }
    let what = |s: &'a Sample| (&s.kind, s.time_min, &s.group, s.conc, s.conc_unit());
    if rows.iter().any(|s| what(s) != what(rows[0])) {
        return Err(Doubt::Ambiguous);
    }
    Ok(rows.first().copied())
}

/// The sample of each column of the table (`inputs` of its meta) by `row_of`; a column the samples do not know is no condition and no blank, one they
/// give to another file is `error.badSamples` with its name in `file`.
pub fn columns(inputs: &[(String, String)], all: &[Sample]) -> Result<Vec<Sample>> {
    let unknown = |file: &str, sha256: &str| Sample {
        file: file.to_string(),
        sha256: sha256.to_string(),
        kind: "other".into(),
        time_min: None,
        replicate: 1,
        group: String::new(),
        condition: String::new(),
        conc: None,
        unit: None,
        order: 1,
        istd: false,
        note: String::new(),
        reinjection: false,
        sample_id: String::new(),
        series: String::new(),
        blank_kind: None,
    };
    inputs
        .iter()
        .enumerate()
        .map(|(k, (name, sha))| {
            let row = row_of(all, inputs, k, |_| false);
            let row = row.map_err(|_| bad().with("file", name.clone()))?;
            Ok(row.cloned().unwrap_or_else(|| unknown(name, sha)))
        })
        .collect()
}
