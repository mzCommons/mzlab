//! What names a library record and its makers: the InChIKey, the identifier at the source, the credits its licence asks to keep and the collision energy.

use super::rec::{is_placeholder, Rec, K};
use super::{limit, Meta, PUBLICATION_NOTE};

/// `AAAAAAAAAAAAAA-BBBBBBBBBB-N`, or its first block alone: `INCHIAUX` can also hold other text.
fn looks_like_key(v: &str) -> bool {
    let first = v.trim().split('-').next().unwrap_or("");
    first.len() == 14 && first.bytes().all(|c| c.is_ascii_uppercase())
}

/// The collision energy as text: mzmine writes a list even for one value (`[30.0]`, `[20.0, 40.0]`), so its brackets go.
pub(super) fn energy_of(c: &Rec) -> String {
    let v = c.get(&[K::CollisionEnergy, K::Ce]).unwrap_or("").trim();
    limit(
        v.strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(v),
    )
}

/// The InChIKey of a record; when it gives only an InChI, the first block derived from it (14 letters, never a made-up second block).
pub(super) fn inchikey_of(c: &Rec) -> String {
    // GNPS and mzmine write the InChIKey of an MGF record in `INCHIAUX`
    let aux = c.get(&[K::InchiAux]).filter(|k| looks_like_key(k));
    for key in [c.get(&[K::InchiKey, K::InchiKeySmiles]), aux] {
        let key = limit(key.unwrap_or(""));
        if !is_placeholder(&key) && !crate::inchikey::is_empty_key(&key) {
            return key;
        }
    }
    c.get(&[K::Inchi])
        .and_then(crate::inchikey::skeleton_from_inchi)
        .unwrap_or_default()
}

/// The structure as SMILES, or nothing when the source says that it has none (`N/A`).
pub(super) fn smiles_of(c: &Rec) -> String {
    let known = |k: K| c.get(&[k]).filter(|v| !is_placeholder(v));
    limit(
        known(K::Smiles)
            .or_else(|| known(K::IsomericSmiles))
            .unwrap_or(""),
    )
}

/// Who made the record and the notices its licence asks to keep: the authors, or the group leader and the operator that GNPS and mzmine state in their
/// place, then the copyright notice and the publication of a MassBank record.
pub(super) fn credits_of(c: &Rec) -> String {
    let said = |k: K| c.get(&[k]).map(str::trim).filter(|v| !is_placeholder(v));
    let mut out = String::from(c.get(&[K::Authors, K::Author]).unwrap_or(""));
    if is_placeholder(&out) {
        // a number is not a person: elsewhere `pI` is an isoelectric point
        let named = |k: K| said(k).filter(|v| v.contains(char::is_alphabetic));
        let (lead, by) = (named(K::Pi), named(K::DataCollector));
        let by = by.filter(|b| lead.is_none_or(|l| !l.eq_ignore_ascii_case(b)));
        let who: Vec<&str> = lead.into_iter().chain(by).collect();
        if !who.is_empty() {
            out = who.join("; ");
        }
    }
    let mut note = |label: &str, text: &str| {
        let gap = if out.is_empty() { "" } else { " " };
        out.push_str(&format!("{gap}[{label}{text}]"));
    };
    if let Some(v) = said(K::Copyright) {
        let named = v.contains('©') || v.to_ascii_lowercase().contains("copyright");
        note(if named { "" } else { "Copyright: " }, v);
    }
    if let Some(v) = said(K::Publication) {
        note(PUBLICATION_NOTE, v);
    }
    limit(&out)
}

/// The identifier of the record at its source. MSnLib and mzmine number the spectra of each file from 1: such a number says nothing without the file,
/// so the USI stands in for it when the record has one.
pub(super) fn accession_of(c: &Rec) -> String {
    let id = c
        .get(&[K::Accession, K::SpectrumId, K::LibId, K::Usi, K::Db, K::Id])
        .unwrap_or("");
    let usi = c.get(&[K::Usi]).filter(|u| u.starts_with("mzspec:"));
    limit(match usi {
        Some(u) if id.bytes().all(|b| b.is_ascii_digit()) => u,
        _ => id,
    })
}

pub(super) fn build_meta(c: &Rec, name: String, adduct: &str, charge: i8) -> Meta {
    let g = |keys: &[K]| limit(c.get(keys).unwrap_or(""));
    Meta {
        charge,
        name,
        adduct: limit(adduct),
        ce: energy_of(c),
        instrument: g(&[K::InstrumentType, K::Instrument, K::SourceInstrument]),
        formula: g(&[K::Formula, K::MolFormula, K::MolecularFormula, K::Form]),
        inchikey: inchikey_of(c),
        smiles: smiles_of(c),
        accession: accession_of(c),
        authors: credits_of(c),
        license: g(&[K::License, K::Licence]),
    }
}
