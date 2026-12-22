//! The areas `refine` gives against the areas of the Gaussians the series are made of, with and without the broad-band pass.
use super::*;

const N: usize = 1200;
const BASE: f64 = 5e4;

/// Area of a Gaussian of height `h` and standard deviation `sd`, one scan a second.
fn whole(sd: f64, h: f64) -> f64 {
    h * sd * (2.0 * std::f64::consts::PI).sqrt()
}

/// What `refine` gives for Gaussians (centre, standard deviation, height), one scan a second, over a level of `BASE` with a small ripple.
fn cut(peaks: &[(f64, f64, f64)], broad: bool) -> Vec<Seg> {
    noisy(peaks, broad, 0.0, 1)
}

/// As `cut`, with a noise of `part` of the peaks (standard deviation) drawn from `seed`.
fn noisy(peaks: &[(f64, f64, f64)], broad: bool, part: f64, seed: u64) -> Vec<Seg> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut unit = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    // twelve uniform draws less six: mean 0, standard deviation 1
    let mut normal = || (0..12).map(|_| unit()).sum::<f64>() - 6.0;
    let y: Vec<f64> = (0..N)
        .map(|i| {
            let ripple = (i * 7919 % 101) as f64 / 101.0 - 0.5;
            let sum: f64 = peaks
                .iter()
                .map(|&(c, sd, h)| h * libm::exp(-0.5 * ((i as f64 - c) / sd).powi(2)))
                .sum();
            BASE + 1e4 * ripple + sum * (1.0 + part * normal())
        })
        .collect();
    let seg = Seg {
        chan: 0,
        mzc: 300.0,
        apex: 0,
        n: N as u32,
        mx: 0.0,
        tot: 0.0,
        a: 0,
        z: N as u32 - 1,
        broad: false,
    };
    let mut cw = CentWave::default();
    cw.broad.enabled = broad;
    let pos: Vec<u32> = (0..N as u32).collect();
    refine(
        vec![seg],
        &[300.0; N],
        &y,
        &pos,
        1.0,
        &Params::default(),
        &cw,
    )
    .unwrap()
}

/// The area of a narrow peak without the level it stands on (a band has none: it is measured over its own line).
fn area(s: &Seg) -> f64 {
    if s.broad {
        s.tot
    } else {
        s.tot - BASE * f64::from(s.z - s.a + 1)
    }
}

fn near(got: f64, want: f64, part: f64, what: &str) {
    assert!((got / want - 1.0).abs() < part, "{what}: {got} vs {want}");
}

#[test]
fn a_peak_of_any_width_in_the_range_keeps_its_area() {
    // full widths at half maximum from 5 to 30 s, the default range
    for sd in [2.2, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 12.7] {
        for h in [1e6, 1e8] {
            let out = cut(&[(600.0, sd, h)], false);
            assert_eq!(out.len(), 1, "sd {sd} height {h}");
            near(area(&out[0]), whole(sd, h), 0.03, &format!("sd {sd}"));
        }
    }
}

#[test]
fn a_wide_peak_does_not_take_the_area_of_its_neighbour() {
    let (one, two) = ((560.0, 6.0, 1e7), (596.0, 6.0, 2.5e6));
    let out = cut(&[one, two], false);
    assert_eq!(out.len(), 2);
    near(area(&out[0]), whole(one.1, one.2), 0.03, "first");
    near(area(&out[1]), whole(two.1, two.2), 0.03, "second");
}

#[test]
fn a_narrow_peak_on_a_band_and_the_band_keep_their_areas() {
    for sd in [25.0, 40.0, 60.0] {
        let out = cut(&[(600.0, sd, 1e7), (600.0 - sd, 3.0, 3e7)], true);
        assert_eq!(out.len(), 2, "sd {sd}");
        assert!(out[0].broad && !out[1].broad);
        near(area(&out[0]), whole(sd, 1e7), 0.06, &format!("band {sd}"));
        assert!((f64::from(out[1].apex) - (600.0 - sd)).abs() <= 1.0);
    }
}

#[test]
fn a_band_is_one_row_not_a_band_and_its_crest() {
    for sd in [18.0, 20.0, 30.0] {
        let out = cut(&[(600.0, sd, 1e7)], true);
        assert_eq!(out.len(), 1, "sd {sd}");
        assert!(out[0].broad);
        near(area(&out[0]), whole(sd, 1e7), 0.06, &format!("band {sd}"));
    }
}

#[test]
fn noise_does_not_split_a_wide_peak() {
    let runs = 40;
    for sd in [2.2, 4.0, 8.0, 12.0] {
        let out: Vec<_> = (0..runs)
            .map(|k| noisy(&[(600.0, sd, 1e7)], false, 0.08, k + 1))
            .collect();
        let rows: usize = out.iter().map(Vec::len).sum();
        // the lowest single point alone splits 8 s into 55 rows
        assert!(rows <= runs as usize + 4, "sd {sd}: {rows} rows");
        let mean = out.iter().map(|o| area(&o[0])).sum::<f64>() / runs as f64;
        near(mean, whole(sd, 1e7), 0.05, &format!("sd {sd}"));
    }
}

#[test]
fn a_noisy_pair_stays_two_rows() {
    for sd in [2.2, 4.0, 8.0] {
        for second in [1e7, 2.5e6] {
            for k in 1..=20 {
                let two = [(560.0, sd, 1e7), (560.0 + 4.5 * sd, sd, second)];
                let out = noisy(&two, false, 0.05, k);
                assert_eq!(out.len(), 2, "sd {sd} second {second} run {k}");
            }
        }
    }
}

#[test]
fn a_narrow_peak_on_the_flank_of_a_wide_one_stays_a_row() {
    for k in 1..=20 {
        let out = noisy(&[(600.0, 10.0, 1e7), (618.0, 2.2, 5e6)], false, 0.03, k);
        assert_eq!(out.len(), 2, "run {k}");
        assert!(out[1].apex.abs_diff(617) <= 2, "run {k}: {}", out[1].apex);
    }
}
