//! Short coeluting series with ambiguous and confirmed relations (#9603).
use super::super::rel::Reading;
use super::*;

fn roles(npts: [u16; 2], kind: EdgeKind, reading: RKind) -> Vec<u8> {
    let f = FileFeatures {
        mz: vec![0.0; 2],
        npts: npts.to_vec(),
        height: vec![100.0, 10.0],
        flags: vec![FLAG_GOOD; 2],
        iso_group: vec![0; 2],
        ..Default::default()
    };
    let arc = Arc {
        lo: 0,
        up: 1,
        r: 1.0,
        kind,
        readings: vec![Reading {
            kind: reading,
            name: "synthetic".into(),
            step: 0.0,
            ppm: 0.0,
        }],
        proofs: vec![],
    };
    assign(&f, &[arc], 2.0, true).unwrap().role
}

#[test]
fn short_coelution_needs_a_definitive_relation() {
    for pair in [[3, 5], [5, 8], [8, 5]] {
        assert_eq!(
            roles(pair, EdgeKind::Undetermined, RKind::Adduct),
            [ROLE_M, ROLE_M]
        );
        assert_eq!(
            roles(pair, EdgeKind::Adduct, RKind::Adduct),
            [ROLE_M, ROLE_ADDUCT]
        );
        assert_eq!(roles(pair, EdgeKind::Isf, RKind::Loss), [ROLE_ISF, ROLE_M]);
    }
    assert_eq!(
        roles([6, 6], EdgeKind::Undetermined, RKind::Adduct),
        [ROLE_M, ROLE_UNDETERMINED]
    );
}

/// Roles of a pair read as monomer and dimer only, with the height and charge of the lighter and the height of the heavier ion.
fn dimer_roles(height: [f32; 2], charge: i8) -> Vec<u8> {
    let f = FileFeatures {
        mz: vec![151.0, 300.992_724],
        npts: vec![20, 20],
        height: height.to_vec(),
        charge: vec![charge, 1],
        flags: vec![FLAG_GOOD; 2],
        iso_group: vec![0; 2],
        ..Default::default()
    };
    let arc = Arc {
        lo: 0,
        up: 1,
        r: 1.0,
        kind: EdgeKind::Adduct,
        readings: vec![Reading {
            kind: RKind::Dimer,
            name: "[2M+H]+".into(),
            step: 0.0,
            ppm: 0.0,
        }],
        proofs: vec![],
    };
    assign(&f, &[arc], 2.0, true).unwrap().role
}

#[test]
fn a_dimer_is_not_read_where_the_lighter_ion_can_be_the_doubly_charged_one() {
    assert_eq!(dimer_roles([100.0, 10.0], 1), [ROLE_M, ROLE_DIMER]);
    assert_eq!(dimer_roles([100.0, 100.0], 0), [ROLE_M, ROLE_DIMER]);
    // the heavier ion is the stronger: the lighter one is its [M+2H]2+, not its monomer
    assert_eq!(dimer_roles([10.0, 250.0], 0), [ROLE_M, ROLE_M]);
    assert_eq!(dimer_roles([100.0, 10.0], 2), [ROLE_M, ROLE_M]);
}
