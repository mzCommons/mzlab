//! Invented peaks: a series with the same times says nothing, one with other times is told.

use super::*;

/// 40 strong ions, each alone in its m/z, at `time(k)` minutes.
fn file(time: impl Fn(usize) -> f64) -> FileFeatures {
    let mut f = FileFeatures::default();
    for k in 0..40 {
        f.mz.push(100.0 + 7.0 * k as f64);
        f.rt.push(time(k) as f32);
        f.height.push(1e6 + k as f32);
    }
    f
}

fn of(files: &[FileFeatures]) -> Vec<Vec<(f64, f64)>> {
    files.iter().map(|f| landmarks(f, 5.0)).collect()
}

#[test]
fn same_times_and_a_small_drift_say_nothing() {
    let files = [
        file(|k| 1.0 + 0.2 * k as f64),
        file(|k| 1.05 + 0.2 * k as f64),
    ];
    assert_eq!(worst(&of(&files), None, 5.0, 0.3), None);
}

#[test]
fn another_gradient_is_told_with_the_file_and_the_count() {
    let files = [
        file(|k| 1.0 + 0.2 * k as f64),
        file(|k| 1.0 + 0.2 * k as f64),
        file(|k| 1.0 + 0.27 * k as f64),
    ];
    let far = worst(&of(&files), None, 5.0, 0.3).unwrap();
    assert_eq!((far.file, far.reference, far.shared), (2, 0, 40));
    assert!(far.far > 30);
}

#[test]
fn few_shared_ions_or_two_in_one_window_are_not_judged() {
    let mut few = file(|k| 1.0 + 0.2 * k as f64);
    few.mz.truncate(10);
    few.rt.truncate(10);
    few.height.truncate(10);
    let late = file(|k| 3.0 + 0.2 * k as f64);
    assert_eq!(worst(&of(&[late.clone(), few]), None, 5.0, 0.3), None);
    let mut twice = file(|k| 1.0 + 0.2 * k as f64);
    for m in &mut twice.mz {
        *m = 100.0;
    }
    assert!(landmarks(&twice, 5.0).is_empty());
}
