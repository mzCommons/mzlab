//! A parent that is already an ion (`[M]+`, no adduct) and the products no molecule can have.

use mzlab_core::elements::{mass, parse_formula, ELECTRON, PROTON_6DP};
use mzlab_feat::chem::graph::analyse_json;
use mzlab_feat::hypo::{generate, HypoParams, Inputs, Registry, Rules, Structure};
use mzlab_feat::parent_formula::smiles_charge;

fn run(smiles: &str, p: &HypoParams) -> Result<Registry, String> {
    let st = Structure::parse(&analyse_json(smiles).unwrap()).unwrap();
    let rules = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");
    let inp = Inputs {
        parent: st.formula.as_deref().unwrap(),
        suspects: None,
        families: &[],
        imported: &[],
        fragments: &st.fragments,
        groups: st.groups.as_deref(),
    };
    let p = st.ion_params(p).map_err(|e| e.key.to_string())?;
    Ok(generate(&Rules::parse(rules).unwrap(), &inp, &p).unwrap())
}

/// Hydrogens of an even-electron molecule: even with the halogens and nitrogens, odd in a cation of one charge.
fn keeps_charge(formula: &str) -> bool {
    let f = parse_formula(formula).unwrap();
    let odd = |e: &str| ["H", "N", "P", "Cl", "Br", "F", "I"].contains(&e);
    f.iter().filter(|x| odd(&x.0)).map(|x| x.1).sum::<u64>() % 2 == 1
}

#[test]
fn a_cation_gets_no_proton() {
    // choline and chlormequat
    for smiles in ["C[N+](C)(C)CCO", "ClCC[N+](C)(C)C"] {
        let r = run(smiles, &HypoParams::default()).unwrap();
        assert!(!r.hyps.is_empty());
        for h in &r.hyps {
            let m = mass(&parse_formula(&h.formula).unwrap());
            let (adduct, mz) = if keeps_charge(&h.formula) {
                ("[M]+", m - ELECTRON)
            } else {
                ("[M+H]+", m + PROTON_6DP)
            };
            assert_eq!(h.adduct, adduct, "{}", h.formula);
            assert!((h.mz - mz).abs() < 2e-6, "{} {}", h.formula, h.mz);
        }
        assert!(r.hyps.iter().any(|h| h.adduct == "[M]+"));
    }
    // hydroxylation of choline: C5H14NO2+
    let r = run("C[N+](C)(C)CCO", &HypoParams::default()).unwrap();
    let h = r.hyps.iter().find(|h| h.formula == "C5H14NO2").unwrap();
    assert!((h.mz - 120.10191).abs() < 1e-4, "{}", h.mz);
}

#[test]
fn an_ion_that_cannot_be_searched_as_asked_is_refused() {
    let key = |s: &str, p: HypoParams| run(s, &p).err();
    let refused = Some("error.hypo.charge".to_string());
    let negative = HypoParams {
        polarity: -1,
        ..HypoParams::default()
    };
    let sodium = HypoParams {
        adduct: Some("[M+Na]+"),
        ..HypoParams::default()
    };
    assert_eq!(key("C[N+](C)(C)CCO", negative.clone()), refused);
    assert_eq!(key("C[N+](C)(C)CCO", sodium), refused);
    // paraquat has two charges
    let paraquat = "C[n+]1ccc(cc1)-c1cc[n+](C)cc1";
    assert_eq!(key(paraquat, HypoParams::default()), refused);
    let acetate = run(
        "CC(=O)[O-]",
        &HypoParams {
            min_mz: 10.0,
            ..negative
        },
    )
    .unwrap();
    assert!(acetate.hyps.iter().any(|h| h.adduct == "[M]-"));
}

#[test]
fn a_formula_no_molecule_can_have_is_not_searched() {
    let p = HypoParams {
        min_mz: 10.0,
        ..HypoParams::default()
    };
    let r = run("CCO", &p).unwrap();
    // the hydration of ethanol
    assert!(r.hyps.iter().all(|h| h.formula != "C2H8O2"));
    assert!(r.hyps.iter().any(|h| h.formula == "C2H6O2"));
    assert!(r.impossible > 0);
    assert!(r
        .to_json()
        .contains(&format!("\"impossible\":{}", r.impossible)));
    // an aromatic parent with one reaction loses nothing, and its registry has no such key
    let one = HypoParams { max_steps: 1, ..p };
    let r = run("c1ccc2ccccc2c1O", &one).unwrap();
    assert_eq!(r.impossible, 0);
    assert!(!r.to_json().contains("impossible"));
}

#[test]
fn the_charge_of_a_smiles_is_read() {
    for (s, z) in [
        ("CCO", 0),
        ("C[N+](C)(C)CCO", 1),
        ("CC(=O)[O-]", -1),
        ("C[N+](=O)[O-]", 0),
        ("[Fe+2]", 2),
        ("[Cu++]", 2),
        ("C[C@@H](N)O", 0),
    ] {
        assert_eq!(smiles_charge(s), z, "{s}");
    }
    let p = mzlab_feat::series_parent::parent(r#"{"smiles":"C[N+](C)(C)CCO","adduct":"[M+H]+"}"#);
    let p = p.unwrap();
    assert_eq!(p.adduct, "[M]+");
    assert!((p.mz - 104.10699).abs() < 1e-4, "{}", p.mz);
}
