//! Formulae against the known molecules of one lipid of each class.
use super::{formula, m0_share};

fn atoms(label: &str) -> [u32; 5] {
    formula(label).unwrap().map(|a| a.1)
}

#[test]
fn a_sum_composition_gives_the_molecule() {
    // C, H, N, O, P
    for (label, want) in [
        ("FA 18:1", [18, 34, 0, 2, 0]),
        ("PC 34:1", [42, 82, 1, 8, 1]),
        ("PE 34:1", [39, 76, 1, 8, 1]),
        ("PA 34:1", [37, 71, 0, 8, 1]),
        ("PS 34:1", [40, 76, 1, 10, 1]),
        ("PG 34:1", [40, 77, 0, 10, 1]),
        ("PI 34:1", [43, 81, 0, 13, 1]),
        ("LPC 18:1", [26, 52, 1, 7, 1]),
        ("LPE 18:1", [23, 46, 1, 7, 1]),
        ("LPA 18:1", [21, 41, 0, 7, 1]),
        ("MG 18:1", [21, 40, 0, 4, 0]),
        ("DG 34:1", [37, 70, 0, 5, 0]),
        ("TG 52:2", [55, 102, 0, 6, 0]),
        ("CE 18:2", [45, 76, 0, 2, 0]),
        ("CAR 16:0", [23, 45, 1, 4, 0]),
        ("Cer 34:1;O2", [34, 67, 1, 3, 0]),
        ("HexCer 34:1;O2", [40, 77, 1, 8, 0]),
        ("SM 34:1;O2", [39, 79, 2, 6, 1]),
        ("PC O-34:1", [42, 84, 1, 7, 1]),
        ("PE P-34:1", [39, 76, 1, 7, 1]),
    ] {
        assert_eq!(atoms(label), want, "{label}");
    }
}

#[test]
fn a_larger_lipid_has_a_smaller_monoisotopic_share() {
    let (small, large) = (m0_share("LPC 16:0").unwrap(), m0_share("TG 54:3").unwrap());
    assert!(0.7 < small && small < 0.8, "{small}");
    assert!(0.5 < large && large < 0.6, "{large}");
    assert!(m0_share("Mystery 7").is_none() && m0_share("PC").is_none());
}
