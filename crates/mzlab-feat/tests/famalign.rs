//! Alignment "per family" on a synthetic series built here (invented ions with an RT drift per file, adducts, isotopologues, in-source fragments,
//! a fragment shared by two compounds, a family whose base ion is missing in some files): the families end in one row, the shared fragment does not
//! join two compounds, the table has the same bytes in two runs and matches the frozen answer in `tests/golden/feat/famalign_sintetico.json`
//! (rewrite it with `MZLAB_UPDATE_GOLDEN=1`).

#[path = "shared/lcg.rs"]
mod lcg;

use lcg::Lcg;
use std::path::Path;

use mzlab_feat::align::{align, AlignParams};
use mzlab_feat::famalign::{align_families, FamAlignParams};
use mzlab_feat::table::{
    Aligned, FileFeatures, CELL_ABSENT, CELL_DETECTED, FLAG_GOOD, ROLE_ADDUCT, ROLE_DIMER,
    ROLE_ISF, ROLE_ISOTOPE, ROLE_M,
};
use sha2::{Digest, Sha256};

const FILES: usize = 6;
const COMPOUNDS: usize = 120;

/// An ion of a file before sorting: (m/z, RT, area, role, family key, charge).
type Ion = (f64, f32, f64, u8, usize, i8);

/// Ions of compound `c` in file `k`: base, isotopologue, Na adduct and a fragment (all with the RT of the compound plus the drift of the file).
fn compound(c: usize, k: usize, rng: &mut Lcg, mz0: f64, rt0: f64, out: &mut Vec<Ion>) {
    let rt = (rt0 + 0.04 * k as f64 + rng.next() * 0.01) as f32;
    let a = 1e7 * (0.5 + rng.next());
    let jitter = |m: f64, r: &mut Lcg| m * (1.0 + (r.next() - 0.5) * 2e-6);
    let base_missing = c.is_multiple_of(10) && k % 2 == 1;
    if !base_missing {
        out.push((jitter(mz0, rng), rt, a, ROLE_M, c, 1));
        out.push((jitter(mz0 + 1.003355, rng), rt, a * 0.2, ROLE_ISOTOPE, c, 1));
    }
    let na_role = if base_missing { ROLE_M } else { ROLE_ADDUCT };
    out.push((jitter(mz0 + 21.98194, rng), rt, a * 0.3, na_role, c, 1));
    if c.is_multiple_of(3) && !base_missing {
        out.push((jitter(mz0 - 18.0106, rng), rt, a * 0.1, ROLE_ISF, c, 1));
    }
}

/// Builds the table of file `k`: ions sorted by m/z, `family_id` = row of the root + 1.
fn file(k: usize, seed: u64) -> FileFeatures {
    let mut rng = Lcg(seed + k as u64 * 977);
    let mut ions: Vec<Ion> = Vec::new();
    for c in 0..COMPOUNDS {
        let mut r0 = Lcg(1000 + c as u64);
        let (mz0, rt0) = (200.0 + r0.next() * 400.0, 1.0 + r0.next() * 18.0);
        if rng.next() < 0.9 || c.is_multiple_of(10) {
            compound(c, k, &mut rng, mz0, rt0, &mut ions);
        }
    }
    // a fragment of two compounds (same m/z, same RT) that each file assigns to the heavier one of its own family
    for (c, shift) in [(0usize, 0.0f32), (1, 0.0)] {
        let rt = 7.0 + 0.04 * k as f32 + shift;
        ions.push((150.12345, rt, 1e6, ROLE_ISF, 1000 + c, 1));
    }
    for z in 0..2 {
        let mz0 = 400.0 + z as f64 * 50.0;
        ions.push((mz0, 7.0 + 0.04 * k as f32, 5e6, ROLE_M, 1000 + z, 1));
    }
    ions.sort_by(|a, b| a.0.total_cmp(&b.0));
    let root_of = |key: usize| ions.iter().position(|i| i.4 == key && i.3 == ROLE_M);
    let mut f = FileFeatures::default();
    for (i, ion) in ions.iter().enumerate() {
        f.mz.push(ion.0);
        f.rt.push(ion.1);
        f.left.push(ion.1 - 0.05);
        f.right.push(ion.1 + 0.05);
        f.area.push(ion.2);
        f.height.push((ion.2 / 40.0) as f32);
        f.flags.push(FLAG_GOOD);
        f.role.push(ion.3);
        f.charge.push(ion.5);
        let root = if ion.3 == ROLE_M {
            Some(i)
        } else {
            root_of(ion.4)
        };
        f.family_id.push(root.map_or(0, |r| r as u32 + 1));
    }
    f
}

fn series() -> Vec<FileFeatures> {
    (0..FILES).map(|k| file(k, 42)).collect()
}

fn sha(al: &Aligned) -> String {
    Sha256::digest(al.to_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn row_of(al: &Aligned, mz: f64) -> Vec<usize> {
    al.rows_near(mz, 5.0)
}

#[test]
fn families_end_in_one_row() {
    let files = series();
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let fam = align_families(&refs, &FamAlignParams::default()).unwrap();
    let ion = align(&refs, &AlignParams::default()).unwrap();
    assert!(
        fam.len() * 100 <= ion.len() * 60,
        "{} rows against {} ions",
        fam.len(),
        ion.len()
    );
    let (mut together, mut total) = (0, 0);
    for c in (0..COMPOUNDS).filter(|c| !c.is_multiple_of(10)) {
        let mut r0 = Lcg(1000 + c as u64);
        let mz0 = 200.0 + r0.next() * 400.0;
        let base = row_of(&fam, mz0);
        for d in [1.003355, 21.98194] {
            let other = row_of(&fam, mz0 + d);
            if base.is_empty() || other.is_empty() {
                continue;
            }
            total += 1;
            together += base.iter().any(|b| other.contains(b)) as usize;
        }
    }
    assert!(
        total > 150 && together * 100 >= total * 98,
        "{together} of {total}"
    );
}

#[test]
fn shared_fragment_does_not_join_two_compounds() {
    let files = series();
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let fam = align_families(&refs, &FamAlignParams::default()).unwrap();
    let a = row_of(&fam, 400.0);
    let b = row_of(&fam, 450.0);
    assert!(!a.is_empty() && !b.is_empty());
    assert!(
        a.iter().all(|r| !b.contains(r)),
        "the two bases share a row"
    );
}

#[test]
fn states_follow_the_peaks_and_two_runs_agree() {
    let files = series();
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let fam = align_families(&refs, &FamAlignParams::default()).unwrap();
    for r in 0..fam.len() {
        for k in 0..FILES {
            let c = fam.cell(r, k);
            let present = !fam.apex_rt[c].is_nan();
            assert_eq!(
                fam.state[c],
                if present { CELL_DETECTED } else { CELL_ABSENT }
            );
            assert!(present || fam.area[c] == 0.0);
        }
        assert!(!fam.members(r).is_empty());
    }
    let again = align_families(&refs, &FamAlignParams::default()).unwrap();
    assert_eq!(fam.to_bytes(), again.to_bytes());
}

#[test]
fn matches_the_frozen_answer() {
    let files = series();
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let fam = align_families(&refs, &FamAlignParams::default()).unwrap();
    let now =
        serde_json::json!({"rows": fam.len(), "members": fam.member_mz.len(), "sha256": sha(&fam)});
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/feat/famalign_sintetico.json");
    if std::env::var_os("MZLAB_UPDATE_GOLDEN")
        .or_else(|| std::env::var_os("MZLAB_GOLDEN_WRITE"))
        .is_some()
    {
        std::fs::write(&p, serde_json::to_string_pretty(&now).unwrap() + "\n").unwrap();
    }
    let want: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!(now, want);
}

/// Two files. In both, an ion at 401.17 and the same ion inside the family of another one: in the first it stands on its own (`alone`), in the second it is
/// covered by the 37Cl of an ion 2 Da below.
fn covered(alone: u8) -> [FileFeatures; 2] {
    let file = |ions: &[(f64, u8, u32)]| {
        let mut f = FileFeatures::default();
        for &(mz, role, family) in ions {
            f.mz.push(mz);
            f.rt.push(5.0);
            f.left.push(4.95);
            f.right.push(5.05);
            f.area.push(1e7);
            f.height.push(1e6);
            f.flags.push(FLAG_GOOD);
            f.role.push(role);
            f.charge.push(1);
            f.family_id.push(family);
        }
        f
    };
    [
        file(&[
            (401.1705, alone, if alone == ROLE_M { 1 } else { 2 }),
            (431.181, ROLE_M, 2),
        ]),
        file(&[
            (399.1735, ROLE_M, 1),
            (401.1705, ROLE_ISOTOPE, 1),
            (431.181, ROLE_M, 3),
        ]),
    ]
}

#[test]
fn an_ion_that_stands_alone_in_as_many_files_is_no_isotope() {
    for alone in [ROLE_M, ROLE_ISF] {
        let [a, b] = covered(alone);
        let role = |files: &[&FileFeatures]| {
            let t = align_families(files, &FamAlignParams::default()).unwrap();
            let k = t
                .member_mz
                .iter()
                .position(|m| (m - 401.1705).abs() < 1e-3)
                .unwrap();
            t.member_role[k]
        };
        assert_eq!(role(&[&a, &b]), alone);
        assert_eq!(
            role(&[&b, &a]),
            alone,
            "the order of the files does not count"
        );
        assert_eq!(
            role(&[&a, &b, &b]),
            ROLE_ISOTOPE,
            "an isotope in most files"
        );
    }
}

/// A file with an ion and a second one that it reads as `role` of the first; each is (m/z, area).
fn pair(ions: [(f64, f64); 2], role: u8) -> FileFeatures {
    let mut f = FileFeatures::default();
    for ((mz, area), role) in ions.into_iter().zip([ROLE_M, role]) {
        f.mz.push(mz);
        f.rt.push(5.0);
        f.left.push(4.95);
        f.right.push(5.05);
        f.area.push(area);
        f.height.push((area / 10.0) as f32);
        f.flags.push(FLAG_GOOD);
        f.role.push(role);
        f.charge.push(0);
        f.family_id.push(1);
    }
    f
}

#[test]
fn a_strong_peak_keeps_its_row_unless_it_is_an_isotopologue_or_a_proved_fragment() {
    let row = |f: FileFeatures| {
        let al = align_families(&[&f], &FamAlignParams::default()).unwrap();
        assert_eq!(al.len(), 1);
        al.mz[0]
    };
    // a strong peak read from its mass step as a dimer or an adduct of a weak ion keeps its place in the table
    for (role, mz) in [(ROLE_DIMER, 300.992_724), (ROLE_ADDUCT, 193.027)] {
        assert_eq!(row(pair([(151.0, 1e5), (mz, 1e7)], role)), mz);
        assert_eq!(row(pair([(151.0, 1e7), (mz, 1e5)], role)), 151.0);
    }
    // a fragment that the MS2 proves may be stronger than its molecular ion, which names the row
    assert_eq!(row(pair([(151.0, 1e5), (132.99, 1e7)], ROLE_ISF)), 151.0);
    // in a large molecule an isotopologue is taller than the monoisotopic ion, which still names the row
    assert_eq!(
        row(pair([(2000.0, 1e6), (2001.003355, 1.5e6)], ROLE_ISOTOPE)),
        2000.0
    );
}

/// Five files of two ions: in the first they elute together and the second reads as an adduct of the first, in the others they are 0.1 min apart.
#[test]
fn two_compounds_that_cross_in_one_file_stay_two_rows() {
    let file = |apart: f32| {
        let mut f = FileFeatures::default();
        let second = if apart == 0.0 {
            (ROLE_ADDUCT, 1)
        } else {
            (ROLE_M, 2)
        };
        for (mz, rt, (role, family)) in [(300.1, 5.0, (ROLE_M, 1)), (322.08, 5.0 + apart, second)] {
            f.mz.push(mz);
            f.rt.push(rt);
            f.left.push(rt - 0.05);
            f.right.push(rt + 0.05);
            f.area.push(1e7);
            f.height.push(1e6);
            f.flags.push(FLAG_GOOD);
            f.role.push(role);
            f.charge.push(1);
            f.family_id.push(family);
        }
        f
    };
    let rows = |files: &[FileFeatures]| {
        let refs: Vec<&FileFeatures> = files.iter().collect();
        align_families(&refs, &FamAlignParams::default())
            .unwrap()
            .len()
    };
    let mut files = vec![file(0.0)];
    files.extend((0..4).map(|_| file(0.1)));
    assert_eq!(rows(&files), 2);
    assert_eq!(rows(&[file(0.0), file(0.0), file(0.0)]), 1);
}

#[test]
fn a_low_wide_trace_does_not_take_the_row_from_a_tall_sharp_peak() {
    // same group: the second ion has 20 % more area on a hump 16 times lower
    let mut f = pair([(151.0, 1e7), (300.992_724, 1.2e7)], ROLE_ADDUCT);
    f.height = vec![1e6, 6e4];
    let al = align_families(&[&f], &FamAlignParams::default()).unwrap();
    assert_eq!(al.len(), 1);
    assert_eq!(al.mz[0], 151.0);
}
