use super::{tabella_regole, Activation, DirectFragment};

fn hints(
    parent: &str,
    fragment: &str,
    adduct: &str,
    z: i8,
    activation: Activation,
) -> Vec<&'static str> {
    let ion = DirectFragment {
        precursor: parent,
        product: fragment,
        adduct,
        product_charge: z,
        activation,
    };
    tabella_regole()
        .loss_hints(&ion)
        .into_iter()
        .map(|r| r.id.as_str())
        .collect()
}

#[test]
fn adduct_loss_is_distinct_from_competing_structural_explanations() {
    let ammonia = |a| hints("C3H10NO", "C3H7O", a, 1, Activation::Beam);
    assert_eq!(ammonia("[M+H]+"), ["loss_nh3_amide", "loss_nh3_amine"]);
    assert_eq!(ammonia("[M+NH4]+"), ["loss_nh3_ammonium_adduct"]);
    assert!(ammonia("[M-H]-").is_empty());
    assert!(ammonia("unknown").is_empty());
}

#[test]
fn common_losses_retain_alternatives_and_require_balanced_formulas() {
    assert_eq!(
        hints("C3H7O3", "C3H5O2", "[M+H]+", 1, Activation::CidTrap),
        ["loss_h2o_acid_pos", "loss_h2o_alcohol"]
    );
    assert_eq!(
        hints("C4H5O3", "C3H5O", "[M-H]-", -1, Activation::Beam),
        ["loss_co2_carboxylate", "loss_co2_ring_neg"]
    );
    for product in ["18", "C3H5O2N", "C3H5O4", "C3H7O3", ""] {
        assert!(hints("C3H7O3", product, "[M+H]+", 1, Activation::Beam).is_empty());
    }
}

#[test]
fn trap_only_evidence_does_not_transfer_to_beam_cid() {
    let ring = |activation| hints("C7H5O4", "C4H5O2", "[M-H]-", -1, activation);
    assert!(ring(Activation::CidTrap).contains(&"loss_c3o2_ring_neg"));
    assert!(ring(Activation::Beam).is_empty());
}
