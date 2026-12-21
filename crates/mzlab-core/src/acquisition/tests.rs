//! The kind of a run from invented scan tables: DDA, DIA (wide and narrow windows), PRM and plain MS2.
use super::*;

fn ms2(rt: f64, centre: f64, width: f64, parent: bool) -> Scan {
    Scan {
        level: 2,
        rt,
        precursor: Some(centre),
        iso: Some((centre - width / 2.0, centre + width / 2.0)),
        parent: parent.then_some(1),
        ..Default::default()
    }
}

/// `cycles` cycles over `centres`, one scan per centre, a cycle every 0.1 min.
fn cycle(centres: &[f64], width: f64, cycles: usize, parent: bool) -> Vec<Scan> {
    (0..cycles)
        .flat_map(|c| {
            centres
                .iter()
                .map(move |m| ms2(c as f64 * 0.1, *m, width, parent))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn kind(survey: bool, v: &[Scan]) -> Option<(&'static str, &'static str)> {
    classify(survey, &v.iter().collect::<Vec<_>>())
}

#[test]
fn wide_windows_cycling_are_dia_even_when_tied_to_a_survey() {
    let v = cycle(&[400.0, 420.0, 440.0, 460.0], 20.0, 20, true);
    assert_eq!(kind(true, &v), Some(("DIA", "wide_windows_cycling")));
}

#[test]
fn narrow_windows_that_tile_the_range_are_dia() {
    let centres: Vec<f64> = (0..12).map(|i| 400.0 + 3.0 * i as f64).collect();
    let v = cycle(&centres, 3.0, 10, true);
    assert_eq!(kind(true, &v), Some(("DIA", "tiled_windows_cycling")));
}

#[test]
fn a_precursor_list_cycling_over_the_run_is_prm_with_or_without_survey() {
    let v = cycle(&[301.1, 455.3, 512.8, 689.4], 2.0, 40, false);
    assert_eq!(kind(false, &v), Some(("PRM", "precursor_list_cycling")));
    let tied = cycle(&[301.1, 455.3, 512.8, 689.4], 2.0, 40, true);
    assert_eq!(kind(true, &tied), Some(("PRM", "precursor_list_cycling")));
}

#[test]
fn a_dda_run_stays_dda_and_untied_scans_stay_ms2() {
    let v: Vec<Scan> = (0..60)
        .map(|i| ms2(i as f64 * 0.05, 300.0 + 7.3 * i as f64, 2.0, true))
        .collect();
    assert_eq!(kind(true, &v), Some(("DDA", "tied_to_survey")));
    let untied: Vec<Scan> = (0..60)
        .map(|i| ms2(i as f64 * 0.05, 300.0 + 7.3 * i as f64, 2.0, false))
        .collect();
    assert_eq!(kind(true, &untied), Some(("MS2", "no_rule")));
}

#[test]
fn scans_without_windows_have_no_rule() {
    let v = vec![Scan {
        level: 2,
        ..Default::default()
    }];
    assert_eq!(kind(true, &v), None);
}

#[test]
fn srm_scans_of_a_triple_quadrupole_are_not_prm() {
    let v: Vec<Scan> = cycle(&[301.1, 455.3], 0.7, 40, false)
        .into_iter()
        .map(|s| Scan {
            filter: "+ c ESI SRM ms2 301.100 [200.000-200.010]".into(),
            ..s
        })
        .collect();
    let all: Vec<&Scan> = v.iter().collect();
    assert_eq!(of_file(&[], &all), (None, false));
}
