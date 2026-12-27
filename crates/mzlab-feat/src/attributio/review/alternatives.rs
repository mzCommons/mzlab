//! Alternatives with the same formula (new in mzLab, no counterpart in Attributio): the other structures that the libraries already indexed and the CSI:FingerID
//! candidates of the campaign give for the formula the chemist is about to confirm, with their spectral score when the feature has a spectrum and their logP when
//! the sources give one. They tell the chemist which isomers still stand; they decide nothing. No network: everything comes from the files of the campaign.

use super::explain::{fmt_formula, parse_formula};
use super::isotopes::round_to;
use super::libraries::LibraryIndex;
use super::matching::{compare, Ms2};
use super::sources::StructureCandidate;
use super::structures::Structures;
use crate::sortc::SortC;

/// An alternative structure with the formula asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Alt {
    pub name: String,
    /// `library: <file>` or `CSI:FingerID`.
    pub source: String,
    /// Library entry (accession) when the source is a library spectrum.
    pub entry: Option<String>,
    /// Full InChIKey when the source provides one, retained unchanged alongside `ik1`.
    pub inchikey: Option<String>,
    pub ik1: Option<String>,
    pub smiles: Option<String>,
    /// Cosine of the library spectrum against the experimental one (`None` without a spectrum on either side).
    pub score: Option<f64>,
    /// Number of peaks matched when the score exists.
    pub matched: Option<usize>,
    pub logp: Option<f64>,
}

/// What the alternatives are searched in.
pub struct AltSources<'a> {
    /// CSI:FingerID candidates of the feature (five at most).
    pub csi: &'a [StructureCandidate],
    /// The cleaned spectrum of the feature, if it has one.
    pub exp: Option<&'a Ms2>,
    /// m/z tolerance of the spectral comparison (`tol_da`).
    pub tol: f64,
    pub st: &'a dyn Structures,
}

/// The neutral formula of `text` in the canonical order, `None` when it cannot be read.
fn canon(text: &str) -> Option<String> {
    let f = parse_formula(text.trim());
    (!f.is_empty()).then(|| fmt_formula(&f))
}

fn trimmed(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|x| !x.is_empty())
}

/// Two alternatives denote the same reference only when their strongest available structure identifiers agree.
/// Never collapses distinct full InChIKeys or distinct SMILES that share a 14-char connectivity block or name.
fn same_ref(a: &Alt, b: &Alt) -> bool {
    if let (Some(ak), Some(bk)) = (
        trimmed(a.inchikey.as_deref()),
        trimmed(b.inchikey.as_deref()),
    ) {
        return ak == bk;
    }
    match (trimmed(a.smiles.as_deref()), trimmed(b.smiles.as_deref())) {
        (Some(asmi), Some(bsmi)) => {
            asmi == bsmi
                && match (trimmed(a.ik1.as_deref()), trimmed(b.ik1.as_deref())) {
                    (Some(x), Some(y)) => x == y,
                    _ => true,
                }
        }
        (Some(_), None) | (None, Some(_)) => false,
        (None, None) => match (trimmed(a.ik1.as_deref()), trimmed(b.ik1.as_deref())) {
            (Some(x), Some(y)) => x == y,
            (None, None) => a.name.trim().eq_ignore_ascii_case(b.name.trim()),
            _ => false,
        },
    }
}

/// Positive structural match required to transfer properties (`logP`, ` + CSI:FingerID`) between sources.
/// Rejects asymmetric full-key vs connectivity-only pairs, `ik1`-only pairs without SMILES, and name-only equality.
fn same_structure_match(a: &Alt, b: &Alt) -> bool {
    if let (Some(ak), Some(bk)) = (
        trimmed(a.inchikey.as_deref()),
        trimmed(b.inchikey.as_deref()),
    ) {
        return ak == bk;
    }
    if let (Some(asmi), Some(bsmi)) = (trimmed(a.smiles.as_deref()), trimmed(b.smiles.as_deref())) {
        return asmi == bsmi
            && match (trimmed(a.ik1.as_deref()), trimmed(b.ik1.as_deref())) {
                (Some(x), Some(y)) => x == y,
                _ => true,
            };
    }
    false
}

fn from_library(formula: &str, lib: &LibraryIndex, s: &AltSources) -> Vec<Alt> {
    let mut out: Vec<Alt> = Vec::new();
    for (k, file) in lib.files.iter().enumerate() {
        for (row, r) in file.records.iter().enumerate() {
            let own = canon(&r.formula).or_else(|| {
                s.st.formula(&r.smiles)
                    .map(|f| fmt_formula(&f))
                    .filter(|f| !f.is_empty())
            });
            if own.as_deref() != Some(formula) {
                continue;
            }
            let cmp = s
                .exp
                .filter(|e| !e.mz.is_empty() && !r.mz.is_empty())
                .map(|e| {
                    compare(
                        e,
                        &lib.ms2(super::libraries::Ref { file: k, row }),
                        s.tol,
                        None,
                        0.0,
                    )
                });
            let alt = Alt {
                name: if r.name.is_empty() {
                    "(unnamed)".to_string()
                } else {
                    r.name.clone()
                },
                source: format!("library: {}", file.label),
                entry: Some(r.entry.clone()).filter(|e| !e.is_empty()),
                inchikey: trimmed(Some(&r.inchikey)).map(str::to_string),
                ik1: Some(r.ik1.clone()).filter(|e| !e.is_empty()),
                smiles: Some(r.smiles.clone()).filter(|e| !e.is_empty()),
                score: cmp.as_ref().map(|c| round_to(c.cos, 4)),
                matched: cmp.as_ref().map(|c| c.matched),
                logp: None,
            };
            match out.iter_mut().find(|x| same_ref(x, &alt)) {
                Some(x) if alt.score > x.score => *x = alt,
                Some(_) => {}
                None => out.push(alt),
            }
        }
    }
    out
}

fn from_csi(formula: &str, s: &AltSources) -> Vec<Alt> {
    s.csi
        .iter()
        .filter(|c| canon(&c.formula).as_deref() == Some(formula))
        .map(|c| Alt {
            name: if c.name.is_empty() {
                c.smiles.clone()
            } else {
                c.name.clone()
            },
            source: "CSI:FingerID".to_string(),
            entry: None,
            inchikey: None,
            ik1: c.ik1.clone(),
            smiles: Some(c.smiles.clone()).filter(|x| !x.is_empty()),
            score: None,
            matched: None,
            logp: c.xlogp.filter(|v| v.is_finite()).map(|v| round_to(v, 2)),
        })
        .collect()
}

/// The alternatives with `formula` (neutral, any notation), best spectral score first, those without a score after, then by name and full identifiers.
/// A CSI:FingerID candidate merges its source label and logP into a library alternative only on a unique positive structural match (`same_structure_match`).
pub fn same_formula(formula: &str, lib: &LibraryIndex, src: &AltSources) -> Vec<Alt> {
    let Some(want) = canon(formula) else {
        return Vec::new();
    };
    let csi = from_csi(&want, src);
    let mut out = from_library(&want, lib, src);
    let lib_len = out.len();
    for (idx, c) in csi.iter().enumerate() {
        let lib_hits: Vec<usize> = (0..lib_len)
            .filter(|&i| same_structure_match(&out[i], c))
            .collect();
        let csi_hits = csi
            .iter()
            .enumerate()
            .filter(|&(j, other)| {
                j == idx
                    || lib_hits
                        .first()
                        .is_some_and(|&i| same_structure_match(&out[i], other))
            })
            .count();
        if lib_hits.len() == 1 && csi_hits == 1 {
            let x = &mut out[lib_hits[0]];
            x.source = format!("{} + CSI:FingerID", x.source);
            x.logp = x.logp.or(c.logp);
        } else {
            out.push(c.clone());
        }
    }
    out.sortc_by(|a, b| {
        let key = |x: &Alt| x.score.map_or(f64::INFINITY, |s| -s);
        key(a)
            .total_cmp(&key(b))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then(a.inchikey.cmp(&b.inchikey))
            .then(a.smiles.cmp(&b.smiles))
    });
    out
}
