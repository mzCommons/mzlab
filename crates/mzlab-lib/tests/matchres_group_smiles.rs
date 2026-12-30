//! Grouped hits in `matchres` must keep each spectrum's original `(inchikey, name, smiles)` intact without borrowing a sibling's SMILES,
//! across opposite stereoisomers, name matches, reordered hits, merged groups, and backward-compatible `libmatch/1` JSON (#8940).

use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::frag_tol::FragTol;
use mzlab_lib::libinfo::{Declared, Kind};
use mzlab_lib::libset::LibSet;
use mzlab_lib::matchres::{match_query, MatchParams};
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::search::{Query, Tol};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::Value;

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
        isolation: None,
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

fn triples(r: &mzlab_lib::matchres::MatchResult) -> Vec<(&str, &str, &str)> {
    r.compounds[0]
        .spectra
        .iter()
        .map(|s| (s.inchikey.as_str(), s.name.as_str(), s.smiles.as_str()))
        .collect()
}

fn json_triples(v: &Value) -> Vec<(&str, &str, &str)> {
    v["compounds"][0]["spectra"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["inchikey"].as_str().unwrap(),
                s["name"].as_str().unwrap(),
                s["smiles"].as_str().unwrap(),
            )
        })
        .collect()
}

#[test]
fn grouped_stereoisomer_carries_per_spectrum_identity_without_borrowing() {
    let l0 = open(&[sp("Iso R", KEY_R, "", &IT_BEST)]);
    let l1 = open(&[sp("Iso S", KEY_S, SMI_S, &IT_SECOND)]);
    let set = LibSet::new(vec![l0, l1]).unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    assert_eq!(r.compounds[0].name, "Iso R");
    assert_eq!(r.compounds[0].smiles, "");
    let want = vec![(KEY_R, "Iso R", ""), (KEY_S, "Iso S", SMI_S)];
    assert_eq!(triples(&r), want);
    let doc: Value = serde_json::from_str(&r.to_json()).unwrap();
    assert_eq!(json_triples(&doc), want);
    // Original library metadata remains untouched.
    let m0 = set.lib(0).unwrap().meta(0).unwrap();
    let m1 = set.lib(1).unwrap().meta(0).unwrap();
    assert_eq!(
        (m0.name.as_str(), m0.inchikey.as_str(), m0.smiles.as_str()),
        ("Iso R", KEY_R, "")
    );
    assert_eq!(
        (m1.name.as_str(), m1.inchikey.as_str(), m1.smiles.as_str()),
        ("Iso S", KEY_S, SMI_S)
    );
}

#[test]
fn reordered_hits_keep_their_own_name_key_and_smiles() {
    // Lower-scoring (S) sibling appears first in input library; matchres reorders spectra by score.
    let l0 = open(&[
        sp("Iso S", KEY_S, SMI_S, &IT_SECOND),
        sp("Iso R", KEY_R, SMI_R, &IT_BEST),
    ]);
    let set = LibSet::new(vec![l0]).unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    let want = vec![(KEY_R, "Iso R", SMI_R), (KEY_S, "Iso S", SMI_S)];
    assert_eq!(triples(&r), want);
    assert_eq!(r.compounds[0].name, "Iso R");
    assert_eq!(r.compounds[0].smiles, SMI_R);
    let doc: Value = serde_json::from_str(&r.to_json()).unwrap();
    assert_eq!(json_triples(&doc), want);
}

#[test]
fn name_matched_and_merged_groups_never_borrow_smiles() {
    let l0 = open(&[sp("Alpha", "", "", &IT_BEST)]);
    let l1 = open(&[sp("Beta", KEY_S, SMI_S, &IT_SECOND)]);
    let l2 = open(&[sp("Alpha", KEY_B, SMI_R, &IT_THIRD)]);
    let set = LibSet::new(vec![l0, l1, l2]).unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    assert_eq!(r.compounds[0].name, "Alpha");
    assert_eq!(r.compounds[0].smiles, "");
    let want = vec![
        ("", "Alpha", ""),
        (KEY_S, "Beta", SMI_S),
        (KEY_B, "Alpha", SMI_R),
    ];
    assert_eq!(triples(&r), want);
    let doc: Value = serde_json::from_str(&r.to_json()).unwrap();
    assert_eq!(json_triples(&doc), want);

    // Simple name-matched sibling without InChIKey on representative.
    let nset = LibSet::new(vec![
        open(&[sp("Invented", "", "", &IT_BEST)]),
        open(&[sp("Invented", KEY_S, SMI_S, &IT_SECOND)]),
    ])
    .unwrap();
    let nr = run(&nset);
    assert_eq!(nr.compounds[0].smiles, "");
    assert_eq!(
        triples(&nr),
        vec![("", "Invented", ""), (KEY_S, "Invented", SMI_S)]
    );
}

#[test]
fn schema_accepts_current_and_legacy_documents_without_spectrum_name_or_smiles() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../docs/schemi/libmatch-1.json")).unwrap();
    let item = &schema["properties"]["compounds"]["items"]["properties"]["spectra"]["items"];
    assert_eq!(item["additionalProperties"], Value::Bool(false));
    let req = item["required"].as_array().unwrap();
    // Additive fields stay optional so older libmatch/1 documents keep validating.
    assert!(!req.iter().any(|k| k == "name" || k == "smiles"));
    assert_eq!(item["properties"]["name"]["type"], "string");
    assert_eq!(item["properties"]["smiles"]["type"], "string");

    let set = LibSet::new(vec![open(&[sp("Iso R", KEY_R, SMI_R, &IT_BEST)])]).unwrap();
    let mut doc: Value = serde_json::from_str(&run(&set).to_json()).unwrap();
    let props = item["properties"].as_object().unwrap();
    for s in doc["compounds"][0]["spectra"].as_array_mut().unwrap() {
        let obj = s.as_object_mut().unwrap();
        assert!(obj.keys().all(|k| props.contains_key(k)));
        assert!(req.iter().all(|k| obj.contains_key(k.as_str().unwrap())));
        // Simulate a legacy document omitting the two additive fields.
        obj.remove("name");
        obj.remove("smiles");
        assert!(req.iter().all(|k| obj.contains_key(k.as_str().unwrap())));
    }
}

#[test]
fn unambiguous_achiral_fallback_keeps_per_spectrum_fields_exact() {
    let flat_key = "EEEEEEEEEEEEEE-UHFFFAOYSA-N";
    let set = LibSet::new(vec![
        open(&[sp("Epsilon", "", "", &IT_BEST)]),
        open(&[sp("Epsilon", flat_key, "CC", &IT_SECOND)]),
    ])
    .unwrap();
    let r = run(&set);
    assert_eq!(r.compounds.len(), 1);
    assert_eq!(r.compounds[0].inchikey14, "EEEEEEEEEEEEEE");
    assert_eq!(r.compounds[0].smiles, "CC");
    assert_eq!(
        triples(&r),
        vec![("", "Epsilon", ""), (flat_key, "Epsilon", "CC")]
    );
}

fn scopes(r: &mzlab_lib::matchres::MatchResult) -> Vec<(&'static str, &'static str)> {
    r.compounds
        .iter()
        .flat_map(|c| &c.spectra)
        .map(|s| (s.scope.resolution, s.scope.basis))
        .collect()
}

#[test]
fn the_scope_follows_the_evidence_and_never_the_score() {
    let set = LibSet::new(vec![open(&[
        sp("iso", KEY_R, SMI_R, &IT_BEST),
        sp("iso", KEY_S, SMI_S, &IT_THIRD),
        sp("unkeyed", "", SMI_S, &IT_SECOND),
    ])])
    .unwrap();
    let r = run(&set);
    let scores: Vec<f64> = r.compounds[0].spectra.iter().map(|s| s.score).collect();
    assert!(scores[0] > scores[1], "two scores, one scope: {scores:?}");
    assert_eq!(
        scopes(&r),
        [
            ("connectivity", "exact_ms2"),
            ("connectivity", "exact_ms2"),
            ("candidate", "exact_ms2")
        ]
    );
    let v: Value = serde_json::from_str(&r.to_json()).unwrap();
    let s = &v["compounds"][0]["spectra"][0];
    assert_eq!(s["evidence_scope"]["stereochemistry"], "unconfirmed");
    assert_eq!(s["inchikey"], KEY_R, "the reference keeps its full key");
}

#[test]
fn a_nominal_window_and_a_predicted_spectrum_support_only_a_candidate() {
    let entry = [sp("iso", KEY_R, SMI_R, &IT_BEST)];
    let q = Query::new(200.1, 1, &MZ, &IT_BEST).unwrap();
    let ask = |lib: Library<Vec<u8>>, tol: Tol| {
        let set = LibSet::new(vec![lib]).unwrap();
        let p = MatchParams::new(tol, FragTol::from(0.01), 1);
        scopes(&match_query(&set, &q, &p).unwrap())
    };
    assert_eq!(
        ask(open(&entry), Tol::Da(0.7)),
        [("candidate", "nominal_ms2")]
    );
    assert_eq!(
        ask(open(&entry), Tol::Da(0.002)),
        [("connectivity", "exact_ms2")]
    );
    let o = BuildOpts {
        declared: Declared {
            kind: Some(Kind::InSilico),
            ..Declared::default()
        },
        ..BuildOpts::default()
    };
    let (b, _) = build_in_memory(&entry, o).unwrap();
    assert_eq!(
        ask(Library::open(b, CACHE_BYTES).unwrap(), Tol::Ppm(10.0)),
        [("candidate", "in_silico_ms2")]
    );
}
