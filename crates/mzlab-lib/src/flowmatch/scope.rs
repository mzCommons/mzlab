//! Additive `reference` and `evidence_scope` objects for `candidates/1` hits (`flowmatch`).
//! Keeps untouched source metadata separate from the structural resolution supported by an achiral MS/MS match alone.

use crate::spec::Meta;
use mzlab_core::json::Out;

/// Standard 14-character InChIKey connectivity block (uppercased), or `None` when absent or malformed.
pub(super) fn connectivity_key(inchikey: &str) -> Option<String> {
    let s = inchikey.trim();
    let b = s.as_bytes();
    if b.len() < 14 || !b[..14].iter().all(u8::is_ascii_alphabetic) {
        return None;
    }
    if b.len() > 14 && b[14] != b'-' {
        return None;
    }
    Some(s[..14].to_ascii_uppercase())
}

/// True only when `inchikey` has the full 27-character `14-10-1` ASCII alphabetic InChIKey format.
pub(super) fn has_full_inchikey(inchikey: &str) -> bool {
    let b = inchikey.trim().as_bytes();
    b.len() == 27
        && b[14] == b'-'
        && b[25] == b'-'
        && b[..14].iter().all(u8::is_ascii_alphabetic)
        && b[15..25].iter().all(u8::is_ascii_alphabetic)
        && b[26].is_ascii_alphabetic()
}

/// Appends `"reference"` (original library metadata, unchanged) and `"evidence_scope"` (what the spectral match alone supports).
pub(super) fn write(o: &mut Out, m: &Meta, is_analog: bool) {
    let conn = connectivity_key(&m.inchikey);
    let full_key = has_full_inchikey(&m.inchikey);
    let has_smiles = !m.smiles.trim().is_empty();
    let (resolution, basis) = if is_analog {
        ("analog", "analog_ms2")
    } else if conn.is_some() {
        ("connectivity", "exact_ms2")
    } else {
        ("candidate", "exact_ms2")
    };

    o.raw(",\"reference\":{\"id\":").str(&m.accession);
    o.raw(",\"name\":").str(&m.name);
    o.raw(",\"inchikey\":").str(&m.inchikey);
    o.raw(",\"smiles\":").str(&m.smiles);
    o.raw(",\"formula\":").str(&m.formula);
    o.raw(",\"adduct\":").str(&m.adduct);
    match conn {
        Some(k) => o.raw(",\"connectivity_key\":").str(&k),
        None => o.raw(",\"connectivity_key\":null"),
    };
    o.raw("}");

    o.raw(",\"evidence_scope\":{\"supported_resolution\":")
        .str(resolution);
    o.raw(",\"stereochemistry\":\"unconfirmed\",\"basis\":")
        .str(basis);
    o.raw(",\"has_full_inchikey\":")
        .raw(if full_key { "true" } else { "false" });
    o.raw(",\"has_smiles\":")
        .raw(if has_smiles { "true" } else { "false" });
    o.raw("}");
}
