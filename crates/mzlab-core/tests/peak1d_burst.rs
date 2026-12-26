//! The S/N on a trace whose floor is almost constant (#8599): bursts of noise over it are noise, though the median deviation of the trace does not see them.
use mzlab_core::peak1d::find_peak;

/// 600 points over 10 min on a floor of 1 count that moves by 0.2; `spikes` one- and two-point spikes of 50 to 150 counts, a peak of `h` counts at 5 min.
fn trace(spikes: usize, h: f64) -> (Vec<f64>, Vec<f64>) {
    let mut seed = 11u64;
    let mut u = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let t: Vec<f64> = (0..600).map(|i| i as f64 / 60.0).collect();
    let mut y: Vec<f64> = t
        .iter()
        .map(|x| 1.0 + 0.4 * (u() - 0.5) + h * (-0.5 * ((x - 5.0) / 0.05).powi(2)).exp())
        .collect();
    for k in 0..spikes {
        let i = 7 + k * 586 / spikes;
        y[i] += 50.0 + 100.0 * u();
        if k % 2 == 0 {
            y[i + 1] += 40.0 * u();
        }
    }
    (t, y)
}

#[test]
fn a_burst_of_noise_has_the_sn_of_noise() {
    let (t, y) = trace(60, 0.0);
    let top = (0..y.len()).max_by(|a, b| y[*a].total_cmp(&y[*b])).unwrap();
    let f = find_peak(&t, &y, Some(t[top]), 0.05, 3, 1).unwrap();
    assert!(f.snr < 5.0, "S/N {}", f.snr);
}

#[test]
fn a_real_peak_stays_with_the_same_area_and_an_honest_sn() {
    let clean = trace(0, 2000.0);
    let noisy = trace(60, 2000.0);
    let of = |(t, y): &(Vec<f64>, Vec<f64>)| find_peak(t, y, Some(5.0), 0.2, 3, 5).unwrap();
    let (a, b) = (of(&clean), of(&noisy));
    assert!(a.ok && b.ok);
    assert!(
        (b.area / a.area - 1.0).abs() < 0.05,
        "{} {}",
        a.area,
        b.area
    );
    assert!(b.snr > 30.0 && b.snr < 300.0, "S/N {}", b.snr);
}

#[test]
fn other_peaks_of_the_trace_are_not_noise() {
    // five more isomers, wide as the peak: the S/N does not move
    let (t, mut y) = trace(0, 300.0);
    let alone = find_peak(&t, &y, Some(5.0), 0.2, 3, 5).unwrap().snr;
    for c in [1.0, 2.0, 3.0, 7.0, 8.5] {
        for (x, v) in t.iter().zip(&mut y) {
            *v += 900.0 * (-0.5 * ((x - c) / 0.05).powi(2)).exp();
        }
    }
    let among = find_peak(&t, &y, Some(5.0), 0.2, 3, 5).unwrap().snr;
    assert!((among / alone - 1.0).abs() < 0.3, "{alone} {among}");
}
