//! The in-source fragment of a product (#10105): a lighter ion that follows an accepted product by a usual neutral loss, with a constant ratio in at least
//! `isf_points` files, is not a product of its own. With two shared files only the note `NOTE_ISF_COELUTES` is written and the row stays: two compounds
//! of one pathway rise together. Invented values.

use mzlab_feat::evid::rowproofs::{Signs, NONE};
use mzlab_feat::hypo::{Dir, Hypothesis, SRC_RULE};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_feat::tp::*;

/// Files: blank, t0, then 5, 10, 20, 40 and 80 minutes of treatment.
const MINUTES: [f64; 7] = [f64::NAN, 0.0, 5.0, 10.0, 20.0, 40.0, 80.0];
const PRODUCT_MZ: f64 = 332.0;
const WATER: f64 = 18.010565;
const WIDTH: f64 = 0.1;

const PARENT: [f64; 7] = [0.0, 1e7, 9e6, 7e6, 5e6, 3e6, 1e6];
const PRODUCT: [f64; 7] = [0.0, 0.0, 1e5, 3e5, 6e5, 8e5, 9e5];
/// A product seen in the last two files only.
const LATE: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 8e5, 9e5];

/// The parent, a product and the ion at its mass minus water. `apex` is the apex of the light ion in each file (min).
fn run(light: [f64; 7], apex: [f64; 7]) -> TpBlock {
    run_with(PRODUCT, light, apex)
}

fn run_with(product: [f64; 7], light: [f64; 7], apex: [f64; 7]) -> TpBlock {
    let rows: [(f64, f64, [f64; 7], [f64; 7]); 3] = [
        (300.0, 5.0, PARENT, [5.0; 7]),
        (PRODUCT_MZ, 4.5, product, [4.5; 7]),
        (PRODUCT_MZ - WATER, 4.5, light, apex),
    ];
    let mut t = Aligned::with_capacity(7, rows.len());
    for (mz, rt, a, apex) in rows {
        t.mz.push(mz);
        t.rt.push(rt);
        for (v, x) in a.into_iter().zip(apex) {
            t.area.push(v);
            t.height.push((v / 10.0) as f32);
            t.apex_rt.push(x as f32);
            t.width.push(WIDTH as f32);
            t.state
                .push(if v > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let hyps = [PRODUCT_MZ, PRODUCT_MZ - WATER].map(|mz| Hypothesis {
        id: 1,
        sources: SRC_RULE,
        label: "r".into(),
        formula: String::new(),
        neutral: mz - 1.00727646688,
        mz,
        adduct: "[M+H]+",
        polarity: 1,
        steps: 1,
        level: 3,
        dir: Dir::Free,
        rt_ref: None,
        alternatives: Vec::new(),
        provenance: String::new(),
        smiles: String::new(),
    });
    let signs: Vec<Signs> = vec![[NONE; 10]; 3];
    build(&TpInputs {
        aligned: &t,
        minutes: &MINUTES,
        hyps: &hyps,
        signs: &signs,
        parent: (300.0, 5.0),
        fragments: None,
        infusion: None,
        params: &TpParams::default(),
        rules: None,
    })
    .unwrap()
    .expect("the parent is in the table")
}

/// The light ion with `share` of the product `of`, file by file.
fn light(of: [f64; 7], share: [f64; 7]) -> [f64; 7] {
    let mut v = [0.0; 7];
    for k in 0..7 {
        v[k] = of[k] * share[k];
    }
    v
}

const SHARE: [f64; 7] = [0.1; 7];
const SAME_APEX: [f64; 7] = [4.5; 7];

fn late(share: [f64; 7], apex: [f64; 7]) -> TpBlock {
    run_with(LATE, light(LATE, share), apex)
}

#[test]
fn a_water_loss_ion_that_follows_a_product_in_two_files_stays_with_a_note() {
    let b = late(SHARE, SAME_APEX);
    assert_eq!(b.status[1], ST_TP);
    assert_eq!(
        b.status[2], ST_TP,
        "two files are too few to take the row out"
    );
    assert_eq!(b.notes[2] & NOTE_ISF_COELUTES, NOTE_ISF_COELUTES);
    assert_eq!(b.notes[2] & NOTE_ISF_OF_PRODUCT, 0);
}

#[test]
fn the_same_pair_with_another_apex_has_no_note() {
    // a quarter of the peak is the limit: in the last file the light ion apexes half a peak width away
    let mut apex = SAME_APEX;
    apex[6] = 4.5 + WIDTH * 0.5;
    let b = late(SHARE, apex);
    assert_eq!(b.status[1], ST_TP);
    assert_eq!(b.notes[2] & NOTE_ISF_COELUTES, 0);
}

#[test]
fn a_ratio_that_changes_between_the_two_files_keeps_the_row() {
    let b = late([0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.4], SAME_APEX);
    assert_eq!(b.notes[2] & NOTE_ISF_COELUTES, 0);
}

#[test]
fn one_shared_file_is_not_enough() {
    let b = late([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1], SAME_APEX);
    assert_eq!(b.notes[2] & NOTE_ISF_COELUTES, 0);
}

#[test]
fn a_light_ion_missing_where_the_product_stays_is_another_compound() {
    // the product is in five files and the light ion, at a constant share, in the last two only
    let b = run(
        light(PRODUCT, [0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.1]),
        SAME_APEX,
    );
    assert_eq!(b.status[1], ST_TP);
    assert_eq!(b.notes[2] & NOTE_ISF_COELUTES, 0);
}

#[test]
fn three_shared_files_with_a_constant_ratio_keep_the_old_rule_whatever_the_apex() {
    let mut apex = SAME_APEX;
    apex[6] = 4.5 + WIDTH * 0.5;
    let b = run(light(PRODUCT, [0.0, 0.0, 0.0, 0.1, 0.1, 0.1, 0.1]), apex);
    assert_eq!(b.status[2], ST_ISF);
}
