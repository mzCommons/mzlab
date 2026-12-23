use super::sigmas;

/// Counts of a background: an ion of 100 every seven scans.
fn background(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| if i % 7 == 0 { 100.0 } else { 0.0 })
        .collect()
}

#[test]
fn a_spike_is_no_peak_however_high() {
    let mut y = background(120);
    y[60] = 1e6;
    assert!(sigmas(&y, 58, 62, 1.0, 100.0).unwrap() < 1.0);
}

#[test]
fn ripples_of_the_background_are_no_peak() {
    let mut y = background(120);
    for v in &mut y[58..=62] {
        *v += 100.0;
    }
    assert!(sigmas(&y, 58, 62, 2.0, 100.0).unwrap() < 5.0);
}

#[test]
fn a_weak_peak_passes_also_beside_a_strong_one() {
    let mut y = background(120);
    for (i, v) in [400.0, 900.0, 1200.0, 900.0, 400.0].into_iter().enumerate() {
        y[58 + i] += v;
    }
    let alone = sigmas(&y, 58, 62, 3.0, 100.0).unwrap();
    assert!(alone > 5.0, "{alone}");
    for (i, v) in [1e5, 9e5, 1e6, 8e5, 1e5].into_iter().enumerate() {
        y[80 + i] += v;
    }
    assert!((sigmas(&y, 58, 62, 3.0, 100.0).unwrap() - alone).abs() < 1.0);
}

#[test]
fn a_row_without_background_is_not_judged() {
    assert_eq!(sigmas(&[1.0, 5.0, 9.0, 5.0, 1.0], 0, 4, 2.0, 1.0), None);
}
