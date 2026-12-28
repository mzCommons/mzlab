//! Additive `reference` and `evidence_scope` objects for `candidates/1` hits (`flowmatch`).
//! Keeps untouched source metadata separate from the structural resolution supported by an achiral MS/MS match alone.

use crate::evidence_scope::{connectivity_key, has_full_inchikey, Scope, STEREO};
use crate::spec::Meta;
use mzlab_core::json::Out;

/// Appends `"reference"` (original library metadata, unchanged) and `"evidence_scope"` (what the spectral match alone supports).
pub(super) fn write(o: &mut Out, m: &Meta, scope: Scope) {
    let conn = connectivity_key(&m.inchikey);
    let full_key = has_full_inchikey(&m.inchikey);
    let has_smiles = !m.smiles.trim().is_empty();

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
        .str(scope.resolution);
    o.raw(",\"stereochemistry\":").str(STEREO);
    o.raw(",\"basis\":").str(scope.basis);
    o.raw(",\"has_full_inchikey\":")
        .raw(if full_key { "true" } else { "false" });
    o.raw(",\"has_smiles\":")
        .raw(if has_smiles { "true" } else { "false" });
    o.raw("}");
}
