#![cfg(feature = "attributio")]
//! Regressions for `attributio::review::structures::structures_of`: `Feature.smiles` keeps its actual source label instead of always being attributed to `CSI:FingerID`, and whitespace-padded duplicates are deduplicated cleanly.

use mzlab_feat::attributio::annotate::types::{CsiEvidence, GnpsEvidence, MzlibEvidence};
use mzlab_feat::attributio::annotate::Feature;
use mzlab_feat::attributio::review::structures::{block_of, structures_of};

const SMILES_R: &str = "C[C@H](O)C(=O)O";
const SMILES_S: &str = "C[C@@H](O)C(=O)O";

#[test]
fn library_fallback_smiles_is_never_labeled_csi_fingerid() {
    let gnps = Feature {
        smiles: Some(SMILES_R.into()),
        inchikey_source: Some("GNPS".into()),
        ..Feature::default()
    };
    assert_eq!(structures_of(&gnps), vec![("library", SMILES_R.into())]);

    let mzlib = Feature {
        smiles: Some(SMILES_S.into()),
        inchikey_source: Some("mzMine-library".into()),
        ..Feature::default()
    };
    assert_eq!(structures_of(&mzlib), vec![("library", SMILES_S.into())]);

    let unknown = Feature {
        smiles: Some(SMILES_R.into()),
        inchikey_source: None,
        ..Feature::default()
    };
    assert!(structures_of(&unknown).is_empty());
}

#[test]
fn sirius_source_keeps_csi_label_and_trims_duplicates() {
    let f = Feature {
        csi: CsiEvidence {
            smiles: Some(format!(" {SMILES_R} ")),
            ..CsiEvidence::default()
        },
        mzlib: MzlibEvidence {
            smiles: Some(SMILES_R.into()),
            ..MzlibEvidence::default()
        },
        gnps: GnpsEvidence {
            smiles: Some(format!(" {SMILES_S} ")),
            ..GnpsEvidence::default()
        },
        smiles: Some(format!(" {SMILES_S} ")),
        inchikey_source: Some("SIRIUS".into()),
        ..Feature::default()
    };
    assert_eq!(
        structures_of(&f),
        vec![
            ("CSI:FingerID", SMILES_R.into()),
            ("library", SMILES_S.into()),
        ]
    );
}

#[test]
fn the_key_of_a_structure_is_the_one_its_own_source_states() {
    let f = Feature {
        csi: CsiEvidence {
            smiles: Some("CCCO".into()),
            inchikey2d: Some("AAAAAAAAAAAAAA".into()),
            ..CsiEvidence::default()
        },
        mzlib: MzlibEvidence {
            smiles: Some("CC(C)O".into()),
            inchikey: Some("BBBBBBBBBBBBBB-UHFFFAOYSA-N".into()),
            ..MzlibEvidence::default()
        },
        gnps: GnpsEvidence {
            smiles: Some("COCC".into()),
            ..GnpsEvidence::default()
        },
        smiles: Some("CCCO".into()),
        inchikey_skeleton: Some("AAAAAAAAAAAAAA".into()),
        inchikey_source: Some("SIRIUS".into()),
        ..Feature::default()
    };
    assert_eq!(block_of(&f, "CC(C)O").as_deref(), Some("BBBBBBBBBBBBBB"));
    assert_eq!(block_of(&f, " CCCO ").as_deref(), Some("AAAAAAAAAAAAAA"));
    // a structure without a key does not take the one of another source
    assert_eq!(block_of(&f, "COCC"), None);
}
