//! Tests of the join of drifted rows.
use super::{join, two_apexes};
use crate::table::{Aligned, CELL_DETECTED, CELL_FILLED};

fn peak(at: &[(usize, f64)], n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            at.iter()
                .map(|&(c, h)| h * (-((i as f64 - c as f64) / 3.0).powi(2)).exp())
                .sum()
        })
        .collect()
}

#[test]
fn one_peak_or_a_shoulder_is_one_apex_and_two_separate_peaks_are_two() {
    assert!(!two_apexes(&peak(&[(20, 1e6)], 50), 1e3));
    assert!(!two_apexes(&peak(&[(20, 1e6), (24, 6e5)], 50), 1e3));
    assert!(two_apexes(&peak(&[(12, 1e6), (32, 4e5)], 50), 1e3));
    // a second maximum below a tenth of the tallest is noise
    assert!(!two_apexes(&peak(&[(12, 1e6), (32, 5e4)], 50), 1e3));
    // one empty scan at the top is not a valley
    let mut dropped = peak(&[(20, 1e6)], 50);
    dropped[20] = 0.0;
    assert!(!two_apexes(&dropped, 1e3));
}

/// Two rows of one m/z, four files: the first row is detected in files 0 and 1, the second in files 2 and 3, 0.15 min later.
fn halves() -> Aligned {
    let cell = |on: bool, area: f64| {
        if on {
            (area, CELL_DETECTED)
        } else {
            (1e3, CELL_FILLED)
        }
    };
    let cells: Vec<(f64, u8)> = (0..8)
        .map(|c| cell(if c < 4 { c < 2 } else { c >= 6 }, 1e6))
        .collect();
    Aligned {
        n_files: 4,
        mz: vec![300.0, 300.0001],
        rt: vec![5.0, 5.15],
        area: cells.iter().map(|c| c.0).collect(),
        height: cells.iter().map(|c| (c.0 / 10.0) as f32).collect(),
        apex_rt: vec![5.0; 8],
        width: vec![0.1; 8],
        state: cells.iter().map(|c| c.1).collect(),
        ..Aligned::default()
    }
}

#[test]
fn drifted_halves_join_unless_a_file_showed_two_apexes() {
    let mut t = halves();
    // a cell the kept row could not measure takes the value of the other row
    t.area[3] = f64::NAN;
    assert_eq!(join(&mut t, 0.3, 5.0), 1);
    assert!(t.area.iter().all(|a| a.is_finite()));
    assert_eq!(t.len(), 1);
    assert!(t.state.iter().all(|&s| s == CELL_DETECTED));
    let mut kept = halves();
    kept.apart.push((0, 1));
    assert_eq!(join(&mut kept, 0.3, 5.0), 0);
    assert_eq!(kept.len(), 2);
    // farther apart than the join gap
    assert_eq!(join(&mut halves(), 0.1, 5.0), 0);
}
