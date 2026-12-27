//! One record of an MSP file being edited: its lines as they stand in the file, and what they mean. A line that no edit touches is written back as it was, with every field mzLab does not know.

use crate::parse::one::{line_of, spectrum_of, Line, Numbers};
use crate::spec::Spectrum;

/// The fields an edit can name: the word of the plan, the key written when the record has none, and every spelling (normalised) that is read for it, first the preferred one.
const FIELDS: [(&str, &str, &[&str]); 11] = [
    ("name", "Name", &["name"]),
    (
        "precursor",
        "PrecursorMZ",
        &["precursormz", "precursor", "precursorm/z", "pepmass"],
    ),
    (
        "adduct",
        "Precursor_type",
        &["precursortype", "adduct", "ionadduct"],
    ),
    (
        "polarity",
        "Ion_mode",
        &["ionmode", "polarity", "ionizationmode"],
    ),
    ("ce", "Collision_energy", &["collisionenergy", "ce"]),
    (
        "rt",
        "RetentionTime",
        &[
            "retentiontime",
            "rt",
            "rtinminutes",
            "retentiontimemin",
            "rtinseconds",
        ],
    ),
    (
        "formula",
        "Formula",
        &["formula", "molformula", "molecularformula", "form"],
    ),
    ("inchikey", "InChIKey", &["inchikey"]),
    ("smiles", "SMILES", &["smiles", "isomericsmiles"]),
    (
        "instrument",
        "Instrument",
        &["instrument", "instrumenttype"],
    ),
    ("comment", "Comments", &["comments", "comment"]),
];

/// The names a plan can use for a field.
pub(super) fn field_names() -> String {
    FIELDS.map(|(n, _, _)| n).join(", ")
}

fn field(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    FIELDS
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, key, all)| (*key, *all))
}

pub(super) fn is_field(name: &str) -> bool {
    field(name).is_some()
}

/// What is wrong with a record, in the order the document lists it.
pub(super) const ISSUES: [&str; 9] = [
    "name",
    "precursor",
    "peaks",
    "count",
    "order",
    "polarity",
    "polarity_conflict",
    "precursor_off",
    "inchikey",
];

pub(super) struct Record {
    lines: Vec<String>,
    /// The fields among the lines: where, the normalised key, the value.
    fields: Vec<(usize, String, String)>,
    /// As an import reads it; a missing precursor is 0 and missing peaks are none (`issues` says so).
    pub(super) spec: Spectrum,
    /// One text per peak of `spec`, with its annotation, when each peak could be told apart in the file.
    texts: Option<Vec<String>>,
    pub(super) issues: Vec<&'static str>,
    /// The precursor that the formula and the adduct give.
    pub(super) expected: Option<f64>,
}

impl Record {
    pub(super) fn read(text: &str, numbers: Numbers) -> Record {
        let mut r = Record {
            lines: text.lines().map(String::from).collect(),
            fields: Vec::new(),
            spec: Spectrum::default(),
            texts: None,
            issues: Vec::new(),
            expected: None,
        };
        r.list_fields();
        r.reread(numbers);
        r
    }

    fn list_fields(&mut self) {
        self.fields = self
            .kinds()
            .enumerate()
            .filter_map(|(i, k)| match k {
                Line::Field { key, value } => Some((i, key, value.to_string())),
                _ => None,
            })
            .collect();
    }

    /// Reads the lines again after the edits of `set` and `write_peaks`.
    pub(super) fn reread(&mut self, numbers: Numbers) {
        let text = self.lines.join("\n");
        let (mut found, mut st) = spectrum_of(&text, numbers);
        let (mut no_prec, mut no_peaks) = (false, false);
        // a record that an import drops is read with a stand-in for what it lacks, so that it can be listed and corrected
        if found.is_none() {
            no_prec = st.no_prec > 0;
            let with = |prec: bool, peak: bool| {
                let head = if prec { "PrecursorMZ: 1\n" } else { "" };
                let tail = if peak { "\nNum Peaks: 1\n1 1" } else { "" };
                spectrum_of(&format!("{head}{text}{tail}"), numbers)
            };
            (found, st) = with(no_prec, false);
            if found.is_none() {
                no_peaks = true;
                (found, st) = with(no_prec, true);
            }
        }
        let mut s = found.unwrap_or_default();
        if no_prec {
            s.prec = 0.0;
        }
        if no_peaks {
            s.mz.clear();
            s.it.clear();
        }
        self.expected = expected(&s);
        self.texts = self.peak_texts(&s);
        let mut issues = Vec::new();
        let mut say = |on: bool, what: &'static str| {
            if on {
                issues.push(what);
            }
        };
        let adduct_sign = crate::spec::adduct_charge(&s.meta.adduct).map_or(0, i8::signum);
        say(s.meta.name.trim().is_empty(), "name");
        say(no_prec, "precursor");
        say(no_peaks, "peaks");
        say(st.count_mismatch > 0 || st.half_peak > 0, "count");
        say(!s.mz.is_sorted(), "order");
        say(s.pol == 0 && !s.ei, "polarity");
        say(
            st.charge_conflict > 0 || (s.pol != 0 && adduct_sign != 0 && adduct_sign != s.pol),
            "polarity_conflict",
        );
        let off = self
            .expected
            .is_some_and(|e| s.prec > 0.0 && (s.prec - e).abs() > self.precursor_window(s.prec));
        say(off, "precursor_off");
        say(!key_ok(&s.meta.inchikey), "inchikey");
        self.spec = s;
        self.issues = issues;
    }

    /// How far a precursor may be from its formula: 20 ppm, at least 0.01, and never less than the last digit the file writes.
    fn precursor_window(&self, prec: f64) -> f64 {
        let digits = self
            .get("precursor")
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.split_once(['.', ',']))
            .map_or(0, |(_, d)| d.bytes().take_while(u8::is_ascii_digit).count());
        let last = libm::pow(10.0, -(digits.min(9) as f64));
        (prec * 20e-6).max(0.01).max(last)
    }

    fn kinds(&self) -> impl Iterator<Item = Line<'_>> {
        let mut in_peaks = false;
        self.lines.iter().map(move |l| {
            let k = line_of(l, in_peaks);
            in_peaks |= match &k {
                Line::Peaks => true,
                Line::Field { key, .. } => key == "numpeaks",
                Line::Other => false,
            };
            k
        })
    }

    /// The line that holds a field of the plan and its value: the preferred spelling first, a line with a value before an empty one.
    fn find(&self, name: &str) -> Option<(usize, &str)> {
        let (_, all) = field(name)?;
        let best = |full: bool| {
            all.iter().find_map(|a| {
                self.fields
                    .iter()
                    .find(|(_, k, v)| k == a && v.is_empty() != full)
                    .map(|(i, _, v)| (*i, v.as_str()))
            })
        };
        best(true).or_else(|| best(false))
    }

    pub(super) fn get(&self, name: &str) -> Option<&str> {
        self.find(name).map(|(_, v)| v).filter(|v| !v.is_empty())
    }

    /// Writes a field in the line that holds it, or in a new line before the peaks; an empty value removes the line. False when nothing changed.
    pub(super) fn set(&mut self, name: &str, value: &str) -> bool {
        let Some((new_key, _)) = field(name) else {
            return false;
        };
        let value = one_line(value);
        match self.find(name).map(|(i, v)| (i, v == value)) {
            Some((_, true)) => return false,
            Some((i, _)) if value.is_empty() => {
                self.lines.remove(i);
            }
            Some((i, _)) => {
                if let Some(l) = self.lines.get_mut(i) {
                    let key = l.split(':').next().unwrap_or(new_key).to_string();
                    *l = format!("{key}: {value}");
                }
            }
            None if value.is_empty() => return false,
            None => {
                let at = if name == "name" { 0 } else { self.peaks_at() };
                self.lines.insert(at, format!("{new_key}: {value}"));
            }
        }
        self.list_fields();
        true
    }

    /// The first line of the peak list (`Num Peaks`, or the first peak).
    fn peaks_at(&self) -> usize {
        self.kinds()
            .position(|k| match k {
                Line::Peaks => true,
                Line::Field { key, .. } => key == "numpeaks",
                Line::Other => false,
            })
            .unwrap_or(self.lines.len())
    }

    /// The text of each peak of the record, or `None` when the lines hold them in a layout that cannot be cut peak by peak (then a changed list is written as plain numbers).
    fn peak_texts(&self, s: &Spectrum) -> Option<Vec<String>> {
        let mut out = Vec::new();
        for (l, k) in self.lines.iter().zip(self.kinds()) {
            if k != Line::Peaks {
                continue;
            }
            for part in split_outside_quotes(l) {
                let mut w = part.split_whitespace();
                let (m, i) = (
                    w.next()?.parse::<f64>().ok()?,
                    w.next()?.parse::<f64>().ok()?,
                );
                if m > 0.0 && i > 0.0 {
                    let n = out.len();
                    if s.mz.get(n) != Some(&m) || s.it.get(n) != Some(&i) {
                        return None;
                    }
                    out.push(part.trim().to_string());
                }
            }
        }
        (out.len() == s.mz.len()).then_some(out)
    }

    /// Keeps the peaks `keep` (indexes of `spec`, in the order to write) and writes the list again, one peak a line, with its count.
    pub(super) fn write_peaks(&mut self, keep: &[usize]) {
        let peaks: Vec<String> = keep
            .iter()
            .filter_map(|&i| match &self.texts {
                Some(t) => t.get(i).cloned(),
                None => Some(format!("{} {}", self.spec.mz.get(i)?, self.spec.it.get(i)?)),
            })
            .collect();
        let at = self.peaks_at();
        let key = self
            .lines
            .get(at)
            .filter(|l| !line_starts_number(l))
            .and_then(|l| l.split_once(':'))
            .map_or("Num Peaks", |(k, _)| k)
            .to_string();
        // fields written after the peaks («Comment: …») stay, before the list
        let kept: Vec<String> = self
            .lines
            .iter()
            .zip(self.kinds())
            .filter(|(_, k)| !matches!(k, Line::Peaks) && !is_count(k))
            .map(|(l, _)| l.clone())
            .collect();
        self.lines = kept;
        self.lines.push(format!("{key}: {}", peaks.len()));
        self.lines.extend(peaks);
        self.list_fields();
    }

    pub(super) fn text(&self) -> String {
        self.lines.join("\n")
    }
}

fn is_count(k: &Line) -> bool {
    matches!(k, Line::Field { key, .. } if key == "numpeaks")
}

fn line_starts_number(l: &str) -> bool {
    l.trim_start()
        .starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | '('))
}

/// A value as one line of the file: a line break would start a new field.
fn one_line(v: &str) -> String {
    v.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The pieces of a line between the «;» that stand outside quotes, without the empty ones.
fn split_outside_quotes(l: &str) -> Vec<&str> {
    let mut quoted = false;
    l.split(move |c| {
        quoted ^= c == '"';
        c == ';' && !quoted
    })
    .filter(|p| !p.trim().is_empty())
    .collect()
}

/// An InChIKey as it must be (`XXXXXXXXXXXXXX-XXXXXXXXXX-X`, or its first block alone); an empty one is not wrong, only missing.
fn key_ok(k: &str) -> bool {
    let k = k.trim();
    let blocks: Vec<usize> = k.split('-').map(str::len).collect();
    k.is_empty()
        || (k.bytes().all(|b| b.is_ascii_uppercase() || b == b'-')
            && matches!(blocks.as_slice(), [14] | [14, 10, 1]))
}

/// The m/z that the formula and the adduct of a record give, when mzLab knows both.
fn expected(s: &Spectrum) -> Option<f64> {
    let m = mzlab_core::elements::mass(
        &mzlab_core::formula_any::parse_formula_any(s.meta.formula.trim()).ok()?,
    );
    let (k, shift, z) = mzlab_core::adduct_table::ion_terms(s.meta.adduct.trim())?;
    let v = (f64::from(k) * m + shift) / f64::from(z.abs());
    (m > 0.0 && v.is_finite() && v > 0.0).then_some(v)
}
