//! The tolerance of a run for the choice of the parent (`massacc::tolerance`): the largest tolerance of the files that could be assessed, and none when the
//! files say too little (few reference ions, or half of the results not assessed). Invented indexes, no lab data.

mod massacc_common;

use massacc_common::*;
use mzlab_feat::massacc::tolerance::{tolerance_of, Tolerance};

/// An index whose eight ions are seen at `ppm` (a constant error) with `n` of them present.
fn run_of(errors: &[(f64, usize)]) -> Option<Tolerance> {
    let mut files = errors.iter().map(|&(ppm, n)| {
        let peaks: Vec<(f64, f64)> = MZ
            .iter()
            .take(n)
            .map(|&m| (m * (1.0 + ppm * 1e-6), 1e6))
            .collect();
        index_of(&peaks)
    });
    tolerance_of(&mut |_| Ok(files.next().unwrap()), errors.len(), refs(8)).unwrap()
}

#[test]
fn the_largest_tolerance_of_the_assessed_files_is_the_one_of_the_run() {
    // the offset and three spreads, rounded up (`tolerance_ppm` of the report): the file at 4 ppm sets it
    let t = run_of(&[(1.0, 8), (4.0, 8)]).unwrap();
    assert!((4.0..=5.0).contains(&t.ppm), "{}", t.ppm);
    assert_eq!((t.assessed, t.results), (2, 2));
    assert!(run_of(&[(1.0, 8)]).unwrap().ppm < 3.0);
}

#[test]
fn few_reference_ions_say_nothing() {
    // three ions are not enough: no file is assessed
    assert_eq!(run_of(&[(4.0, 3), (4.0, 3)]), None);
    // one file in three assessed is too little for the others
    assert_eq!(run_of(&[(4.0, 8), (4.0, 3), (4.0, 3)]), None);
    // half is enough
    let t = run_of(&[(4.0, 8), (4.0, 3)]).unwrap();
    assert_eq!((t.assessed, t.results), (1, 2));
}

#[test]
fn no_list_and_no_file_say_nothing() {
    let mut none = |_: usize| -> mzlab_core::error::Result<_> { Ok(index_of(&[])) };
    assert_eq!(
        mzlab_feat::massacc::tolerance::tolerance(&mut none, 2, b"").unwrap(),
        None
    );
    assert_eq!(tolerance_of(&mut none, 0, refs(8)).unwrap(), None);
}
