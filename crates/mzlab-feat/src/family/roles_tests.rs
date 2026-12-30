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
