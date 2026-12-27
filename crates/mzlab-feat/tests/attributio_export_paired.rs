#![cfg(feature = "attributio")]
//! Regressions for `attributio::export::ctx::FRow`: `match_inchikey`, `match_smiles`, and `ref_uses` must stay on the same reference source when GNPS and mzMine disagree or one field is missing.

use mzlab_feat::attributio::annotate::types::{GnpsEvidence, MzlibEvidence};
use mzlab_feat::attributio::annotate::Feature;
use mzlab_feat::attributio::export::ctx::{FRow, GnpsProv};

const KEY_G: &str = "ABCDEFGHIJKLMN-GGGGGGGGGG-N";
const KEY_M: &str = "OPQRSTUVWXYZAB-MMMMMMMMMM-N";
const SMILES_G: &str = "C[C@H](O)C(=O)O";
const SMILES_M: &str = "C[C@@H](O)C(=O)O";
const USI_G: &str = "mzspec:GNPS:SYNTH:scan:1";
const USI_M: &str = "mzspec:MZLIB:SYNTH:scan:2";

fn row<'a>(f: &'a Feature, gp: GnpsProv, mz_uses: Option<&str>) -> FRow<'a> {
    FRow {
        f,
        identity: None,
        gp,
        mz_method: None,
        mz_uses: mz_uses.map(str::to_string),
        mz_entry: None,
        rt_outlier: false,
        area: Vec::new(),
        total_area: 0.0,
        rt_z: None,
        rt_note: None,
    }
}

#[test]
fn gnps_missing_smiles_or_usi_never_borrows_from_mzlib() {
    let f = Feature {
        gnps: GnpsEvidence {
            smiles: None,
            ..GnpsEvidence::default()
        },
        mzlib: MzlibEvidence {
            inchikey: Some(KEY_M.into()),
            smiles: Some(SMILES_M.into()),
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let gp = GnpsProv {
        inchikey: Some(format!(" {KEY_G} ")),
        library_uses: None,
        ..GnpsProv::default()
    };
    let r = row(&f, gp, Some(USI_M));
    assert_eq!(r.match_inchikey(), Some(KEY_G));
    assert_eq!(r.match_smiles(), None);
    assert_eq!(r.ref_uses(), None);
}

#[test]
fn gnps_missing_inchikey_never_borrows_from_mzlib() {
    let f = Feature {
        gnps: GnpsEvidence {
            smiles: Some(format!(" {SMILES_G} ")),
            ..GnpsEvidence::default()
        },
        mzlib: MzlibEvidence {
            inchikey: Some(KEY_M.into()),
            smiles: Some(SMILES_M.into()),
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let gp = GnpsProv {
        library_uses: Some(USI_G.into()),
        ..GnpsProv::default()
    };
    let r = row(&f, gp, Some(USI_M));
    assert_eq!(r.match_inchikey(), None);
    assert_eq!(r.match_smiles(), Some(SMILES_G));
    assert_eq!(r.ref_uses(), Some(USI_G));
}

#[test]
fn mzlib_only_preserves_raw_full_identifiers() {
    let raw_key = "AAAAAAAAAAAAAAAAAAAAAAAAAA-UHFFFAOYSA-N";
    let f = Feature {
        mzlib: MzlibEvidence {
            inchikey: Some(raw_key.into()),
            smiles: Some(SMILES_M.into()),
            ..MzlibEvidence::default()
        },
        ..Feature::default()
    };
    let r = row(&f, GnpsProv::default(), Some(USI_M));
    assert_eq!(r.match_inchikey(), Some(raw_key));
    assert_eq!(r.match_smiles(), Some(SMILES_M));
    assert_eq!(r.ref_uses(), Some(USI_M));
}
