//! Compares a package with the original records it was made from (#6251), one by one through the source identifier:
//! `cargo run --release -p mzlab-lib --example round_trip -- PACKAGE.mzlib RECORDS.(txt|mgf)[@N]...`, `@N` the peak cap the package used for that file.
//! The originals (MassBank text or MGF) are read here by a plain line reader, not by the library parser, so what the parser leaves behind is seen too.
//! JSON on stdout: how each stored field compares, the fields a package has no place for, the peaks that came back, and the identifiers that do not
//! lead back to one original. No value of a record is printed.
use mzlab_lib::clean::{clean, CleanOpts, MAX_PEAKS};
use mzlab_lib::io::{FileIo, Source};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, MAX_FIELD_BYTES};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, Seek};

/// An original record: its lines as key and value (a MassBank subkey joins its key: `CH$LINK INCHIKEY`), and its peaks.
#[derive(Default)]
pub struct Original {
    fields: Vec<(String, String)>,
    peaks: Vec<(f64, f64)>,
    /// Inside `PK$ANNOTATION`, whose lines look like peaks.
    notes: bool,
}

const SUBKEYED: [&str; 5] = [
    "CH$LINK",
    "AC$MASS_SPECTROMETRY",
    "AC$CHROMATOGRAPHY",
    "MS$FOCUSED_ION",
    "MS$DATA_PROCESSING",
];
/// Values that state nothing.
const EMPTY: [&str; 6] = ["", "N/A", "NA", "UNKNOWN", "INCHI=N/A", "0"];

impl Original {
    fn get(&self, keys: &[&str]) -> Option<&str> {
        keys.iter()
            .flat_map(|k| self.fields.iter().filter(move |(name, _)| name == k))
            .map(|(_, v)| v.as_str())
            .find(|v| !EMPTY.iter().any(|e| v.eq_ignore_ascii_case(e)))
    }

    fn line(&mut self, line: &str) {
        let line = line.trim_end();
        if line.starts_with(' ') && self.notes {
            return;
        }
        if line.starts_with([' ', '\t']) || line.starts_with(|c: char| c.is_ascii_digit()) {
            let mut n = line.split_whitespace().map_while(|w| w.parse().ok());
            if let (Some(m), Some(i)) = (n.next(), n.next()) {
                self.peaks.push((m, i));
            }
            return;
        }
        // `KEY: value` (MassBank) or `KEY=value` (MGF): the sign that comes first
        let Some(at) = line.find([':', '=']) else {
            return;
        };
        let (key, value) = (&line[..at], line[at + 1..].trim());
        self.notes = key == "PK$ANNOTATION";
        let (key, value) = match value.split_once(' ') {
            Some((sub, v)) if SUBKEYED.contains(&key) => (format!("{key} {sub}"), v.trim()),
            _ => (key.to_ascii_uppercase(), value),
        };
        self.fields.push((key, value.to_string()));
    }
}

/// Calls `each` for the records of a MassBank text (they end with `//`) or of an MGF (`BEGIN IONS` … `END IONS`).
pub fn originals(input: impl BufRead, mut each: impl FnMut(Original)) -> std::io::Result<()> {
    let mut rec = Original::default();
    for line in input.lines() {
        let line = line?;
        match line.trim() {
            "BEGIN IONS" => rec = Original::default(),
            "//" | "END IONS" => each(std::mem::take(&mut rec)),
            _ => rec.line(&line),
        }
    }
    Ok(())
}

/// Where a stored field comes from: its name, the keys of the originals in the order they count, the stored text.
type Stored = (&'static str, &'static [&'static str], fn(&Meta) -> &str);
const FIELDS: [Stored; 8] = [
    ("license", &["LICENSE"], |m| &m.license),
    ("name", &["NAME", "CH$NAME", "RECORD_TITLE"], |m| &m.name),
    (
        "adduct",
        &[
            "MS$FOCUSED_ION PRECURSOR_TYPE",
            "MS$FOCUSED_ION ION_TYPE",
            "ADDUCT",
        ],
        |m| &m.adduct,
    ),
    (
        "collision_energy",
        &["AC$MASS_SPECTROMETRY COLLISION_ENERGY", "COLLISION_ENERGY"],
        |m| &m.ce,
    ),
    (
        "instrument",
        &[
            "AC$INSTRUMENT_TYPE",
            "AC$INSTRUMENT",
            "INSTRUMENT_TYPE",
            "SOURCE_INSTRUMENT",
        ],
        |m| &m.instrument,
    ),
    ("formula", &["CH$FORMULA", "FORMULA"], |m| &m.formula),
    (
        "inchikey",
        &["CH$LINK INCHIKEY", "INCHIKEY", "INCHIAUX"],
        |m| &m.inchikey,
    ),
    ("smiles", &["CH$SMILES", "SMILES"], |m| &m.smiles),
];
/// Notices and names that must be inside the stored `authors`.
const CREDITS: [&str; 5] = ["AUTHORS", "COPYRIGHT", "PUBLICATION", "PI", "DATACOLLECTOR"];
/// The identifier (compared by the search itself) and what is read into numbers or used to choose the record: not a loss.
const NUMBERS: [&str; 18] = [
    "ACCESSION",
    "USI",
    "SPECTRUMID",
    "PEPMASS",
    "MS$FOCUSED_ION PRECURSOR_M/Z",
    "CHARGE",
    "IONMODE",
    "RTINSECONDS",
    "MSLEVEL",
    "INCHI",
    "CH$IUPAC",
    "PK$NUM_PEAK",
    "PK$PEAK",
    "NUM PEAKS",
    "AC$MASS_SPECTROMETRY MS_TYPE",
    "AC$MASS_SPECTROMETRY ION_MODE",
    "AC$MASS_SPECTROMETRY IONIZATION",
    "AC$CHROMATOGRAPHY RETENTION_TIME",
];

#[derive(Default)]
pub struct Report {
    records: u64,
    in_package: u64,
    fields: BTreeMap<String, BTreeMap<&'static str, u64>>,
    not_stored: BTreeMap<String, u64>,
    peaks: BTreeMap<&'static str, u64>,
    precursor_changed: u64,
    max_mz_error: f64,
    max_intensity_error: f64,
}

impl Report {
    fn note(&mut self, field: &str, outcome: &'static str) {
        let row = self.fields.entry(field.into()).or_default();
        *row.entry(outcome).or_default() += 1;
    }

    fn metadata(&mut self, o: &Original, m: &Meta) {
        for (field, keys, stored) in FIELDS {
            let Some(v) = o.get(keys) else { continue };
            // `INCHIAUX` also holds other text
            if field == "inchikey" && v.split('-').next().is_none_or(|b| b.len() != 14) {
                continue;
            }
            let s = stored(m);
            // mzmine writes an energy as a list, also of one value
            let v = v
                .strip_prefix('[')
                .and_then(|v| v.strip_suffix(']').filter(|_| field == "collision_energy"))
                .unwrap_or(v);
            self.note(
                field,
                if s == v {
                    "same"
                } else if s.is_empty() {
                    "missing"
                } else if s.len() + 4 > MAX_FIELD_BYTES && v.starts_with(s) {
                    "cut"
                } else {
                    "changed"
                },
            );
        }
        for key in CREDITS {
            // some GNPS records state a date or a number there
            let person = |v: &&str| {
                !matches!(key, "PI" | "DATACOLLECTOR") || v.contains(char::is_alphabetic)
            };
            if let Some(v) = o.get(&[key]).filter(person) {
                // the leader and the operator stand in for the authors only where a record names none
                let own = !matches!(key, "PI" | "DATACOLLECTOR") || o.get(&["AUTHORS"]).is_none();
                if own {
                    let there = m.authors.to_lowercase().contains(&v.to_lowercase());
                    self.note(
                        &key.to_ascii_lowercase(),
                        if there { "same" } else { "missing" },
                    );
                }
            }
        }
        let known = |k: &str| {
            NUMBERS.contains(&k)
                || CREDITS.contains(&k)
                || FIELDS.iter().any(|(_, keys, _)| keys.contains(&k))
        };
        let mut seen: Vec<&str> = Vec::new();
        for (k, v) in &o.fields {
            let more = k == "CH$NAME" && v != &m.name;
            let k = if more { "CH$NAME (further names)" } else { k };
            if (more || !known(k)) && !seen.contains(&k) {
                seen.push(k);
                *self.not_stored.entry(k.into()).or_default() += 1;
            }
        }
    }

    fn spectrum(&mut self, o: &Original, prec: f64, cap: usize, mz: &[f64], it: &[f64]) {
        let mut add = |k, n: usize| *self.peaks.entry(k).or_default() += n as u64;
        add("original", o.peaks.len());
        add("stored", mz.len());
        let (m, i): (Vec<f64>, Vec<f64>) = o.peaks.iter().copied().unzip();
        let opts = CleanOpts {
            max_peaks: cap,
            ..CleanOpts::default()
        };
        let (want_mz, want_it) = clean(prec, &m, &i, &opts);
        let top = want_it.iter().copied().fold(0.0, f64::max);
        let near = want_mz.len() == mz.len()
            && want_mz.iter().zip(mz).all(|(a, b)| (a - b).abs() < 1e-5)
            && want_it
                .iter()
                .zip(it)
                .all(|(a, b)| (a / top - b).abs() < 1e-4);
        add(
            "spectra_other_than_the_cleaned_original",
            usize::from(!near),
        );
        add(
            "spectra_with_every_peak",
            usize::from(near && mz.len() == m.len()),
        );
        if near {
            for ((a, b), (c, d)) in want_mz.iter().zip(mz).zip(want_it.iter().zip(it)) {
                self.max_mz_error = self.max_mz_error.max((a - b).abs());
                self.max_intensity_error = self.max_intensity_error.max((c / top - d).abs());
            }
        }
    }

    fn json(&self) -> Value {
        json!({"records": self.records, "in_package": self.in_package, "fields": self.fields, "not_stored": self.not_stored, "peaks": self.peaks,
            "precursor_changed": self.precursor_changed, "max_mz_error": self.max_mz_error, "max_relative_intensity_error": self.max_intensity_error})
    }
}

/// Compares the package with its sources (a name for the report, the peak cap, the records).
pub fn round_trip<S: Source, R: BufRead + Seek>(
    lib: &Library<S>,
    mut sources: Vec<(String, usize, R)>,
) -> Result<Value, Box<dyn std::error::Error>> {
    // identifier -> (first spectrum, how many share it, how many originals carry it)
    let mut ids: HashMap<String, (u32, u32, u32)> = HashMap::new();
    let mut nameless = 0;
    for i in 0..lib.n_spectra() {
        let id = lib.meta(i)?.accession;
        if id.is_empty() {
            nameless += 1;
        } else {
            ids.entry(id).or_insert((i, 0, 0)).1 += 1;
        }
    }
    let id_of = |o: &Original, ids: &HashMap<String, (u32, u32, u32)>| {
        [["ACCESSION"], ["USI"], ["SPECTRUMID"]]
            .iter()
            .filter_map(|k| o.get(k))
            .find(|id| ids.contains_key(*id))
            .map(String::from)
    };
    // two passes: an identifier that several originals carry does not say which one to compare
    for (_, _, input) in &mut sources {
        originals(&mut *input, |o| {
            if let Some(v) = id_of(&o, &ids).and_then(|id| ids.get_mut(&id)) {
                v.2 += 1;
            }
        })?;
        input.rewind()?;
    }
    let mut rows = Vec::new();
    for (name, cap, input) in sources {
        let mut rep = Report::default();
        let mut bad = None;
        originals(input, |o| {
            rep.records += 1;
            let Some(&(i, 1, 1)) = id_of(&o, &ids).and_then(|id| ids.get(&id)) else {
                return;
            };
            rep.in_package += 1;
            let mut compare = || -> mzlab_lib::error::Result<()> {
                let (rec, (mz, it)) = (lib.rec(i)?, lib.peaks(i)?);
                rep.metadata(&o, &lib.meta(i)?);
                rep.spectrum(&o, rec.prec, cap, &mz, &it);
                let stated = o.get(&["MS$FOCUSED_ION PRECURSOR_M/Z", "PEPMASS"]);
                let stated = stated.and_then(|v| v.split_whitespace().next()?.parse::<f64>().ok());
                rep.precursor_changed += u64::from(stated.is_some_and(|p| p != rec.prec));
                Ok(())
            };
            if let Err(e) = compare() {
                bad = Some(e);
            }
        })?;
        if let Some(e) = bad {
            return Err(e.to_string().into());
        }
        rows.push(json!({"file": name, "report": rep.json()}));
    }
    let count = |f: &dyn Fn(&(u32, u32, u32)) -> bool| ids.values().filter(|v| f(v)).count();
    Ok(
        json!({"schema": "library-round-trip/1", "spectra": lib.n_spectra(), "sources": rows, "identifiers": {
            "leading_to_one_original": count(&|v| v.1 == 1 && v.2 == 1), "shared_by_several_spectra": count(&|v| v.1 > 1),
            "of_several_originals": count(&|v| v.1 == 1 && v.2 > 1), "of_no_original": count(&|v| v.1 == 1 && v.2 == 0), "spectra_without_one": nameless}}),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "expected PACKAGE.mzlib RECORDS[@N]...";
    let package = std::fs::File::open(args.next().ok_or(usage)?)?;
    let lib = Library::open(FileIo::new(package), CACHE_BYTES).map_err(|e| e.to_string())?;
    let mut sources = Vec::new();
    for a in args {
        let (path, cap) = match a.rsplit_once('@') {
            Some((p, n)) if n.parse::<usize>().is_ok() => (p.to_string(), n.parse()?),
            _ => (a, MAX_PEAKS),
        };
        let input = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(&path)?);
        let name = std::path::Path::new(&path)
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        sources.push((name, cap, input));
    }
    if sources.is_empty() {
        return Err(usage.into());
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&round_trip(&lib, sources)?)?
    );
    Ok(())
}
