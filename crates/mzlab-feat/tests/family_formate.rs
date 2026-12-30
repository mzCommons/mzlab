//! A formate adduct loses formic acid in its MS2 and shows `[M-H]-`: the pair is not a parent and its fragment for that alone (#9518). Invented ions.

use mzlab_feat::family::evidence::{Ratio, Spec};
use mzlab_feat::family::{build_families, FamParams, Spectra};
use mzlab_feat::table::{FileFeatures, FLAG_GOOD, ROLE_M, ROLE_UNDETERMINED};

/// `[M-H]-` and `[M+HCOO]-` that elute together, the MS2 of the adduct holding the deprotonated ion and little else in common.
fn roles(deprotonated: f32, adduct: f32) -> Vec<u8> {
    let mz = vec![243.1, 243.1 + 46.00548];
    let f = FileFeatures {
        dt: 0.02,
        rt: vec![1.0; 2],
        apex: vec![50; 2],
        fwhm: vec![0.1; 2],
        height: vec![deprotonated, adduct],
        iso_group: vec![0; 2],
        flags: vec![FLAG_GOOD; 2],
        mz,
        ..Default::default()
    };
    let p = FamParams::default();
    let spec = |mz: &[f64]| p.rules.strongest(mz, &vec![1000.0; mz.len()]).unwrap();
    let parts: Vec<(usize, Spec)> = vec![
        (0, spec(&[87.01, 111.02, 155.05])),
        (1, spec(&[45.0, 243.1])),
    ];
    let spectra = Spectra::from_parts(2, parts);
    let fam = build_families(
        &f,
        &[(0, 1, 0.99)],
        &spectra,
        |_, _| Ratio::Unavailable,
        -1,
        &p,
    )
    .unwrap();
    fam.role
}

#[test]
fn the_stronger_deprotonated_ion_stays_the_molecule() {
    assert_eq!(roles(1e5, 4e4), [ROLE_M, ROLE_UNDETERMINED]);
}

#[test]
fn a_much_weaker_deprotonated_ion_is_left_open_not_called_a_fragment() {
    assert_eq!(roles(1e4, 9e4), [ROLE_UNDETERMINED, ROLE_M]);
}
