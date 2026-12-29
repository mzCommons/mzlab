//! The formula filter of `tp.generate` keeps the products of the dehalogenation rules (#9324): Cl and Br are counted as in the parent.

use std::path::Path;

use mzlab_core::composition::isotope_ratios;
use mzlab_core::elements;
use mzlab_feat::hypo::*;

#[test]
fn the_formula_filter_keeps_the_products_that_lost_a_halogen() {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../TP_Mine/data/regole_tp_3.json"),
    )
    .unwrap();
    let on = |profile: &str, parent: &'static str, m2_ref: Option<f64>| {
        let rules = Rules::parse_profile(&bytes, Some(profile)).unwrap();
        let inp = Inputs {
            parent,
            suspects: None,
            families: &[],
            imported: &[],
            fragments: &[],
            groups: None,
        };
        let p = HypoParams {
            formula_filter: true,
            max_steps: 2,
            m2_ref,
            ..HypoParams::default()
        };
        generate(&rules, &inp, &p).unwrap()
    };
    let kept = |profile: &str, parent: &'static str, products: &[&str]| {
        let r = on(profile, parent, None);
        for f in products {
            assert!(r.hyps.iter().any(|h| h.formula == *f), "{parent}: {f}");
        }
        assert_eq!(r.filter.as_ref().unwrap().m2_off, 0, "{parent}");
    };
    // one Cl, two Cl and one Br: replaced by H or OH, once and twice
    for (parent, products) in [
        ("C12H18ClNO", &["C12H19NO", "C12H19NO2"][..]),
        (
            "C14H11Cl2NO2",
            &["C14H12ClNO2", "C14H12ClNO3", "C14H13NO2", "C14H13NO4"],
        ),
        ("C10H12BrNO", &["C10H13NO", "C10H13NO2"]),
    ] {
        kept("photocatalysis", parent, products);
    }
    // one and two HCl lost by a parent with three Cl
    kept(
        "nitrate_photolysis",
        "C14H13Cl3N2O",
        &["C14H12Cl2N2O", "C14H11ClN2O"],
    );
    // another element that moves the ratio still counts: a reference no formula of this parent has leaves nothing
    assert_eq!(on("photocatalysis", "C12H18ClNO", Some(0.9)).len(), 0);
}

/// #9297: a product that lost HCl keeps the isotope pattern of the chlorines it has left. The filter takes the product's own M+2/M, so it keeps these formulas
/// and, with a reference no formula of the parent has, still drops them.
#[test]
fn the_formula_filter_keeps_the_products_that_lost_hcl_by_their_own_chlorine_count() {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../TP_Mine/data/regole_tp_3.json"),
    )
    .unwrap();
    let rules = Rules::parse_profile(&bytes, Some("nitrate_photolysis")).unwrap();
    let on = |m2_ref: Option<f64>| {
        let inp = Inputs {
            parent: "C7H13Cl3",
            suspects: None,
            families: &[],
            imported: &[],
            fragments: &[],
            groups: None,
        };
        let p = HypoParams {
            formula_filter: true,
            max_steps: 2,
            m2_ref,
            ..HypoParams::default()
        };
        generate(&rules, &inp, &p).unwrap()
    };
    let r = on(None);
    // one HCl and two HCl lost: two and one chlorine left
    for f in ["C7H12Cl2", "C7H11Cl"] {
        assert!(r.hyps.iter().any(|h| h.formula == f), "{f}");
    }
    assert_eq!(r.filter.as_ref().unwrap().m2_off, 0);
    // the patterns are those of the chlorines left, not of the parent's three
    let m2 = |formula: &str| {
        let f = elements::parse_formula(formula).unwrap();
        let v: Vec<(String, i64)> = f.into_iter().map(|(e, n)| (e, n as i64)).collect();
        isotope_ratios(&v).1
    };
    assert!((m2("C7H13Cl3") - 0.98).abs() < 0.08, "{}", m2("C7H13Cl3"));
    assert!((m2("C7H12Cl2") - 0.65).abs() < 0.08, "{}", m2("C7H12Cl2"));
    assert!((m2("C7H11Cl") - 0.33).abs() < 0.08, "{}", m2("C7H11Cl"));
    // a reference no formula of this parent has leaves nothing
    assert_eq!(on(Some(0.05)).len(), 0);
}
