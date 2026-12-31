//! The identities and the evidence section (SEH/SME) of the mzTab-M export, from the library hits (`candidates/1` of `table.match`) and the levels (`annot/1` of
//! `annot.level`) of the same table. A hit is written only when it says the scans it was made from and they are in the files of the table, so that a reader can open the
//! spectrum; a row takes a name only when such a hit has it. The levels are the ones `annot.level` gave: nothing here raises one. Used by `export_mztab.rs`.

use crate::export::Ctx;
use crate::export_mztab::{clean, line, location, COMMENT, NULL};
use crate::export_write::flush;
use mzlab_core::compound_name::lipid;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};
use std::fmt::Write;

/// The files of the two optional ports of `export.mztab`.
#[derive(Clone, Copy, Default)]
pub struct Files<'a> {
    pub annot: Option<&'a [u8]>,
    pub candidates: &'a [&'a [u8]],
}

/// A library hit whose spectrum is in the files of the table.
pub(crate) struct Hit {
    /// The id of its row, as the search named the query.
    pub query: String,
    pub name: String,
    pub inchikey: String,
    pub formula: String,
    pub smiles: String,
    /// The identifier with the prefix of its database (`lib1:ID`).
    pub database_id: String,
    pub adduct: String,
    /// m/z of the precursor of the query and of the entry.
    pub mz: f64,
    pub theoretical: f64,
    pub score: f64,
    /// Position of the score in `Evidence::measures`.
    pub measure: usize,
    pub rank: usize,
    pub spectra: String,
}

/// What `annot.level` says of a row, when a hit of the row has the name.
pub(crate) struct Identity {
    /// Position of the best hit with this name in `Evidence::hits`.
    pub hit: usize,
    /// A name that replaces the one of the hit (the standard of the user for another stereoisomer, or the lipid shorthand of `annot.level`): the row then has no identifier or SMILES of the library.
    pub name_only: Option<String>,
    pub reliability: &'static str,
}

#[derive(Default)]
pub(crate) struct Evidence {
    /// The hits in the order of the rows of the file: the position of one is its `SME_ID` minus one.
    pub hits: Vec<Hit>,
    /// The hits of each row (index in the table) and its identity.
    pub of_row: Vec<Option<(std::ops::Range<usize>, Option<Identity>)>>,
    pub measures: Vec<String>,
    pub databases: Vec<String>,
    /// The `id_format` of each file, for the ones a hit names.
    pub id_formats: Vec<Option<&'static str>>,
    /// Hits with no spectrum in these files (or of an analogue), and names no written hit has.
    pub left_out: usize,
    pub unproved: usize,
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or("").to_string()
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::f64).filter(|x| x.is_finite())
}

/// The position of `s` in `list`, added when new.
fn index_of(list: &mut Vec<String>, s: &str) -> usize {
    list.iter().position(|x| x == s).unwrap_or_else(|| {
        list.push(s.to_string());
        list.len() - 1
    })
}

/// The nativeID formats of the PSI-MS vocabulary: how an id starts, the number and the name of its format.
const ID_FORMATS: [(&str, &str); 9] = [
    ("controllerType=", "1000768, Thermo"),
    ("function=", "1000769, Waters"),
    ("sample=", "1000770, WIFF"),
    ("scanId=", "1001508, Agilent MassHunter"),
    ("frame=", "1002818, Bruker TDF"),
    ("scan=", "1000776, scan number only"),
    ("index=", "1000774, multiple peak list"),
    ("spectrum=", "1000777, spectrum identifier"),
    ("", "1000824, no"),
];

/// The format an id is written in.
fn id_format(id: &str) -> &'static str {
    if id.contains(" frameType=") {
        return "1002532, UIMF";
    }
    let of = ID_FORMATS.iter().find(|f| id.starts_with(f.0));
    of.map_or("", |f| f.1)
}

/// The reliability of the format (1-4) for a level of the programme: 1 confirmed, 2 library match, 3 tentative candidate, 4 the rest.
fn reliability(level: &str) -> &'static str {
    match level.trim_start_matches('L').as_bytes().first() {
        Some(b'1') => "1",
        Some(b'2') => "2",
        Some(b'3') => "3",
        _ => "4",
    }
}

impl Evidence {
    /// `None` when neither port is wired: the file is then the one without identities.
    pub(crate) fn read(c: &Ctx, files: &Files) -> Result<Option<Evidence>> {
        if files.annot.is_none() && files.candidates.is_empty() {
            return Ok(None);
        }
        let mut e = Evidence {
            id_formats: vec![None; c.samples.len()],
            of_row: (0..c.table.mz.len()).map(|_| None).collect(),
            ..Evidence::default()
        };
        let mut own: Vec<(Hit, bool)> = Vec::new();
        for bytes in files.candidates {
            let doc = json::parse(bytes)?;
            let first = own.len();
            let library = doc.get("libraries").and_then(|l| l.arr().first()?.str());
            for h in doc.get("hits").map(Value::arr).unwrap_or(&[]) {
                match e.hit(c, h, library) {
                    Some((mut hit, of_ref)) => {
                        // the hits of a query are together, the best first
                        let before = own[first..].last().map(|(h, _)| h);
                        let same = before.filter(|h| h.query == hit.query);
                        hit.rank = same.map_or(1, |h| h.rank + 1);
                        own.push((hit, of_ref));
                    }
                    None => e.left_out += 1,
                }
            }
        }
        let rows = c.rows();
        let row_of = joins(c, &rows, &own)?;
        let mut of: Vec<Vec<Hit>> = (0..c.table.mz.len()).map(|_| Vec::new()).collect();
        for (h, _) in own {
            if let Some(r) = row_of(&h.query) {
                of[r].push(h);
            }
        }
        for &r in &rows {
            if of[r].is_empty() {
                continue;
            }
            let from = e.hits.len();
            e.hits.append(&mut of[r]);
            e.of_row[r] = Some((from..e.hits.len(), None));
        }
        if let Some(a) = files.annot {
            e.name_rows(&json::parse(a)?, &row_of);
        }
        Ok(Some(e))
    }

    /// A hit with the spectra it names, and whether they are of the ion of the row; `None` when it names none of these files or is of an analogue.
    fn hit(&mut self, c: &Ctx, h: &Value, library: Option<&str>) -> Option<(Hit, bool)> {
        let s = h.get("spectrum")?;
        let (mz, ppm, score) = (num(s, "mz")?, num(h, "mass_ppm")?, num(h, "score")?);
        if num(h, "precursor_delta").is_some_and(|d| d != 0.0) {
            return None;
        }
        let mut spectra = Vec::new();
        for piece in text(s, "ref").split('|') {
            let (k, id) = c
                .samples
                .iter()
                .enumerate()
                .filter_map(|(k, s)| {
                    let id = piece.strip_prefix(s.file.as_str())?.strip_prefix(':')?;
                    (!id.is_empty()).then_some((k, id))
                })
                .next()?;
            spectra.push((k, id.to_string()));
        }
        for (k, id) in &spectra {
            self.id_formats[*k].get_or_insert(id_format(id));
        }
        let library = h.get("library_file").and_then(Value::str).or(library);
        let library = index_of(&mut self.databases, library.unwrap_or("library")) + 1;
        // the format wants an identifier beside every name: an entry with none has its name
        let id = match text(h, "id") {
            id if id.is_empty() => text(h, "name"),
            id => id,
        };
        let measure = index_of(&mut self.measures, &text(h, "algorithm"));
        let hit = Hit {
            query: text(h, "query"),
            name: text(h, "name"),
            inchikey: text(h, "inchikey"),
            formula: text(h, "formula"),
            smiles: text(h, "smiles"),
            database_id: format!("lib{library}:{id}"),
            adduct: text(s, "adduct"),
            mz,
            theoretical: mz / (1.0 + ppm / 1e6),
            score,
            measure,
            rank: 0,
            spectra: spectra
                .iter()
                .map(|(k, id)| format!("ms_run[{}]:{id}", k + 1))
                .collect::<Vec<_>>()
                .join("|"),
        };
        Some((hit, h.get("ion").is_none()))
    }

    /// The names of the levels, each on its row when a written hit has it.
    fn name_rows(&mut self, annot: &Value, row_of: &dyn Fn(&str) -> Option<usize>) {
        for a in annot.get("rows").map(Value::arr).unwrap_or(&[]) {
            let (name, key) = (text(a, "name"), text(a, "entry"));
            let reliability = reliability(&text(a, "level"));
            let Some(r) = row_of(&text(a, "id")) else {
                continue;
            };
            if name.is_empty() || reliability == "4" {
                continue;
            }
            // The same key may accompany competing levels of lipid shorthand.
            let label = lipid(&name);
            let same = |h: &Hit| {
                let other = lipid(&h.name);
                if label.is_some() || other.is_some() {
                    return label == other && h.inchikey.eq_ignore_ascii_case(&key);
                }
                if key.is_empty() || h.inchikey.is_empty() {
                    h.name == name
                } else {
                    h.inchikey.eq_ignore_ascii_case(&key)
                }
            };
            // a standard is joined to the library by connectivity
            let by_standard = text(a, "why") == "standard";
            let isomer = |h: &Hit| match (h.inchikey.get(..14), key.get(..14)) {
                (Some(x), Some(y)) => by_standard && x.eq_ignore_ascii_case(y),
                _ => false,
            };
            let common = a.get("common_label").and_then(Value::str);
            let found = self.of_row[r].as_mut().and_then(|(range, identity)| {
                let exact = range.clone().find(|&i| same(&self.hits[i]));
                let hit = exact.or_else(|| range.clone().find(|&i| isomer(&self.hits[i])))?;
                *identity = Some(Identity {
                    hit,
                    name_only: common
                        .map(str::to_string)
                        .or_else(|| exact.is_none().then(|| name.clone())),
                    reliability,
                });
                Some(())
            });
            self.unproved += usize::from(found.is_none());
        }
    }

    /// `SME_ID_REFS` and `SME_ID_REF_ambiguity_code` of a row: 1 more than one molecule, 2 one molecule with more than one evidence, 3 both.
    pub(crate) fn refs<'a>(&'a self, r: usize) -> Option<(String, Option<u8>)> {
        let (range, _) = self.of_row[r].as_ref()?;
        let molecule = |h: &'a Hit| {
            let label = lipid(&h.name);
            let key = if label.is_some() {
                std::borrow::Cow::Owned(h.inchikey.to_ascii_uppercase())
            } else if h.inchikey.is_empty() {
                std::borrow::Cow::Borrowed(h.name.as_str())
            } else {
                std::borrow::Cow::Borrowed(h.inchikey.as_str())
            };
            (label, key)
        };
        let (mut ids, mut all) = (String::new(), Vec::new());
        for i in range.clone() {
            let _ = write!(ids, "{}{}", if ids.is_empty() { "" } else { "|" }, i + 1);
            let m = molecule(&self.hits[i]);
            if !all.contains(&m) {
                all.push(m);
            }
        }
        let code = match (all.len(), range.len()) {
            (1, 1) => None,
            (1, _) => Some(2),
            (m, n) if m == n => Some(1),
            _ => Some(3),
        };
        Some((ids, code))
    }

    pub(crate) fn identity(&self, r: usize) -> Option<(&Hit, &Identity)> {
        let i = self.of_row[r].as_ref()?.1.as_ref()?;
        Some((&self.hits[i.hit], i))
    }
}

/// The index of the row that an id of the search names.
type RowOf<'a> = Box<dyn Fn(&str) -> Option<usize> + 'a>;

/// The row of the table an id of the search names. With a filter view the search read either the rows it keeps, numbered again, or the whole table: the numbering
/// whose m/z are the ones of the queries is the right one. `err.flow.export.evidence` when neither is: the hits are of another table.
fn joins<'a>(c: &Ctx, rows: &'a [usize], hits: &[(Hit, bool)]) -> Result<RowOf<'a>> {
    let n = c.table.mz.len();
    let position = |id: &str| id.parse::<usize>().ok()?.checked_sub(1);
    let kept = move |id: &str| rows.get(position(id)?).copied();
    let whole = move |id: &str| position(id).filter(|&r| r < n);
    // the query has the m/z of its row with four decimals
    let fits = |of: &dyn Fn(&str) -> Option<usize>| {
        hits.iter()
            .filter(|(_, own)| *own)
            .all(|(h, _)| of(&h.query).is_some_and(|r| (c.table.mz[r] - h.mz).abs() < 1.1e-4))
    };
    if fits(&kept) {
        Ok(Box::new(kept))
    } else if fits(&whole) {
        Ok(Box::new(whole))
    } else {
        Err(Error::new("err.flow.export.evidence"))
    }
}

/// `v`, or `null` when it is empty.
pub(crate) fn or_null(v: &str) -> String {
    if v.is_empty() {
        NULL.into()
    } else {
        v.into()
    }
}

/// A parameter with only a name; a name with a comma is quoted.
fn named(name: &str) -> String {
    if name.contains(',') {
        format!("[,, \"{}\", ]", name.replace('"', "'"))
    } else {
        format!("[,, {name}, ]")
    }
}

/// The parameter of a score of the programme.
pub(crate) fn measure(name: &str) -> String {
    named(&format!("mzLab {} score", name.replace('_', " ")))
}

/// The vocabulary term of a raw file, from its extension.
pub(crate) fn file_format(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "mzml" => "[MS, MS:1000584, mzML format, ]",
        "mzxml" => "[MS, MS:1000566, ISB mzXML format, ]",
        "raw" => "[MS, MS:1000563, Thermo RAW format, ]",
        "wiff" => "[MS, MS:1000562, ABI WIFF format, ]",
        _ => return None,
    })
}

/// The databases: none, or one per library the evidence names.
pub(crate) fn databases(e: Option<&Evidence>, m: &mut dyn FnMut(&str, String)) {
    let list = e.map(|e| e.databases.as_slice()).unwrap_or_default();
    for (i, name) in list.iter().enumerate() {
        let n = i + 1;
        m(&format!("database[{n}]"), named(name));
        m(&format!("database[{n}]-prefix"), format!("lib{n}"));
        m(&format!("database[{n}]-version"), "Unknown".into());
        m(&format!("database[{n}]-uri"), location(name));
    }
    if list.is_empty() {
        m("database[1]", "[,, no database, null]".into());
        m("database[1]-prefix", NULL.into());
        m("database[1]-version", "Unknown".into());
        m("database[1]-uri", NULL.into());
    }
}

/// The charge an adduct says after its bracket (`[M+2H]2+`).
fn charge_of(adduct: &str) -> Option<u32> {
    let end = adduct.rsplit_once(']')?.1;
    match end.trim_end_matches(['+', '-']) {
        "" if !end.is_empty() => Some(1),
        n => n.parse().ok(),
    }
}

/// One cell of the evidence and its tab.
fn cell(out: &mut String, v: &str) {
    out.push_str(&clean(&or_null(v)));
    out.push('\t');
}

/// The evidence section: one row per library hit, with the reference of its spectrum.
pub(crate) fn section(
    e: &Evidence,
    rows: &[usize],
    charge_of_row: &dyn Fn(usize) -> u32,
    out: &mut String,
    emit: &mut dyn FnMut(&str),
) {
    if e.hits.is_empty() {
        return;
    }
    out.push('\n');
    out.push_str("SEH\tSME_ID\tevidence_input_id\tdatabase_identifier\tchemical_formula\tsmiles\tinchi\tchemical_name\turi\tderivatized_form\tadduct_ion\texp_mass_to_charge\tcharge\ttheoretical_mass_to_charge\tspectra_ref\tidentification_method\tms_level");
    for n in 1..=e.measures.len() {
        let _ = write!(out, "\tid_confidence_measure[{n}]");
    }
    out.push_str("\trank\n");
    for &r in rows {
        let Some((range, _)) = &e.of_row[r] else {
            continue;
        };
        for i in range.clone() {
            let h = &e.hits[i];
            let charge = charge_of(&h.adduct).unwrap_or_else(|| charge_of_row(r));
            let _ = write!(out, "SME\t{}\t", i + 1);
            for v in [&h.query, &h.database_id, &h.formula, &h.smiles] {
                cell(out, v);
            }
            out.push_str("null\t");
            cell(out, &h.name);
            out.push_str("null\tnull\t");
            cell(out, &h.adduct);
            let _ = write!(out, "{:.4}\t{charge}\t{:.5}\t", h.mz, h.theoretical);
            cell(out, &h.spectra);
            out.push_str("[,, spectral library search, ]\t[MS, MS:1000511, ms level, 2]");
            for m in 0..e.measures.len() {
                if m == h.measure {
                    let _ = write!(out, "\t{}", h.score);
                } else {
                    out.push_str("\tnull");
                }
            }
            let _ = writeln!(out, "\t{}", h.rank);
            flush(out, emit);
        }
    }
}

/// What the evidence section does not have, as comment lines.
pub(crate) fn comments(e: Option<&Evidence>, out: &mut String) {
    let mut com = |t: String| line(out, &["COM".into(), t]);
    let Some(e) = e else {
        return com(COMMENT.into());
    };
    com(COMMENT_EVIDENCE.into());
    com(COMMENT_STEREO.into());
    if e.left_out > 0 {
        com(format!(
            "Candidates left out (an analogue, or no spectrum of these files): {}",
            e.left_out
        ));
    }
    if e.unproved > 0 {
        com(format!(
            "Rows whose name has no library match with a spectrum, left without the name: {}",
            e.unproved
        ));
    }
}

/// What the names of a file with the evidence section do not say.
const COMMENT_STEREO: &str =
    "Stereochemistry is not established: chemical_name, smiles and database_identifier are those of the reference record.";

/// The same line of a file with the evidence section.
const COMMENT_EVIDENCE: &str =
    "The names and the reliability are the levels mzLab gave; each library match in the evidence section names its spectrum.";
