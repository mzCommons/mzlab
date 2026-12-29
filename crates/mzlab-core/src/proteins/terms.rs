//! What mzIdentML and mzTab both say: the terms of the vocabulary, the ids of the spectra, the modifications of a match.

use super::study::{Run, Seen};
use super::Results;
use crate::pepsearch::{Enzyme, Hit, ModRule, SiteChance};
use crate::peptide::{Known, Site};

/// (accession, name) of the PSI-MS vocabulary.
pub(super) type Term = (&'static str, &'static str);

pub(super) const LABEL_FREE: Term = ("MS:1001834", "LC-MS label-free quantitation analysis");
pub(super) const NO_LABEL: Term = ("MS:1002038", "label free sample");
pub(super) const AREA: Term = ("MS:1001844", "MS1 feature area");
pub(super) const SPECTRUM_Q: Term = ("MS:1002354", "PSM-level q-value");
pub(super) const PEPTIDE_Q: Term = ("MS:1001868", "distinct peptide-level q-value");
pub(super) const PROTEIN_Q: Term = ("MS:1002373", "protein group-level q-value");
pub(super) const CHANCE: Term = ("MS:1001876", "modification probability");
pub(super) const SHA: Term = ("MS:1003151", "SHA-256");
pub(super) const FASTA: Term = ("MS:1001348", "FASTA format");

/// The start of the spectrum ids of each maker, and the name of their format.
const IDS: [(&str, Term); 6] = [
    ("controllerType=", ("MS:1000768", "Thermo nativeID format")),
    ("function=", ("MS:1000769", "Waters nativeID format")),
    ("sample=", ("MS:1000770", "WIFF nativeID format")),
    (
        "scanId=",
        ("MS:1001508", "Agilent MassHunter nativeID format"),
    ),
    ("frame=", ("MS:1002818", "Bruker TDF nativeID format")),
    ("scan=", ("MS:1000776", "scan number only nativeID format")),
];
/// Any other file: the place of the spectrum, from 0.
const PLACE: Term = ("MS:1000774", "multiple peak list nativeID format");

/// The formats the vocabulary has a term for, by the end of the name.
const FILES: [(&str, Term); 7] = [
    (".mzml", ("MS:1000584", "mzML format")),
    (".mzml.gz", ("MS:1000584", "mzML format")),
    (".mzxml", ("MS:1000566", "ISB mzXML format")),
    (".mgf", ("MS:1001062", "Mascot MGF format")),
    (".wiff", ("MS:1000562", "ABI WIFF format")),
    (".raw", ("MS:1000563", "Thermo RAW format")),
    (".baf", ("MS:1000815", "Bruker BAF format")),
];

/// A run of another format, or whose name has no ending.
const ANY_FILE: Term = ("MS:1000560", "mass spectrometer file format");

/// The format of the ids of a run. All its spectra must have it, or their places are given.
pub(super) fn id_format(spectra: &[Seen]) -> Term {
    let same = |start: &str| spectra.iter().all(|s| s.native.starts_with(start));
    let known = IDS
        .iter()
        .find(|(start, _)| !spectra.is_empty() && same(start));
    known.map_or(PLACE, |k| k.1)
}

impl Run {
    pub(super) fn spectrum_id(&self, s: &Seen) -> String {
        match self.ids == PLACE {
            true => format!("index={}", s.index),
            false => s.native.clone(),
        }
    }

    pub(super) fn file_format(&self) -> Term {
        let name = self.name.to_ascii_lowercase();
        let known = FILES.iter().find(|(end, _)| name.ends_with(end));
        // a Waters run is a `.raw` too
        match known.map_or(ANY_FILE, |k| k.1) {
            ("MS:1000563", _) if self.ids != IDS[0].1 => ("MS:1000526", "Waters raw format"),
            found => found,
        }
    }
}

pub(super) fn enzyme(e: Enzyme) -> Term {
    match e {
        Enzyme::Trypsin => ("MS:1001251", "Trypsin"),
        Enzyme::TrypsinP => ("MS:1001313", "Trypsin/P"),
        Enzyme::LysC => ("MS:1001309", "Lys-C"),
        Enzyme::ArgC => ("MS:1001303", "Arg-C"),
        Enzyme::GluC => ("MS:1001917", "glutamyl endopeptidase"),
        Enzyme::AspN => ("MS:1001304", "Asp-N"),
        Enzyme::Chymotrypsin => ("MS:1001306", "Chymotrypsin"),
    }
}

/// The Unimod entry of a rule; none for a modification written as a mass or a formula.
pub(super) fn unimod(r: &ModRule) -> Option<&'static Known> {
    r.modification.known
}

/// Place of a site, from 1: 0 is the start of the chain, one more than the last residue its end.
pub(super) use crate::pepsearch::route::place;

/// A file name as the path of a `file:///` location.
pub(super) fn location(name: &str) -> String {
    let mut out = String::from("file:///");
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// An accepted match with everything a file says of it.
pub(super) struct Match<'a> {
    pub hit: &'a Hit,
    pub run: usize,
    pub seen: &'a Seen,
    pub q: f64,
    /// Its place in `Results::peptides`.
    pub peptide: usize,
    /// ProForma: the same text is the same peptide.
    pub text: String,
}

impl Match<'_> {
    pub fn sites(&self) -> &[SiteChance] {
        &self.seen.sites
    }
}

impl Results {
    pub(super) fn all_matches(&self) -> Vec<Match<'_>> {
        let each = self.matches().into_iter();
        each.map(|(hit, (run, k), q, peptide)| Match {
            hit,
            run,
            seen: &self.study.runs[run].spectra[k],
            q,
            peptide,
            text: self.study.db.text(hit),
        })
        .collect()
    }

    /// The residue before and after a peptide in a protein, `-` at the ends of the chain.
    pub(super) fn beside(&self, protein: u32, start: usize, length: usize) -> [char; 2] {
        let s = &self.study.db.all_proteins()[protein as usize].sequence;
        let at = |i: Option<usize>| {
            let one = i.and_then(|i| s.get(i)).filter(|b| **b != b'*');
            one.map_or('-', |b| char::from(*b))
        };
        [at(start.checked_sub(1)), at(Some(start + length))]
    }

    /// Every modification of a match with its site, the fixed ones too.
    pub(super) fn modifications(&self, h: &Hit) -> Vec<(Site, &ModRule, bool)> {
        self.study.db.modifications(h)
    }
}
