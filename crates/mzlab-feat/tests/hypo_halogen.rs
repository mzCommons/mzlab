//! The formula filter of `tp.generate` keeps the products of the dehalogenation rules (#9324): Cl and Br are counted as in the parent.

use std::path::Path;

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
