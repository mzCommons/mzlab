//! Ions that appear late in the series and stay reach the table of the low-resolution Dig as weak rows with the criterion "late onset"
//! (LR-DIG-LATE-ONSET). Invented masses. `cargo test --release -p mzlab-finder-lr-wasm --test lr_late -- --ignored --nocapture` prints the counts.

use mzlab_feat::legacy::lr::{labels::LATE, LrDig};

mod common;
use common::*;

/// Amplitude profiles over the seven times 0, 5, 10, 15, 30, 45, 60 (6e4 at the plateau).
const LAST_TWO: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 6e4, 6e4];
const LAST_ONLY: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 6e4];

/// 230 invented ions, one every 0.93 Da, spread over 14 retention times so that no two neighbours coelute.
fn ions() -> Vec<(f64, f64)> {
    (0..230)
        .map(|i| {
            (
                151.2468 + 0.93 * f64::from(i),
                3.4 + 0.9 * f64::from((i * 5) % 14),
            )
        })
        .collect()
}

fn dig_of(ions: &[(f64, f64, [f64; 7])]) -> LrDig {
    let (files, idxs) = series_seeded(5, &|t| match t {
        None => vec![],
        Some(k) => {
            let i = TIMES.iter().position(|&x| x == k).unwrap();
            ions.iter()
                .map(|&(m, rt, p)| (m, rt, 0.07, p[i]))
                .filter(|x| x.3 > 0.0)
                .collect()
        }
    });
    dig_with(&files, PARENT, ALL, &idxs)
}

/// What the Dig holds for the ions: (strong or possible, weak with the late onset, weak otherwise, without a row).
fn tally(d: &LrDig, set: &[(f64, f64)]) -> (usize, usize, usize, usize) {
    let mut t = (0, 0, 0, 0);
    for &(m, rt) in set {
        let hit = d.entries.iter().find(|e| {
            (e.observed.unwrap_or(e.mz) - m).abs() <= 0.5
                && e.ref_rt.is_some_and(|x| (x - rt).abs() <= 0.3)
        });
        match hit {
            Some(e) if matches!(e.label, "strong" | "possible") => t.0 += 1,
            Some(e) if e.criteria.iter().any(|c| c.name == LATE) => t.1 += 1,
            Some(_) => t.2 += 1,
            None => t.3 += 1,
        }
    }
    t
}

fn of_profile(profile: [f64; 7]) -> (usize, usize, usize, usize) {
    let set = ions();
    let d = dig_of(
        &set.iter()
            .map(|&(m, rt)| (m, rt, profile))
            .collect::<Vec<_>>(),
    );
    tally(&d, &set)
}

#[test]
fn a_product_that_appears_in_the_last_two_samples_is_a_weak_row() {
    // the ions that the pipeline puts in the table (those a profile over the whole series shows) all have a row; 34 of the 230 never reach it
    let (sure, late, other, none) = of_profile(LAST_TWO);
    let whole = of_profile([0.0, 2e4, 4e4, 6e4, 6e4, 6e4, 6e4]);
    assert_eq!(sure + late + other + none, 230);
    assert!(
        sure + late >= whole.0,
        "last two {:?}, whole series {whole:?}",
        (sure, late, other, none)
    );
    // the sure rows are the ones a hypothesis owns: they do not change (124 before the change)
    assert_eq!(sure, 124);
    assert!(late > 0);
}

#[test]
fn a_single_late_peak_has_no_late_onset_row() {
    let (_, late, _, _) = of_profile(LAST_ONLY);
    assert_eq!(late, 0);
}

/// Strong or possible rows and rows with the late onset among the unexpected ions, for 200 invented noise ions present at random in the treated samples.
fn decoys() -> (usize, usize) {
    let mut rng = Lcg(11);
    let set: Vec<(f64, f64, [f64; 7])> = (0..200)
        .map(|i| {
            let mut p = [0.0; 7];
            for v in p.iter_mut().skip(1) {
                if rng.next() < 0.3 {
                    *v = 1.2e4 + 1.3e4 * rng.next();
                }
            }
            (
                151.2468 + 0.93 * f64::from(i),
                3.4 + 0.9 * f64::from((i * 5) % 14),
                p,
            )
        })
        .collect();
    let d = dig_of(&set);
    let u = d.entries.iter().filter(|e| e.unexpected);
    (
        u.clone()
            .filter(|e| matches!(e.label, "strong" | "possible"))
            .count(),
        u.filter(|e| e.criteria.iter().any(|c| c.name == LATE))
            .count(),
    )
}

#[test]
fn noise_ions_add_no_sure_row() {
    // 33 on the code before the change, measured on these 200 ions
    assert_eq!(decoys().0, SURE_DECOYS);
}

const SURE_DECOYS: usize = 33;

#[test]
#[ignore]
fn measure() {
    println!("last two: {:?}", of_profile(LAST_TWO));
    println!("last only: {:?}", of_profile(LAST_ONLY));
    println!(
        "whole series: {:?}",
        of_profile([0.0, 2e4, 4e4, 6e4, 6e4, 6e4, 6e4])
    );
    println!(
        "decoys (strong or possible unexpected, with late onset): {:?}",
        decoys()
    );
    let (files, idxs) = series();
    let d = dig_with(&files, PARENT, ALL, &idxs);
    let count = |u: bool, l: &str| {
        d.entries
            .iter()
            .filter(|e| e.unexpected == u && e.label == l)
            .count()
    };
    println!(
        "standard series: unexpected strong {} possible {} weak {}; candidates strong {} possible {} weak {}; left {:?}",
        count(true, "strong"), count(true, "possible"), count(true, "weak"),
        count(false, "strong"), count(false, "possible"), count(false, "weak"), d.unexpected_left
    );
}
