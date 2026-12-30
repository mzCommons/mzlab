//! The documents of a run that `row-evidence/1` joins: the best library match and the best formula candidate of each row, with the link to the place they came from.

use std::collections::BTreeMap;

use mzlab_core::elements::parse_formula;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out, Value};

use super::{num, text, word};

/// The best library match of a row.
pub(super) struct Library {
    pub name: String,
    pub formula: String,
    pub score: f64,
    shared: Option<f64>,
    ppm: Option<f64>,
    source: String,
    /// The entry has another precursor mass: a similar compound, not this one.
    pub analogue: bool,
    candidates: usize,
    link: String,
}

/// The best formula candidate of a row.
pub(super) struct Formula {
    pub neutral: String,
    ppm: Option<f64>,
    candidates: usize,
    link: String,
}

/// The documents of the list `key`, each with the name it was given; a document of another format is refused.
pub(super) fn documents<'a>(
    j: &'a Value,
    key: &str,
    format: &'static str,
) -> Result<Vec<(String, &'a Value)>> {
    let list = j.get(key).map_or(&[][..], Value::arr);
    list.iter()
        .map(|x| {
            let doc = x.get("doc").filter(|d| text(d, "format") == format);
            let doc = doc.ok_or_else(|| Error::new("err.flow.format").with("format", format))?;
            Ok((text(x, "name").to_string(), doc))
        })
        .collect()
}

/// Adds the matches of one `candidates/1`: the highest score of a row stays, the first on a tie. A prediction (`insilico`) is no library match.
pub(super) fn library(out: &mut BTreeMap<u32, Library>, name: &str, doc: &Value) {
    let only = doc.get("libraries").and_then(|l| l.arr().first()?.str());
    let hits = doc.get("hits").map_or(&[][..], Value::arr);
    for (i, h) in hits.iter().enumerate() {
        let (Ok(id), Some(score)) = (text(h, "query").parse::<u32>(), num(h, "score")) else {
            continue;
        };
        if text(h, "source") == "insilico" {
            continue;
        }
        let before = out.get(&id);
        let candidates = before.map_or(0, |l| l.candidates) + 1;
        if before.is_some_and(|l| l.score >= score) {
            out.entry(id).and_modify(|l| l.candidates = candidates);
            continue;
        }
        let file = [text(h, "library_file"), only.unwrap_or("")];
        let source = file.into_iter().find(|s| !s.is_empty());
        let hit = Library {
            name: text(h, "name").to_string(),
            formula: text(h, "formula").to_string(),
            score,
            shared: num(h, "shared"),
            ppm: num(h, "mass_ppm"),
            source: source.unwrap_or("").to_string(),
            analogue: num(h, "precursor_delta").is_some_and(|d| d != 0.0),
            candidates,
            link: format!("{name}#/hits/{i}"),
        };
        out.insert(id, hit);
    }
}

/// Adds the candidates of one `formulas/1`: `formula.ms1` (by feature) or `formula.ms2` (by spectrum, each candidate naming its feature). The first document wins.
pub(super) fn formulas(out: &mut BTreeMap<u32, Formula>, name: &str, doc: &Value) {
    let list = |v: Option<&'_ Value>| v.map_or(0, |v| v.arr().len());
    for (i, f) in doc
        .get("features")
        .map_or(&[][..], Value::arr)
        .iter()
        .enumerate()
    {
        let all = f.get("result").and_then(|r| r.get("candidates"));
        let best = all.and_then(|a| a.arr().first());
        if let (Ok(id), Some(c)) = (text(f, "id").parse(), best) {
            out.entry(id).or_insert_with(|| Formula {
                neutral: text(c, "neutral").to_string(),
                ppm: num(c, "error_ppm"),
                candidates: list(all),
                link: format!("{name}#/features/{i}"),
            });
        }
    }
    for (i, s) in doc
        .get("spectra")
        .map_or(&[][..], Value::arr)
        .iter()
        .enumerate()
    {
        let all = s.get("candidates");
        for (k, c) in all.map_or(&[][..], Value::arr).iter().enumerate() {
            if let Ok(id) = text(c, "feature").parse() {
                out.entry(id).or_insert_with(|| Formula {
                    neutral: text(c, "formula").to_string(),
                    ppm: num(c, "ppm_ion"),
                    candidates: list(all),
                    link: format!("{name}#/spectra/{i}/candidates/{k}"),
                });
            }
        }
    }
}

impl Library {
    pub(super) fn write(&self, o: &mut Out) {
        o.raw("{\"name\":");
        word(o, &self.name);
        o.raw(",\"formula\":");
        word(o, &self.formula);
        o.raw(",\"score\":").num(round(self.score, 3));
        o.raw(",\"shared_peaks\":").opt(self.shared);
        o.raw(",\"mass_error_ppm\":")
            .opt(self.ppm.map(|x| round(x, 2)));
        o.raw(",\"analogue\":")
            .raw(if self.analogue { "true" } else { "false" });
        o.raw(",\"library\":");
        word(o, &self.source);
        o.raw(",\"candidates\":").int(self.candidates as i64);
        o.raw(",\"link\":").str(&self.link).raw("}");
    }
}

impl Formula {
    pub(super) fn write(&self, o: &mut Out) {
        o.raw("{\"neutral\":");
        word(o, &self.neutral);
        o.raw(",\"ppm\":").opt(self.ppm.map(|x| round(x, 2)));
        o.raw(",\"candidates\":").int(self.candidates as i64);
        o.raw(",\"link\":").str(&self.link).raw("}");
    }
}

/// The atoms of a formula, its charge apart; `None` for one that cannot be read.
pub(super) fn counts(formula: &str) -> Option<BTreeMap<String, u64>> {
    let plain = formula.trim_end_matches(['+', '-', '\u{2212}']);
    let mut out = BTreeMap::new();
    for (el, n) in parse_formula(plain).ok()? {
        *out.entry(el).or_insert(0) += n;
    }
    Some(out)
}

/// The same atoms, with at most `h` hydrogens of difference (an ion against its neutral molecule).
pub(super) fn same_molecule(a: &BTreeMap<String, u64>, b: &BTreeMap<String, u64>, h: u64) -> bool {
    let of = |m: &BTreeMap<String, u64>| m.get("H").copied().unwrap_or(0);
    heavy(a).eq(heavy(b)) && of(a).abs_diff(of(b)) <= h
}

/// The atoms other than H, in the order of the symbols.
fn heavy(m: &BTreeMap<String, u64>) -> impl Iterator<Item = (&String, &u64)> {
    m.iter().filter(|(el, _)| *el != "H")
}

/// Share of the heavy atoms two formulas have in common: of the smaller one, so that a piece of the parent and the parent with a group added both give 1.
pub(super) fn share(a: &BTreeMap<String, u64>, b: &BTreeMap<String, u64>) -> f64 {
    let common: u64 = heavy(a)
        .map(|(el, n)| (*n).min(b.get(el).copied().unwrap_or(0)))
        .sum();
    let size = |m| heavy(m).map(|x| *x.1).sum::<u64>();
    let least = size(a).min(size(b));
    if least == 0 {
        return 0.0;
    }
    common as f64 / least as f64
}
