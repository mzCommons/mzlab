//! Invented shares and fragments.

use super::{bonus, Seen};

fn feature(mz: f64, frags: &[&[&str]]) -> Seen {
    let share = 1.0 / frags.len() as f64;
    let weight = |x: &[&str]| {
        x.iter()
            .map(|f| (f.to_string(), 1.0 / x.len() as f64))
            .collect()
    };
    Seen {
        mz,
        cands: frags.iter().map(|x| (share, weight(x))).collect(),
    }
}

#[test]
fn a_candidate_gains_from_fragments_of_other_compounds_and_not_from_itself() {
    let all = [
        feature(200.0, &[&["C6H5"], &["C4H3N2"]]),
        feature(300.0, &[&["C6H5"]]),
        feature(400.0, &[&["C6H5"]]),
    ];
    let b = bonus(&all);
    assert!(b[0][0] > b[0][1], "{b:?}");
    assert_eq!(b[0][1], 0.0);
    // the same m/z again is the same compound
    let twice = bonus(&[
        feature(200.0, &[&["C6H5"]]),
        feature(200.0005, &[&["C6H5"]]),
    ]);
    assert_eq!(twice, vec![vec![0.0], vec![0.0]]);
}
