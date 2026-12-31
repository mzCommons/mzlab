//! The in-source fragment of a product (#10105): a lighter ion that follows an accepted product by a usual neutral loss is not a product of its own.
//! Invented values. The rule holds with two shared files only when the apex of the two rows is the same peak in each of them.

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

/// The parent, a product and the ion at its mass minus water. `apex` is the apex of the light ion in each file (min).
fn run(light: [f64; 7], apex: [f64; 7]) -> TpBlock {
    let rows: [(f64, f64, [f64; 7], [f64; 7]); 3] = [
        (300.0, 5.0, PARENT, [5.0; 7]),
        (PRODUCT_MZ, 4.5, PRODUCT, [4.5; 7]),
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

/// The light ion with `share` of the product in the given files.
fn light(share: [f64; 7]) -> [f64; 7] {
    let mut v = [0.0; 7];
    for k in 0..7 {
        v[k] = PRODUCT[k] * share[k];
    }
    v
}

const TWO_FILES: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.1];
const SAME_APEX: [f64; 7] = [4.5; 7];

#[test]
fn a_water_loss_ion_that_follows_a_product_in_two_files_is_its_fragment() {
    let b = run(light(TWO_FILES), SAME_APEX);
    assert_eq!(b.status[1], ST_TP);
    assert_eq!(b.status[2], ST_ISF);
    assert_eq!(b.notes[2] & NOTE_ISF_OF_PRODUCT, NOTE_ISF_OF_PRODUCT);
}

#[test]
fn the_same_pair_with_another_apex_is_two_products() {
    // a quarter of the peak is the limit: in the last file the light ion apexes half a peak width away
    let mut apex = SAME_APEX;
    apex[6] = 4.5 + WIDTH * 0.5;
    let b = run(light(TWO_FILES), apex);
    assert_eq!(b.status[1], ST_TP);
    assert_ne!(b.status[2], ST_ISF);
}

#[test]
fn a_ratio_that_changes_between_the_two_files_keeps_the_row() {
    let b = run(light([0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.4]), SAME_APEX);
    assert_ne!(b.status[2], ST_ISF);
}

#[test]
fn one_shared_file_is_not_enough() {
    let b = run(light([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1]), SAME_APEX);
    assert_ne!(b.status[2], ST_ISF);
}

#[test]
fn three_shared_files_with_a_constant_ratio_keep_the_old_rule_whatever_the_apex() {
    let mut apex = SAME_APEX;
    apex[6] = 4.5 + WIDTH * 0.5;
    let b = run(light([0.0, 0.0, 0.0, 0.1, 0.1, 0.1, 0.1]), apex);
    assert_eq!(b.status[2], ST_ISF);
}
