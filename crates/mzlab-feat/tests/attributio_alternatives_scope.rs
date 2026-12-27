#![cfg(feature = "attributio")]
//! Regressions for `attributio::review::alternatives::same_formula`: distinct stereoisomers sharing a connectivity block stay separate with their full InChIKeys, and CSI:FingerID `logP` / source merging only occurs on a unique exact reference match.

use mzlab_feat::attributio::review::alternatives::{same_formula, AltSources};
use mzlab_feat::attributio::review::libraries::{LibFormat, LibInput, LibraryIndex};
use mzlab_feat::attributio::review::matching::Ms2;
use mzlab_feat::attributio::review::sources::StructureCandidate;
use mzlab_feat::attributio::review::structures::NoStructures;

const KEY_R: &str = "ABCDEFGHIJKLMN-RRRRRRRRRR-N";
const KEY_S: &str = "ABCDEFGHIJKLMN-SSSSSSSSSS-N";
const SMILES_R: &str = "C[C@H](O)C(=O)O";
const SMILES_S: &str = "C[C@@H](O)C(=O)O";

fn synth_lib() -> LibraryIndex {
    let text = concat!(
        r#"{"compound_name":"Ref-R","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","smiles":"C[C@H](O)C(=O)O","formula":"C6H12O3","precursor_mz":240.15,"adduct":"[M+H]+","ion_mode":"positive","lib_id":"ACC-R","peaks":[[61.1,700],[85.15,900],[99.3,1000]]}"#,
        "\n",
        r#"{"compound_name":"Ref-S","inchikey":"ABCDEFGHIJKLMN-SSSSSSSSSS-N","smiles":"C[C@@H](O)C(=O)O","formula":"C6H12O3","precursor_mz":240.15,"adduct":"[M+H]+","ion_mode":"positive","lib_id":"ACC-S","peaks":[[61.1,700],[85.15,900],[99.3,950]]}"#,
        "\n",
    );
    LibraryIndex::build(vec![LibInput {
        label: "synthetic.json".into(),
        format: LibFormat::Json,
        bytes: text.as_bytes().to_vec(),
    }])
}

#[test]
fn opposite_stereoisomers_stay_distinct_and_keep_full_inchikeys() {
    let lib = synth_lib();
    let exp = Ms2 {
        mz: vec![61.1, 85.15, 99.3],
        it: vec![700.0, 900.0, 1000.0],
        prec: 240.15,
    };
    let csi = [StructureCandidate {
        rank: Some(1),
        name: "Ref-R".into(),
        smiles: SMILES_R.into(),
        xlogp: Some(1.25),
        ik1: Some("ABCDEFGHIJKLMN".into()),
        formula: "C6H12O3".into(),
    }];
    let src = AltSources {
        csi: &csi,
        exp: Some(&exp),
        tol: 0.02,
        st: &NoStructures,
    };
    let alts = same_formula("C6H12O3", &lib, &src);
    assert_eq!(alts.len(), 2, "{alts:?}");

    let r = alts
        .iter()
        .find(|a| a.inchikey.as_deref() == Some(KEY_R))
        .expect("Ref-R");
    let s = alts
        .iter()
        .find(|a| a.inchikey.as_deref() == Some(KEY_S))
        .expect("Ref-S");
    assert_eq!(r.smiles.as_deref(), Some(SMILES_R));
    assert_eq!(r.source, "library: synthetic.json + CSI:FingerID");
    assert_eq!(r.logp, Some(1.25));

    assert_eq!(s.smiles.as_deref(), Some(SMILES_S));
    assert_eq!(s.source, "library: synthetic.json");
    assert_eq!(s.logp, None, "must not borrow Ref-R's logP across stereo");
}

#[test]
fn connectivity_only_csi_candidate_never_attaches_logp_to_stereo_references() {
    let lib = synth_lib();
    let csi = [StructureCandidate {
        rank: Some(1),
        name: "Conn-Only".into(),
        smiles: String::new(),
        xlogp: Some(2.5),
        ik1: Some("ABCDEFGHIJKLMN".into()),
        formula: "C6H12O3".into(),
    }];
    let src = AltSources {
        csi: &csi,
        exp: None,
        tol: 0.02,
        st: &NoStructures,
    };
    let alts = same_formula("C6H12O3", &lib, &src);
    assert_eq!(alts.len(), 3, "{alts:?}");
    for key in [KEY_R, KEY_S] {
        let a = alts
            .iter()
            .find(|x| x.inchikey.as_deref() == Some(key))
            .expect(key);
        assert_eq!(a.source, "library: synthetic.json");
        assert_eq!(a.logp, None);
    }
    let conn = alts
        .iter()
        .find(|x| x.source == "CSI:FingerID")
        .expect("CSI row kept separately");
    assert_eq!(conn.logp, Some(2.5));
}

#[test]
fn ambiguous_csi_candidates_do_not_merge_onto_library_entry() {
    let lib = synth_lib();
    let csi = [
        StructureCandidate {
            rank: Some(1),
            name: "Ref-R-1".into(),
            smiles: SMILES_R.into(),
            xlogp: Some(1.1),
            ik1: Some("ABCDEFGHIJKLMN".into()),
            formula: "C6H12O3".into(),
        },
        StructureCandidate {
            rank: Some(2),
            name: "Ref-R-2".into(),
            smiles: SMILES_R.into(),
            xlogp: Some(3.3),
            ik1: Some("ABCDEFGHIJKLMN".into()),
            formula: "C6H12O3".into(),
        },
    ];
    let src = AltSources {
        csi: &csi,
        exp: None,
        tol: 0.02,
        st: &NoStructures,
    };
    let alts = same_formula("C6H12O3", &lib, &src);
    assert_eq!(alts.len(), 4, "{alts:?}");
    let r = alts
        .iter()
        .find(|x| x.inchikey.as_deref() == Some(KEY_R))
        .expect("Ref-R");
    assert_eq!(r.source, "library: synthetic.json");
    assert_eq!(r.logp, None);
}

#[test]
fn asymmetric_full_key_vs_connectivity_only_does_not_transfer_logp() {
    let text = concat!(
        r#"{"compound_name":"KeyOnly","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","smiles":"","formula":"C6H12O3","precursor_mz":240.15,"adduct":"[M+H]+","ion_mode":"positive","lib_id":"ACC-K","peaks":[[61.1,700],[85.15,900]]}"#,
        "\n",
    );
    let lib = LibraryIndex::build(vec![LibInput {
        label: "synthetic.json".into(),
        format: LibFormat::Json,
        bytes: text.as_bytes().to_vec(),
    }]);
    let csi = [StructureCandidate {
        rank: Some(1),
        name: "KeyOnly".into(),
        smiles: String::new(),
        xlogp: Some(2.75),
        ik1: Some("ABCDEFGHIJKLMN".into()),
        formula: "C6H12O3".into(),
    }];
    let src = AltSources {
        csi: &csi,
        exp: None,
        tol: 0.02,
        st: &NoStructures,
    };
    let alts = same_formula("C6H12O3", &lib, &src);
    assert_eq!(alts.len(), 2, "{alts:?}");
    let lib_row = alts
        .iter()
        .find(|x| x.inchikey.as_deref() == Some(KEY_R))
        .expect("library row");
    assert_eq!(lib_row.source, "library: synthetic.json");
    assert_eq!(lib_row.logp, None);
    let csi_row = alts
        .iter()
        .find(|x| x.source == "CSI:FingerID")
        .expect("CSI row");
    assert_eq!(csi_row.logp, Some(2.75));
}

#[test]
fn name_only_match_without_structure_evidence_does_not_transfer_logp() {
    let text = concat!(
        r#"{"compound_name":"SharedName","inchikey":"","smiles":"","formula":"C6H12O3","precursor_mz":240.15,"adduct":"[M+H]+","ion_mode":"positive","lib_id":"ACC-N","peaks":[[61.1,700],[85.15,900]]}"#,
        "\n",
    );
    let lib = LibraryIndex::build(vec![LibInput {
        label: "synthetic.json".into(),
        format: LibFormat::Json,
        bytes: text.as_bytes().to_vec(),
    }]);
    let csi = [StructureCandidate {
        rank: Some(1),
        name: "SharedName".into(),
        smiles: String::new(),
        xlogp: Some(1.8),
        ik1: None,
        formula: "C6H12O3".into(),
    }];
    let src = AltSources {
        csi: &csi,
        exp: None,
        tol: 0.02,
        st: &NoStructures,
    };
    let alts = same_formula("C6H12O3", &lib, &src);
    assert_eq!(alts.len(), 2, "{alts:?}");
    let lib_row = alts
        .iter()
        .find(|x| x.source == "library: synthetic.json")
        .expect("library row");
    assert_eq!(lib_row.logp, None);
    let csi_row = alts
        .iter()
        .find(|x| x.source == "CSI:FingerID")
        .expect("CSI row");
    assert_eq!(csi_row.logp, Some(1.8));
}
