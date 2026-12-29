use super::*;

/// One ion at 500 m/z, one point per scan: (offset in ppm, intensity).
fn slab(points: &[(f64, f64)]) -> Slab {
    let mut v: Vec<(f64, f64, u32)> = points
        .iter()
        .enumerate()
        .map(|(s, &(ppm, y))| (500.0 * (1.0 + ppm * 1e-6), y, s as u32))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    Slab {
        mz: v.iter().map(|x| x.0).collect(),
        it: v.iter().map(|x| x.1).collect(),
        pos: v.iter().map(|x| x.2).collect(),
    }
}

fn ppm_of(s: &Slab, scan: u32) -> f64 {
    let i = s.pos.iter().position(|&p| p == scan).unwrap();
    (s.mz[i] / 500.0 - 1.0) * 1e6
}

fn untouched(points: &[(f64, f64)]) -> bool {
    let mut s = slab(points);
    let before = s.mz.clone();
    snap(&mut s, &params()).unwrap();
    s.mz == before
}

fn params() -> Params {
    Params {
        min_height: 500.0,
        ..Params::default()
    }
}

/// Invented: the m/z climbs while the signal is clipped and comes back.
const CLIPPED: [(f64, f64); 8] = [
    (0.0, 2e3),
    (1.0, 6e4),
    (8.0, 1.0e5),
    (11.0, 1.1e5),
    (7.0, 1.05e5),
    (0.5, 5e4),
    (0.0, 1.5e4),
    (-0.5, 5e3),
];

#[test]
fn the_top_returns_to_its_flanks_and_the_slab_stays_sorted() {
    let mut s = slab(&CLIPPED);
    snap(&mut s, &params()).unwrap();
    assert!(s.mz.windows(2).all(|w| w[0] <= w[1]));
    for scan in 0..8 {
        assert!(ppm_of(&s, scan).abs() < 1.5);
    }
}

#[test]
fn the_whole_clipped_peak_is_one_row() {
    let mut s = slab(&CLIPPED);
    snap(&mut s, &params()).unwrap();
    let ppm: Vec<f64> = (0..8).map(|k| ppm_of(&s, k)).collect();
    assert!(ppm.iter().all(|&m| (m - ppm[0]).abs() < 1e-6));
}

#[test]
fn a_side_that_stays_away_is_another_ion() {
    let mut p = CLIPPED;
    for q in &mut p[5..] {
        q.0 = 11.0;
    }
    assert!(untouched(&p));
}

#[test]
fn two_peaks_apart_by_a_valley_are_left_alone() {
    assert!(untouched(&[
        (0.0, 3e4),
        (0.0, 1.1e5),
        (0.0, 1e4),
        (11.0, 9e4),
        (11.0, 2e4)
    ]));
}

#[test]
fn a_weak_or_steady_peak_is_not_touched() {
    assert!(untouched(&CLIPPED.map(|(ppm, y)| (ppm, y * 0.001))));
    assert!(untouched(&CLIPPED.map(|(ppm, y)| (ppm * 0.2, y))));
}
