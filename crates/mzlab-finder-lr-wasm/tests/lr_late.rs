//! Ions that appear only late in the series reach the table of the low-resolution Dig (LR-DIG-LATE-ONSET). Invented masses.
//! `cargo test --release -p mzlab-finder-lr-wasm --test lr_late -- --ignored --nocapture` prints the decoy and the standard-series counts.

use mzlab_feat::legacy::lr::LrDig;

mod common;
use common::*;

/// Amplitude profiles over the seven times 0, 5, 10, 15, 30, 45, 60 (6e4 at the plateau).
const LAST_TWO: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 6e4, 6e4];
const LAST_ONLY: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 6e4];
const LAST_THREE: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 2e4, 4e4, 6e4];

/// 230 invented ions, one every 0.93 Da, spread over 14 retention times so that no two neighbours coelute.
fn ions() -> Vec<(f64, f64)> {
    (0..230)
        .map(|i| {
            (
                140.1234 + 0.93 * f64::from(i),
                3.0 + 0.9 * f64::from(i % 14),
            )
        })
        .collect()
}

fn dig_of(ions: &[(f64, f64, [f64; 7])]) -> LrDig {
    let (files, idxs) = series_with(&|t| match t {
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

/// (shown, weak, without a row) of the ions of one profile: a row is the entry within 0.5 Da and 0.3 min of the ion.
fn tally(profile: [f64; 7]) -> (usize, usize, usize) {
    let set = ions();
    let d = dig_of(
        &set.iter()
            .map(|&(m, rt)| (m, rt, profile))
            .collect::<Vec<_>>(),
    );
    let mut t = (0, 0, 0);
    for &(m, rt) in &set {
        let hit = d.entries.iter().find(|e| {
            (e.observed.unwrap_or(e.mz) - m).abs() <= 0.5
                && e.ref_rt.is_some_and(|x| (x - rt).abs() <= 0.3)
        });
        match hit.map(|e| e.label) {
            Some("strong" | "possible") => t.0 += 1,
            Some(_) => t.1 += 1,
            None => t.2 += 1,
        }
    }
    t
}

#[test]
fn a_product_that_appears_in_the_last_two_samples_is_shown() {
    // before the fix: 127 shown and 103 without a row (the ties of the five zeros gave rho 0.65, under 0.8)
    assert!(tally(LAST_TWO).0 >= 190, "last two: {:?}", tally(LAST_TWO));
    // the same ions with a start at 30 min were already shown
    assert!(
        tally(LAST_THREE).0 >= 190,
        "last three: {:?}",
        tally(LAST_THREE)
    );
}

#[test]
fn a_single_late_peak_stays_weak() {
    // one detected sample is not persistence: no row is shown, whatever its growth
    assert_eq!(tally(LAST_ONLY).0, 0, "last only: {:?}", tally(LAST_ONLY));
}

/// Strong or possible rows of ions that no hypothesis owns, for 200 invented noise ions present at random in the treated samples.
fn decoys() -> usize {
    let mut rng = Lcg(7);
    let set: Vec<(f64, f64, [f64; 7])> = (0..200)
        .map(|i| {
            let mut p = [0.0; 7];
            for v in p.iter_mut().skip(1) {
                if rng.next() < 0.3 {
                    *v = 1.2e4 + 1.3e4 * rng.next();
                }
            }
            (
                140.1234 + 0.93 * f64::from(i),
                3.0 + 0.9 * f64::from(i % 14),
                p,
            )
        })
        .collect();
    let d = dig_of(&set);
    d.entries
        .iter()
        .filter(|e| e.unexpected && matches!(e.label, "strong" | "possible"))
        .count()
}

#[test]
#[ignore]
fn measure() {
    println!(
        "decoys, strong or possible unexpected rows of 200 noise ions: {}",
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
        "standard series: unexpected strong {} possible {} weak {}; candidates strong {} possible {} weak {}",
        count(true, "strong"), count(true, "possible"), count(true, "weak"),
        count(false, "strong"), count(false, "possible"), count(false, "weak")
    );
}
