//! The suspect lists of `screen.suspects`: a `.mzsus` (`suspects.rs`) or a CSV of the user, both read into one `Source` that answers a mass search with `Entry` rows.
//! Names, RT and fragments exist only in a CSV; a `.mzsus` v1 has the first block, the formula and the mass; one with the `listings` extension (the regulatory
//! package) also has the full key, a name and the laws naming the row, cut to the lists of the mask.

use super::columns::{self, Header};
use super::polymer::{Oligomer, Row};
use crate::regulatory::{Member, Package};
use crate::sortc::SortC;
use crate::suspects::Suspects;
use mzlab_core::budget::sha256_hex;
use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Out, Value};

/// One suspect with what the list says of it. `skeleton` is the InChIKey first block (the match key); a CSV row without a key has none and is told apart by its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub skeleton: String,
    pub inchikey: String,
    pub name: String,
    pub smiles: String,
    pub(super) bare_cation: bool,
    /// The formula as the Hill text (`elements::fmt`), the key of the isomer group.
    pub formula: String,
    pub mass: f64,
    pub rt: Option<f64>,
    pub fragments: Vec<f64>,
    /// Lists of the regulatory package that name the structure and pass the mask (`[]` for a file without the `listings` extension).
    pub memberships: Vec<Member>,
    /// The oligomer a polymer row gives; `None` for a compound.
    pub oligomer: Option<Box<Oligomer>>,
}

enum Rows {
    Mzsus(Suspects),
    /// Sorted by mass, then skeleton.
    Csv(Vec<Entry>),
}

/// A suspect file with its provenance.
pub struct Source {
    pub name: String,
    pub sha256: String,
    rows: Rows,
    /// The manifest of the `.mzsus` (sources, licence, attribution) as the JSON of the output header; `null` for a CSV.
    pub provenance: String,
    pub skipped: usize,
    /// The lists of a regulatory package and the mask; `None` for any other file.
    pub package: Option<Package>,
    /// A list the user imported from an official file (`imported_lists`): a separate `.mzsus`, never merged into the package.
    pub imported: bool,
}

/// One organic cation, in one or more copies, alone or with its counterions and water.
/// Do not mistake the metal in a sodium salt for the analyte.
fn positive_component(smiles: &str) -> Option<&str> {
    use crate::parent_formula::{smiles_charge, smiles_formula};
    let (mut cation, mut total, mut anion) = (None, 0, false);
    for part in smiles.split('.') {
        let charge = smiles_charge(part);
        total += charge;
        match charge {
            1 if cation.is_none_or(|c| c == part) => cation = Some(part),
            ..=-1 => anion = true,
            0 if smiles_formula(part).is_ok_and(|f| elements::fmt(&f) == "H2O") => {}
            _ => return None,
        }
    }
    let ion = cation?;
    // Anions balance every copy; without one there is a single cation.
    if total != i64::from(!anion) {
        return None;
    }
    let organic = || smiles_formula(ion).is_ok_and(|f| f.iter().any(|(el, _)| el == "C"));
    (ion == smiles || organic()).then_some(ion)
}

pub(crate) fn unsupported_charge(smiles: &str) -> bool {
    // Counterions and separate copies of the parent do not add charge to it.
    smiles.split('.').any(|ion| {
        let charge = crate::parent_formula::smiles_charge(ion);
        charge > 1
            && charge - protonated_nitrogens(ion) > 1
            && crate::parent_formula::smiles_formula(ion)
                .is_ok_and(|f| f.iter().any(|(element, _)| element == "C"))
    })
}

fn protonated_nitrogens(ion: &str) -> i64 {
    ion.split('[')
        .skip(1)
        .filter_map(|s| s.split_once(']'))
        .filter(|(atom, _)| {
            let atom = atom.trim_start_matches(|c: char| c.is_ascii_digit());
            atom.starts_with(['N', 'n']) && atom.contains('H') && atom.contains('+')
        })
        .count() as i64
}

pub(crate) fn cation(smiles: &str) -> Option<&str> {
    positive_component(smiles).filter(|ion| protonated_nitrogens(ion) == 0)
}

impl Source {
    pub(super) fn has_cation(&self) -> bool {
        match &self.rows {
            Rows::Csv(rows) => rows.iter().any(|e| e.bare_cation),
            Rows::Mzsus(s) => s
                .listings()
                .is_some_and(|l| (0..s.len()).any(|i| l.is_cation(i))),
        }
    }

    /// A file of the plan: a `.mzsus` when it starts with the magic, else a CSV. `lists` and `include` are the mask of a regulatory package.
    pub fn open(name: &str, bytes: &[u8], (lists, include): (&str, &str)) -> Result<Source> {
        let sha256 = sha256_hex(bytes);
        if bytes.starts_with(b"MZSU") {
            let s = Suspects::open(bytes).map_err(|e| {
                Error::new("err.flow.screen.mzsus")
                    .with("file", name)
                    .with("reason", format!("{e:?}"))
            })?;
            let provenance = manifest_json(s.manifest());
            let package = Package::open(&s, lists, include)?;
            return Ok(Source {
                name: name.into(),
                sha256,
                rows: Rows::Mzsus(s),
                provenance,
                skipped: 0,
                package,
                imported: false,
            });
        }
        let (rows, skipped) = read_csv(name, bytes)?;
        Ok(Source {
            name: name.into(),
            sha256,
            rows: Rows::Csv(rows),
            provenance: "null".into(),
            skipped,
            package: None,
            imported: false,
        })
    }

    /// An imported list: a `.mzsus` with the `listings` extension, every list of it screened (the user chose the file, not the lists).
    pub fn open_imported(name: &str, bytes: &[u8]) -> Result<Source> {
        let bad = || Error::new("err.flow.regulatory.imported").with("file", name);
        if !bytes.starts_with(b"MZSU") {
            return Err(bad());
        }
        let mut s = Source::open(name, bytes, ("", ""))?;
        if s.package.is_none() {
            return Err(bad());
        }
        s.imported = true;
        Ok(s)
    }

    pub fn kind(&self) -> &'static str {
        match self.rows {
            Rows::Mzsus(_) => "mzsus",
            Rows::Csv(_) => "csv",
        }
    }

    pub fn len(&self) -> usize {
        match &self.rows {
            Rows::Mzsus(s) => s.len(),
            Rows::Csv(r) => r.len(),
        }
    }

    /// Does the file hold a polymer?
    pub fn has_polymer(&self) -> bool {
        matches!(&self.rows, Rows::Csv(r) if r.iter().any(|e| e.oligomer.is_some()))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn hill(formula: &str) -> String {
    match mzlab_core::formula_any::parse_formula_any(formula) {
        Ok(f) => elements::fmt(&f),
        Err(_) => formula.trim().to_string(),
    }
}

impl Source {
    /// The entries with `|m - mass| <= mass * ppm * 1e-6` (the window of `Suspects::search`).
    pub fn search(&self, mass: f64, ppm: f64) -> Vec<Entry> {
        match &self.rows {
            Rows::Mzsus(s) => s
                .search_range(mass, ppm)
                .filter_map(|i| {
                    let h = s.row(i);
                    let key = String::from_utf8_lossy(&h.key).into_owned();
                    let (mut inchikey, mut name, mut memberships) =
                        (key.clone(), String::new(), Vec::new());
                    if let (Some(pk), Some(l)) = (&self.package, s.listings()) {
                        memberships = pk.members(s, i);
                        // a row named only by lists outside the mask is not a suspect of this run
                        if memberships.is_empty() {
                            return None;
                        }
                        if !l.full_key(i).is_empty() {
                            inchikey = l.full_key(i).to_string();
                        }
                        name = l.name(i).to_string();
                    }
                    Some(Entry {
                        inchikey,
                        skeleton: key,
                        name,
                        smiles: String::new(),
                        bare_cation: s.listings().is_some_and(|l| l.is_cation(i)),
                        formula: hill(s.formula(h)),
                        mass: h.mass,
                        rt: None,
                        fragments: Vec::new(),
                        memberships,
                        oligomer: None,
                    })
                })
                .collect(),
            Rows::Csv(rows) => {
                let d = mass * ppm * 1e-6;
                let a = rows.partition_point(|e| e.mass < mass - d);
                let b = rows.partition_point(|e| e.mass <= mass + d);
                rows[a..b.max(a)].to_vec()
            }
        }
    }
}

fn manifest_json(text: &str) -> String {
    let Ok(v) = json::parse(text.as_bytes()) else {
        return "null".into();
    };
    let mut o = Out::default();
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    o.raw("{\"sources\":[");
    for (i, f) in v
        .get("sources")
        .map(Value::arr)
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        if i > 0 {
            o.raw(",");
        }
        o.raw("{\"id\":").str(&s(f, "id"));
        for (key, from) in [
            ("name", "name"),
            ("version", "version"),
            ("licence", "license"),
            ("doi", "doi"),
        ] {
            o.raw(&format!(",\"{key}\":")).str(&s(f, from));
        }
        o.raw("}");
    }
    o.raw("],\"attribution\":")
        .str(&s(&v, "attribution"))
        .raw("}");
    o.0
}

/// A CSV line split at `,`; a field in double quotes may hold commas and `""`.
fn split(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            c => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn is_key(s: &str) -> bool {
    s.len() >= 14 && s.as_bytes()[..14].iter().all(u8::is_ascii_alphabetic)
}

/// The rows of a user CSV: `name`, `inchikey` or `smiles`, `formula` or `mass` (neutral, monoisotopic), optional `rt` (min) and `fragments` (m/z separated by `;`).
/// `columns` has the other names these columns may have; a SMILES alone gives the formula. A row without a usable mass is skipped and counted. A polymer row (`polymer::Row`) has `n` and `smiles` with two `*` or `repeat_unit`, optional `ends` and `loss`.
fn read_csv(name: &str, bytes: &[u8]) -> Result<(Vec<Entry>, usize)> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = (text.lines().enumerate()).filter(|(_, l)| !l.trim().is_empty());
    let first = lines.next().map_or("", |(_, l)| l);
    let head = Header::new(&split(first.trim_start_matches('\u{feff}')));
    let (cname, ckey, csmiles) = (
        head.find(&["name"], columns::NAME),
        head.find(&["inchikey", "inchi_key"], columns::KEY),
        head.find(&["smiles"], columns::SMILES),
    );
    let (cform, cmass) = (
        head.find(&["formula", "neutral_formula"], columns::FORMULA),
        head.find(
            &["mass", "neutral_mass", "monoisotopic_mass"],
            columns::MASS,
        ),
    );
    let own = |names: &[&str]| head.own(names);
    let (crt, cfrag) = (own(&["rt", "rt_min"]), own(&["fragments", "fragment_mz"]));
    let [cunit, cn, cends, closs] = ["repeat_unit", "n", "ends", "loss"].map(|c| own(&[c]));
    let polymers = cn.is_some() && (cunit.is_some() || csmiles.is_some());
    if !polymers {
        let who = ckey.is_some() || csmiles.is_some();
        needed(
            name,
            who,
            cform.is_some() || cmass.is_some() || csmiles.is_some(),
        )?;
    }
    let mut rows = Vec::new();
    let mut skipped = 0;
    for (at, line) in lines {
        let r = split(line);
        let get = |c: Option<usize>| c.and_then(|i| r.get(i)).map(String::as_str).unwrap_or("");
        let polymer = Row {
            name: get(cname),
            smiles: get(csmiles),
            unit: get(cunit),
            n: get(cn),
            ends: get(cends),
            loss: get(closs),
        };
        if polymer.is_polymer() {
            rows.extend(polymer.entries((name, at + 1))?);
            continue;
        }
        let number = |c: Option<usize>| get(c).parse::<f64>().ok().filter(|v| v.is_finite());
        if unsupported_charge(get(csmiles)) {
            skipped += 1;
            continue;
        }
        let (formula, mass) = weight(get(cform), number(cmass), get(csmiles));
        let key = Some(get(ckey).to_ascii_uppercase()).filter(|k| is_key(k));
        let key = key.unwrap_or_default();
        let Some(mass) = mass.filter(|m| *m > 0.0) else {
            skipped += 1;
            continue;
        };
        // Count each valid fragment once per suspect, preserving the first listed order.
        let mut seen = std::collections::HashSet::new();
        rows.push(Entry {
            skeleton: key.get(..14).unwrap_or_default().to_string(),
            inchikey: key,
            name: get(cname).to_string(),
            smiles: get(csmiles).to_string(),
            bare_cation: cation(get(csmiles)).is_some(),
            formula,
            mass,
            rt: number(crt),
            fragments: get(cfrag)
                .split(';')
                .filter_map(|v| v.trim().parse::<f64>().ok())
                .filter(|mz| mz.is_finite() && *mz > 0.0 && seen.insert(mz.to_bits()))
                .collect(),
            memberships: Vec::new(),
            oligomer: None,
        });
    }
    in_order(&mut rows);
    Ok((rows, skipped))
}

/// The formula (Hill text, empty when unknown) and the mass of a row, from what the list gives.
fn weight(listed: &str, mass: Option<f64>, smiles: &str) -> (String, Option<f64>) {
    // A salt's listed mass includes the counterion. Index the cation's atoms
    // alone and account for the missing electron once, in the search shift.
    if let Some(ion) = positive_component(smiles)
        && let Ok(mut f) = crate::parent_formula::smiles_formula(ion)
        && !f.is_empty()
    {
        if protonated_nitrogens(ion) > 0
            && let Some((_, h)) = f.iter_mut().find(|(e, _)| e == "H")
        {
            *h = h.saturating_sub(1);
            f.retain(|(_, n)| *n > 0);
        }
        return (elements::fmt(&f), Some(elements::mass(&f)));
    }
    if listed.is_empty() {
        return match columns::of_smiles(smiles, mass) {
            Some((f, own)) => (f, mass.or(Some(own))),
            None => (String::new(), mass),
        };
    }
    let of = |t| mzlab_core::formula_any::parse_formula_any(t).ok();
    let mass = mass.or_else(|| of(listed).map(|f| elements::mass(&f)));
    (hill(listed), mass)
}

/// By mass, the key of the search; the rest makes the order the same whatever the order of the file.
fn in_order(rows: &mut [Entry]) {
    rows.sortc_by(|a, b| {
        a.mass
            .total_cmp(&b.mass)
            .then_with(|| a.skeleton.cmp(&b.skeleton))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.smiles.cmp(&b.smiles))
            .then_with(|| a.formula.cmp(&b.formula))
    });
}

/// The columns a list of compounds cannot miss: who the suspect is and what it weighs.
fn needed(file: &str, who: bool, weight: bool) -> Result<()> {
    let mut missing = Vec::new();
    if !who {
        missing.push("InChIKey or SMILES");
    }
    if !weight {
        missing.push("formula or mass");
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(Error::new("err.flow.screen.csv")
        .with("file", file)
        .with("missing", missing.join(" and ")))
}

#[test]
fn invalid_fragments_cannot_supply_a_second_match() {
    let a = std::f64::consts::PI;
    let b = std::f64::consts::E;
    let parse = |values: &str| {
        let csv = format!(
            "inchikey,mass,rt,fragments\nAAAAAAAAAAAAAA-BBBBBBBBBB-C,{},NaN,{values}\n",
            a + b
        );
        let (rows, skipped) = read_csv("synthetic.csv", csv.as_bytes()).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(rows[0].rt, None);
        rows[0].fragments.clone()
    };
    let mixed = parse(&format!("inf;{a};NaN;-inf;0;-0;-{b};1e999;{a}"));
    let peaks = [a, b];
    assert_eq!(super::evidence::matched(&mixed, &peaks, 5.0), [a]);
    assert_eq!(mixed, [a]);
    let valid = parse(&format!("{b};{a}"));
    assert_eq!(super::evidence::matched(&valid, &peaks, 5.0), [b, a]);
}
