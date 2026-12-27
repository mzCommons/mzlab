//! Grouped hits in `matchres` must never inherit a sibling's SMILES, including across opposite stereoisomers, name matches, and group merges (#8940).

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::frag_tol::FragTol;
use mzlab_lib::libinfo::{Declared, Kind};
use mzlab_lib::libset::LibSet;
use mzlab_lib::matchres::{match_query, MatchParams};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::search::{Query, Tol};
use mzlab_lib::spec::{Meta, Spectrum};

const MZ: [f64; 6] = [60.1, 80.2, 100.3, 120.4, 150.5, 170.6];
const IT_BEST: [f64; 6] = [100.0, 400.0, 900.0, 300.0, 700.0, 200.0];
const IT_SECOND: [f64; 6] = [100.0, 400.0, 900.0, 300.0, 700.0, 80.0];
const IT_THIRD: [f64; 6] = [100.0, 150.0, 900.0, 300.0, 200.0, 80.0];

const KEY_R: &str = "AAAAAAAAAAAAAA-BBBBBBBBBB-N";
const KEY_S: &str = "AAAAAAAAAAAAAA-CCCCCCCCCC-N";
const KEY_B: &str = "AAAAAAAAAAAAAA-DDDDDDDDDD-N";
const SMI_R: &str = "C[C@H](O)Cl";
const SMI_S: &str = "C[C@@H](O)Cl";

fn sp(name: &str, key: &str, smiles: &str, it: &[f64]) -> Spectrum {
    Spectrum {
        prec: 200.1,
        pol: 1,
        mz: MZ.to_vec(),
        it: it.to_vec(),
        meta: Meta {
            name: name.into(),
            inchikey: key.into(),
            smiles: smiles.into(),
            formula: "C2H5ClO".into(),
            accession: format!("ACC-{name}-{key}"),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        rt: None,
        ri: None,
        ei: false,
    }
}

fn open(set: &[Spectrum]) -> Library<Vec<u8>> {
    let o = BuildOpts {
        declared: Declared {
            kind: Some(Kind::Experimental),
            ..Declared::default()
        },
        ..BuildOpts::default()
    };
    let (b, _) = build_in_memory(set, o).unwrap();
    Library::open(b, CACHE_BYTES).unwrap()
}

fn run(set: &LibSet<Vec<u8>>) -> mzlab_lib::matchres::MatchResult {
    let q = Query::new(200.1, 1, &MZ, &IT_BEST).unwrap();
    let mut p = MatchParams::new(Tol::Ppm(10.0), FragTol::from(0.01), (1u16 << set.len()) - 1);
    p.lib_names = (0..set.len()).map(|i| format!("lib{i}")).collect();
    match_query(set, &q, &p).unwrap()
}

#[test]
fn grouped_stereoisomer_never_borrows_sibling_smiles() {
    let l0 = open(&[sp("Iso R", KEY_R, "", &IT_BEST)]);
    let l1 = open(&[sp("Iso S", KEY_S, SMI_S, &IT_SECOND)]);
    let set = LibSet::new(vec![l0, l1]).unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    let c = &r.compounds[0];
    assert_eq!(c.name, "Iso R");
    assert_eq!(c.smiles, "");
    assert_eq!(c.spectra.len(), 2);
    let mut keys: Vec<&str> = c.spectra.iter().map(|s| s.inchikey.as_str()).collect();
    keys.sort();
    assert_eq!(keys, vec![KEY_R, KEY_S]);
}

#[test]
fn name_matched_hit_never_borrows_sibling_smiles() {
    let l0 = open(&[sp("Invented", "", "", &IT_BEST)]);
    let l1 = open(&[sp("Invented", KEY_S, SMI_S, &IT_SECOND)]);
    let set = LibSet::new(vec![l0, l1]).unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    assert_eq!(r.compounds[0].smiles, "");
}

#[test]
fn group_merge_never_borrows_absorbed_group_smiles() {
    let l0 = open(&[sp("Alpha", "", "", &IT_BEST)]);
    let l1 = open(&[sp("Beta", KEY_S, SMI_S, &IT_SECOND)]);
    let l2 = open(&[sp("Alpha", KEY_B, SMI_R, &IT_THIRD)]);
    let set = LibSet::new(vec![l0, l1, l2]).unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    assert_eq!(r.compounds[0].name, "Alpha");
    assert_eq!(r.compounds[0].smiles, "");
    assert_eq!(r.compounds[0].spectra.len(), 3);
}

#[test]
fn representative_hit_keeps_its_own_smiles_unchanged() {
    let l0 = open(&[sp("Iso R", KEY_R, SMI_R, &IT_BEST)]);
    let l1 = open(&[sp("Iso S", KEY_S, SMI_S, &IT_SECOND)]);
    let set = LibSet::new(vec![l0, l1]).unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    assert_eq!(r.compounds[0].name, "Iso R");
    assert_eq!(r.compounds[0].smiles, SMI_R);
}
