//! Which ion a family is named after when the MS2 of a weak, heavier peak holds the molecular ion: an aggregate, an adduct that no table lists
//! or the 13C peak never takes the molecule under itself; a true loss from a weak molecular ion still does. Then the same across files.
//! Every m/z here is invented.

use mzlab_feat::famalign::{align_families, FamAlignParams};
use mzlab_feat::family::evidence::{Ratio, Spec};
use mzlab_feat::family::{build_families, FamParams, Families, Spectra};
use mzlab_feat::table::*;

const M: f64 = 351.0412;
const CO2: f64 = 43.98983;
const C13: f64 = 1.003355;

/// A file with co-eluting peaks `(m/z, height)`, ascending; `ms2` lists, per row, the rows its MS2 holds.
fn file(peaks: &[(f64, f32)], ms2: &[(usize, &[usize])]) -> (FileFeatures, Families) {
    let n = peaks.len();
    let mut f = FileFeatures {
        mz: peaks.iter().map(|p| p.0).collect(),
        height: peaks.iter().map(|p| p.1).collect(),
        area: peaks.iter().map(|p| f64::from(p.1) * 6.0).collect(),
        rt: vec![5.0; n],
        left: vec![4.9; n],
        right: vec![5.1; n],
        flags: vec![FLAG_GOOD; n],
        iso_group: vec![0; n],
        charge: vec![1; n],
        ..Default::default()
    };
    let spec = |rows: &[usize]| Spec {
        mz: rows.iter().map(|&r| peaks[r].0).collect(),
        it: vec![100.0; rows.len()],
        wide: false,
    };
    let parts = ms2.iter().map(|&(row, held)| (row, spec(held))).collect();
    let mut pairs: Vec<(u32, u32, f32)> = ms2
        .iter()
        .flat_map(|&(up, held)| held.iter().map(move |&lo| (lo as u32, up as u32, 0.99)))
        .collect();
    pairs.sort_by_key(|p| (p.1, p.0));
    let fam = build_families(
        &f,
        &pairs,
        &Spectra::from_parts(n, parts),
        |_, _| Ratio::Unavailable,
        -1,
        &FamParams::default(),
    )
    .unwrap();
    fam.apply(&mut f);
    (f, fam)
}

#[test]
fn an_aggregate_goes_under_the_ion_it_is_made_of() {
    let aggregate = 3.0 * M + 19.9674;
    let (f, _) = file(&[(M, 3e8), (aggregate, 1e7)], &[(1, &[0])]);
    assert_eq!(f.role, [ROLE_M, ROLE_UNDETERMINED]);
    assert_eq!(f.family_id, [1, 1], "one family, named after the molecule");
}

#[test]
fn the_13c_peak_is_no_parent() {
    let (f, fam) = file(&[(M, 3e8), (M + C13, 1e7)], &[(1, &[0])]);
    assert_eq!(f.role[0], ROLE_M);
    assert!(fam.arcs.iter().all(|a| a.lo != 0), "{:?}", fam.arcs);
}

#[test]
fn a_strong_fragment_stays_under_its_weak_molecular_ion() {
    // the CO2 loss is in the tables: the fragment may be far stronger than the molecule
    let (f, _) = file(&[(M - CO2, 3e8), (M, 1e7)], &[(1, &[0])]);
    assert_eq!(f.role, [ROLE_ISF, ROLE_M]);
    // an unlisted loss counts too while the parent is not much weaker
    let (f, _) = file(&[(M - 99.9361, 1e7), (M, 8e6)], &[(1, &[0])]);
    assert_eq!(f.role, [ROLE_ISF, ROLE_M]);
}

#[test]
fn a_molecule_with_a_stronger_true_fragment_does_not_go_under_a_minor_one() {
    // CO2 loss base peak, plus an unlisted fragment 3 times the molecule: the molecule stays the root
    let (f, _) = file(
        &[(M - 99.9361, 3e7), (M - CO2, 3e8), (M, 1e7)],
        &[(2, &[0, 1])],
    );
    assert_eq!(f.role[2], ROLE_M);
    assert_eq!(f.role[1], ROLE_ISF);
}

#[test]
fn a_weak_molecular_ion_with_a_stronger_adduct_keeps_an_unlisted_base_peak_fragment() {
    let sodium = 21.98194;
    let (mut peaks, frag) = (vec![(M - 108.0786, 3e8), (M, 1e7)], (1, &[0usize][..]));
    let (f, _) = file(&peaks, &[frag]);
    assert_eq!(
        f.role[1], ROLE_UNDETERMINED,
        "nothing says it is a molecule"
    );
    peaks.push((M + sodium, 4e7));
    let (f, _) = file(&peaks, &[frag, (2, &[1])]);
    assert_eq!(f.role[..2], [ROLE_ISF, ROLE_M]);
}

#[test]
fn a_standard_labelled_on_the_acid_carbon_keeps_its_own_fragment() {
    // unlabelled impurity M, labelled standard M + 13C; both give the same fragment, by loss of CO2 and of 13CO2
    let (f, _) = file(
        &[(M - CO2, 3e8), (M, 2e6), (M + C13, 7e7)],
        &[(1, &[0]), (2, &[0])],
    );
    assert_eq!(f.role[0], ROLE_ISF);
    assert_eq!(f.family_id[0], 3, "the fragment follows the standard");
}

#[test]
fn across_files_the_proved_parent_names_the_row() {
    // the molecule is seen with its MS2 in two files of four; in the others only the strong fragment is there and votes for itself
    let both = || file(&[(M - CO2, 3e8), (M, 5e7)], &[(1, &[0])]).0;
    let alone = || file(&[(M - CO2, 2e5)], &[]).0;
    let files = [both(), alone(), both(), alone()];
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let t = align_families(&refs, &FamAlignParams::default()).unwrap();
    assert_eq!(t.len(), 1);
    assert!((t.mz[0] - M).abs() < 1e-3, "the row is {}", t.mz[0]);
    assert_eq!(t.member_mz.len(), 2, "the fragment stays a member");
}

#[test]
fn a_parent_seen_in_few_files_leaves_the_row_to_the_fragment() {
    let both = || file(&[(M - CO2, 3e8), (M, 5e7)], &[(1, &[0])]).0;
    let alone = || file(&[(M - CO2, 3e8)], &[]).0;
    let files = [both(), alone(), alone(), alone()];
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let t = align_families(&refs, &FamAlignParams::default()).unwrap();
    assert_eq!(t.len(), 1);
    assert!((t.mz[0] - (M - CO2)).abs() < 1e-3, "the row is {}", t.mz[0]);
}
