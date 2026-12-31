use super::*;
use crate::quant_targets::run::Row;

/// A trace of `n` scans every 0.02 min with a Gaussian peak at `at` (FWHM 0.15 min) of `height`, and a low blip every few scans.
fn trace(at: Option<f64>, height: f64) -> (Vec<f64>, Vec<f64>) {
    let rt: Vec<f64> = (0..1500).map(|i| i as f64 * 0.02).collect();
    let y = rt
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let blip = if i % 7 == 0 {
                100.0 + (i % 5) as f64 * 10.0
            } else {
                0.0
            };
            let peak = at.map_or(0.0, |a| {
                height * (-4.0 * 2f64.ln() * ((t - a) / 0.15).powi(2)).exp()
            });
            blip + if peak > 50.0 { peak } else { 0.0 }
        })
        .collect();
    (rt, y)
}

fn row(file: usize, at: Option<f64>, height: f64) -> Row {
    let (rt, y) = trace(at, height);
    Row {
        file,
        target: 0,
        hit: None,
        flags: Vec::new(),
        peaks: 0,
        half: 0,
        offset: 0.0,
        rt_shift: 0.0,
        span: None,
        ions: None,
        cands: local_peaks(&rt, &y),
        rep: None,
    }
}

fn target() -> Vec<Target> {
    crate::quant_targets::parse(b"id,mz,rt_min,rt_max\nT,200.1,0,30\n").unwrap()
}

#[test]
fn a_clean_peak_has_its_apex_numbers_and_a_blip_has_none() {
    let (rt, y) = trace(Some(10.0), 5000.0);
    let c = local_peaks(&rt, &y);
    let top = c
        .iter()
        .find(|c| (c.apex - 10.0).abs() < 0.03)
        .expect("the peak");
    assert!(top.sn >= 5.0 && top.points >= 5, "{top:?}");
    assert!(
        c.iter().all(|c| (c.apex - 10.0).abs() < 0.5),
        "blips of 100 are under 3 x the floor: {c:?}"
    );
}

#[test]
fn a_peak_of_four_points_is_not_strong() {
    let rt: Vec<f64> = (0..400).map(|i| i as f64 * 0.02).collect();
    let mut y = vec![0.0; 400];
    for (i, v) in [3000.0, 6000.0, 6500.0, 3000.0].iter().enumerate() {
        y[100 + i] = *v;
    }
    y[10] = 50.0;
    y[30] = 60.0;
    let c = local_peaks(&rt, &y);
    assert!(c.iter().all(|c| !strong(c)), "{c:?}");
}

fn rows_of(at: &[Option<f64>]) -> Vec<Row> {
    at.iter()
        .enumerate()
        .map(|(f, a)| row(f, *a, 5000.0))
        .collect()
}

fn setup(groups: Vec<Vec<usize>>, blanks: Vec<usize>) -> Setup {
    Setup { groups, blanks }
}

#[test]
fn every_replicate_and_no_blank_is_accepted_with_its_evidence() {
    let mut rows = rows_of(&[Some(10.0), Some(10.05), Some(9.95), None]);
    let s = setup(vec![vec![0, 1, 2]], vec![3]);
    let found = judge(&rows, &target(), &s);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].hits.len(), 3);
    apply(&mut rows, &found);
    let r = rows[1].rep.as_ref().expect("evidence on the row");
    assert_eq!((r.group, r.files, r.of, r.blanks), (1, 3, 3, 1));
    assert!(rows.iter().all(|r| r.cands.is_empty()));
    assert!(rows[3].rep.is_none());
}

#[test]
fn one_replicate_without_the_peak_rejects_the_group() {
    let rows = rows_of(&[Some(10.0), None, Some(10.0), None]);
    assert!(judge(&rows, &target(), &setup(vec![vec![0, 1, 2]], vec![3])).is_empty());
}

#[test]
fn apexes_further_than_the_tolerance_are_two_peaks() {
    let rows = rows_of(&[Some(10.0), Some(10.4), None]);
    assert!(judge(&rows, &target(), &setup(vec![vec![0, 1]], vec![2])).is_empty());
}

#[test]
fn a_blank_with_the_peak_rejects_it() {
    let rows = rows_of(&[Some(10.0), Some(10.0), Some(10.1)]);
    assert!(judge(&rows, &target(), &setup(vec![vec![0, 1]], vec![2])).is_empty());
}

#[test]
fn a_run_with_no_blank_or_a_single_file_accepts_nothing() {
    let rows = rows_of(&[Some(10.0), Some(10.0)]);
    assert!(judge(&rows, &target(), &setup(vec![vec![0, 1]], vec![])).is_empty());
    assert!(judge(&rows, &target(), &setup(vec![vec![0]], vec![1])).is_empty());
}

#[test]
fn a_peak_outside_the_window_of_the_target_is_ignored() {
    let rows = rows_of(&[Some(40.0), Some(40.0), None]);
    assert!(judge(&rows, &target(), &setup(vec![vec![0, 1]], vec![2])).is_empty());
}

#[test]
fn the_cells_are_empty_without_evidence() {
    assert_eq!(cells(&None), ",,,,,,");
    assert_eq!(HEADER.split(',').count(), cells(&None).split(',').count());
}
