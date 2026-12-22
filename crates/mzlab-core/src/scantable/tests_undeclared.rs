//! The lock-mass function and the resolution of a file that names no analyzer, on invented files.
use super::undeclared::FROM_DATA;
use super::*;
use crate::idxread::LOCK;

#[path = "waters_fixture.rs"]
mod fixture;
use fixture::Waters;

const FILE: Waters = Waters {
    surveys: 60,
    every: 20,
    step: 0.013,
    declared: false,
};

fn table(w: Waters) -> Table {
    let mut data = w.mzml();
    let n = data.len() as u64;
    read(&mut data, n).unwrap()
}

fn locked(t: &Table) -> usize {
    t.rows.iter().filter(|r| r.kind == Some(LOCK)).count()
}

#[test]
fn a_sparse_full_range_function_is_the_lock_mass() {
    let t = table(FILE);
    assert_eq!((t.rows.len(), locked(&t)), (63, 3));
    assert!(t
        .rows
        .iter()
        .all(|r| (r.kind == Some(LOCK)) == (r.level == 2)));
    // named also when the analyzer is declared: the two rules do not depend on each other
    assert_eq!(
        locked(&table(Waters {
            declared: true,
            ..FILE
        })),
        3
    );
}

#[test]
fn an_mse_function_that_alternates_with_the_survey_is_not_a_lock_mass() {
    for every in [1, 2, 5] {
        assert_eq!(
            locked(&table(Waters { every, ..FILE })),
            0,
            "one in {every}"
        );
    }
}

#[test]
fn close_centroids_say_high_resolution_and_unit_centroids_stay_low() {
    let t = table(FILE);
    assert!(
        t.hr1
            && t.rows
                .iter()
                .filter(|r| r.level == 1)
                .all(|r| r.an == FROM_DATA)
    );
    let low = table(Waters { step: 0.4, ..FILE });
    assert!(!low.hr1 && low.rows.iter().all(|r| r.an == "?"));
}

#[test]
fn a_declared_analyzer_is_never_replaced() {
    let t = table(Waters {
        step: 0.4,
        declared: true,
        ..FILE
    });
    assert!(t.hr1 && t.rows.iter().all(|r| r.an == "TOFMS"));
}

#[test]
fn the_look_at_the_peaks_reads_only_a_few_scans() {
    struct Counting(Vec<u8>, u64);
    impl ReadAt for Counting {
        fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
            self.1 += buf.len() as u64;
            self.0.read_at(off, buf)
        }
    }
    let bytes = |declared| {
        let data = Waters {
            surveys: 400,
            every: 0,
            declared,
            ..FILE
        }
        .mzml();
        let n = data.len() as u64;
        let mut c = Counting(data, 0);
        read(&mut c, n).unwrap();
        (c.1, n)
    };
    let ((plain, n), (looked, _)) = (bytes(true), bytes(false));
    assert!(
        looked - plain <= n * 13 / 400,
        "{looked} bytes against {plain}"
    );
}
