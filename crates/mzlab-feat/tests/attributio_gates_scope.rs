#![cfg(feature = "attributio")]
//! Regressions for `attributio::annotate::gates`: strict InChIKey block validation, gating `mzlib` structure fields on `exact`, retaining full keys, and never falling back to an unselected source's SMILES.

#[macro_use]
mod attributio_common;
use attributio_common::*;
use mzlab_feat::attributio::annotate::gates::{apply_gates, inchikey_block};
use mzlab_feat::attributio::annotate::types::{CsiEvidence, GnpsEvidence, MzlibEvidence};
use mzlab_feat::attributio::annotate::{AnnotationSettings, Feature};

const FULL_R: &str = "ABCDEFGHIJKLMN-RRRRRRRRRR-N";
const FULL_S: &str = "ABCDEFGHIJKLMN-SSSSSSSSSS-N";
const FULL_M: &str = "OPQRSTUVWXYZAB-MMMMMMMMMM-N";
const SMILES_R: &str = "C[C@H](O)C(=O)O";
const SMILES_S: &str = "C[C@@H](O)C(=O)O";
const SMILES_M: &str = "CC(N)C(=O)O";

fn run(mut feats: Vec<Feature>) -> Vec<Feature> {
    let c = fixture("campagna_sintetica").campaign;
    let s = AnnotationSettings::default();
    apply_gates(&mut feats, &c, &[], &s).expect("apply_gates");
    feats
}

#[test]
fn skeleton_rejects_malformed_text_and_uppercases_valid_blocks() {
    assert_eq!(inchikey_block(Some("NOT-AN-INCHIKEY-123")), None);
    assert_eq!(inchikey_block(Some("12345678901234-UHFFFAOYSA-N")), None);
    assert_eq!(inchikey_block(Some("ABCDEFGHIJKLMNXYZ")), None);
    assert_eq!(
        inchikey_block(Some(" abcdefghijklmn-rrrrrrrrrr-n ")).as_deref(),
        Some("ABCDEFGHIJKLMN")
    );
    assert_eq!(
        inchikey_block(Some("abcdefghijklmn")).as_deref(),
        Some("ABCDEFGHIJKLMN")
    );
}

#[test]
fn non_exact_mzlib_keeps_reference_block_without_populating_exact_inchikey() {
    let non_exact = Feature {
        pol: "POS".into(),
        id: 1,
        gnps: GnpsEvidence {
            name: Some("NonExactGnps".into()),
            inchikey: Some(FULL_S.into()),
            smiles: Some(SMILES_S.into()),
            exact: false,
            ..GnpsEvidence::default()
        },
        mzlib: MzlibEvidence {
            name: Some("NonExact".into()),
            inchikey: Some(FULL_M.into()),
            smiles: Some(SMILES_M.into()),
            exact: false,
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let only_smiles = Feature {
        pol: "POS".into(),
        id: 2,
        mzlib: MzlibEvidence {
            name: Some("NoKey".into()),
            smiles: Some(SMILES_M.into()),
            exact: true,
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let got = run(vec![non_exact, only_smiles]);
    // Non-exact mzlib preserves legacy loader_block/source reference parity, never sets exact Feature.inchikey.
    assert_eq!(got[0].inchikey, None);
    assert_eq!(got[0].inchikey_skeleton.as_deref(), Some("OPQRSTUVWXYZAB"));
    assert_eq!(got[0].inchikey_source.as_deref(), Some("mzMine-library"));
    assert_eq!(got[0].smiles.as_deref(), Some(SMILES_M));

    // Unkeyed smiles-only entry never populates any structure or source field.
    assert_eq!(got[1].inchikey, None);
    assert_eq!(got[1].inchikey_skeleton, None);
    assert_eq!(got[1].smiles, None);
    assert_eq!(got[1].inchikey_source, None);
}

#[test]
fn winning_source_retains_full_inchikey_and_own_smiles_only() {
    let mzlib_exact = Feature {
        pol: "POS".into(),
        id: 1,
        mzlib: MzlibEvidence {
            name: Some("ExactMzlib".into()),
            inchikey: Some(format!(" {FULL_M} ")),
            smiles: Some(SMILES_M.into()),
            exact: true,
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let gnps_beats_mzlib = Feature {
        pol: "POS".into(),
        id: 2,
        gnps: GnpsEvidence {
            name: Some("ExactGnps".into()),
            inchikey: Some(FULL_R.into()),
            smiles: Some(SMILES_R.into()),
            exact: true,
            ..GnpsEvidence::default()
        },
        mzlib: MzlibEvidence {
            name: Some("ExactMzlib".into()),
            inchikey: Some(FULL_S.into()),
            smiles: Some(SMILES_S.into()),
            exact: true,
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let sirius_no_smiles = Feature {
        pol: "POS".into(),
        id: 3,
        csi: CsiEvidence {
            inchikey2d: Some("ABCDEFGHIJKLMN".into()),
            smiles: None,
            ..CsiEvidence::default()
        },
        gnps: GnpsEvidence {
            inchikey: Some(FULL_S.into()),
            smiles: Some(SMILES_S.into()),
            exact: true,
            ..GnpsEvidence::default()
        },
        ..Feature::default()
    };
    let got = run(vec![mzlib_exact, gnps_beats_mzlib, sirius_no_smiles]);

    assert_eq!(got[0].inchikey_source.as_deref(), Some("mzMine-library"));
    assert_eq!(got[0].inchikey.as_deref(), Some(FULL_M));
    assert_eq!(got[0].inchikey_skeleton.as_deref(), Some("OPQRSTUVWXYZAB"));
    assert_eq!(got[0].smiles.as_deref(), Some(SMILES_M));

    assert_eq!(got[1].inchikey_source.as_deref(), Some("GNPS"));
    assert_eq!(got[1].inchikey.as_deref(), Some(FULL_R));
    assert_eq!(got[1].inchikey_skeleton.as_deref(), Some("ABCDEFGHIJKLMN"));
    assert_eq!(got[1].smiles.as_deref(), Some(SMILES_R));

    assert_eq!(got[2].inchikey_source.as_deref(), Some("SIRIUS"));
    assert_eq!(got[2].inchikey.as_deref(), Some("ABCDEFGHIJKLMN"));
    assert_eq!(got[2].inchikey_skeleton.as_deref(), Some("ABCDEFGHIJKLMN"));
    assert_eq!(got[2].smiles, None, "must not borrow GNPS SMILES");
}

#[test]
fn oversized_prefix_preserves_legacy_loader_block_without_exact_match() {
    let oversized = "AAAAAAAAAAAAAAAAAAAAAAAAAA-UHFFFAOYSA-N";
    assert_eq!(inchikey_block(Some(oversized)), None);
    let feat = Feature {
        pol: "POS".into(),
        id: 2,
        mzlib: MzlibEvidence {
            name: Some("OversizedRef".into()),
            inchikey: Some(oversized.into()),
            exact: false,
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let got = run(vec![feat]);
    assert_eq!(got[0].inchikey, None);
    assert_eq!(got[0].inchikey_skeleton.as_deref(), Some("AAAAAAAAAAAAAA"));
    assert_eq!(got[0].inchikey_source.as_deref(), Some("mzMine-library"));
}

#[test]
fn dangling_truncated_and_bad_suffixes_are_rejected_and_never_cross_pair() {
    for bad in [
        "ABCDEFGHIJKLMN-",
        "ABCDEFGHIJKLMN-RRRRR",
        "ABCDEFGHIJKLMN-BAD",
        "ABCDEFGHIJKLMN-RRRRRRRRRR-1",
    ] {
        assert_eq!(inchikey_block(Some(bad)), None, "{bad}");
    }
    let feat = Feature {
        pol: "POS".into(),
        id: 3,
        csi: CsiEvidence {
            inchikey2d: Some("ABCDEFGHIJKLMN-BAD".into()),
            smiles: Some("CC".into()),
            ..CsiEvidence::default()
        },
        gnps: GnpsEvidence {
            name: Some("ValidLower".into()),
            inchikey: Some(FULL_M.into()),
            smiles: Some(SMILES_M.into()),
            exact: true,
            ..GnpsEvidence::default()
        },
        ..Feature::default()
    };
    let got = run(vec![feat]);
    // Legacy provenance stays on SIRIUS; exact Feature.inchikey must never fall through to GNPS.
    assert_eq!(got[0].inchikey_source.as_deref(), Some("SIRIUS"));
    assert_eq!(got[0].inchikey_skeleton.as_deref(), Some("ABCDEFGHIJKLMN"));
    assert_eq!(got[0].smiles.as_deref(), Some("CC"));
    assert_eq!(got[0].inchikey, None);
}
