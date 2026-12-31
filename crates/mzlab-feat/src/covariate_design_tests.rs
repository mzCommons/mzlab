//! Invented studies: reactors followed in time with a measured value at each sample, paired polarities and two methods.

use super::*;
use mzlab_core::samples::FileData;

/// Three reactors at four times; the measured pH goes up and down, so it is not the time.
fn measured() -> Vec<Sample> {
    let ph = [
        [5.0, 7.0, 4.0, 6.0],
        [4.5, 6.5, 3.5, 7.5],
        [6.0, 8.0, 5.0, 7.0],
    ];
    let mut out = Vec::new();
    for (r, values) in ph.iter().enumerate() {
        for (k, v) in values.iter().enumerate() {
            out.push(sample(&format!("r{r}"), 5.0 * k as f64, *v));
        }
    }
    out
}

fn responses(s: &[Sample], f: impl Fn(usize, f64) -> f64) -> Vec<Option<f64>> {
    let y = |(i, c): (usize, &Sample)| Some(f(i, number_of(c, "pH").unwrap()));
    s.iter().enumerate().map(y).collect()
}

#[test]
fn a_variable_that_moves_inside_every_reactor_is_read_as_paths() {
    let s = measured();
    // the signal follows the pH inside each reactor, whatever the level of the reactor
    let y = responses(&s, |i, ph| 100.0 * (i / 4) as f64 + ph);
    let report = run(&s, &y);
    assert!(report.within && report.excluded.is_empty());
    let r = &report.results[0];
    assert_eq!((r.units, r.points.len(), r.missing), (3, 12, 0));
    assert!((r.rho.unwrap() - 1.0).abs() < 1e-12, "{:?}", r.rho);
    // of the 24^3 orders inside the units only the observed one and its mirror reach |rho| = 1
    assert!(r.p.unwrap() < 0.001, "{:?}", r.p);
    assert!(r.time_rho.unwrap().abs() < 0.9);
    assert_eq!(r.points[0].time, Some(0.0));

    // a repeated injection is the same observation
    let mut doubled = s.clone();
    doubled.extend(s.iter().cloned());
    let again = run(&doubled, &[y.clone(), y.clone()].concat());
    assert_eq!(again.results[0].points.len(), 12);
    assert_eq!(again.results[0].p, r.p);
}

#[test]
fn a_variable_that_follows_the_time_inside_the_units_gives_no_estimate() {
    let mut s = measured();
    for (i, c) in s.iter_mut().enumerate() {
        c.set_extra("pH", Cell::Number(3.0 + (i % 4) as f64));
    }
    let r = &run(&s, &responses(&s, |_, ph| ph * ph)).results[0];
    assert_eq!(r.descriptive, Some(Descriptive::FollowsTime));
    assert!(r.rho.is_none() && r.p.is_none() && r.points.len() == 12);
    assert!((r.time_rho.unwrap() - 1.0).abs() < 1e-12);
}

#[test]
fn too_few_paths_or_a_flat_signal_stay_descriptive() {
    let s = measured();
    let two = &s[..8];
    let r = &run(two, &responses(two, |_, ph| ph)).results[0];
    assert_eq!(r.descriptive, Some(Descriptive::FewUnits));
    let r = &run(&s, &responses(&s, |_, _| 7.0)).results[0];
    assert_eq!(r.descriptive, Some(Descriptive::ConstantResponse));
}

#[test]
fn opposite_paths_cancel_and_two_conditions_stay_two_estimates() {
    let mut s = measured();
    let mut other = measured();
    for c in &mut s {
        c.condition_id = "c1".into();
    }
    for c in &mut other {
        c.condition_id = "c2".into();
    }
    s.extend(other);
    let y = responses(&s, |i, ph| if i < 12 { ph } else { -ph });
    let report = run(&s, &y);
    let rho: Vec<_> = report.results.iter().map(|r| r.rho.unwrap()).collect();
    assert!((rho[0] - 1.0).abs() < 1e-12 && (rho[1] + 1.0).abs() < 1e-12);
}

#[test]
fn the_two_polarities_of_a_sample_are_never_pooled_and_add_no_unit() {
    let mut s = reactors();
    for c in &mut s {
        c.polarity = Some(1);
    }
    let mut negative = s.clone();
    for c in &mut negative {
        c.polarity = Some(-1);
    }
    s.extend(negative);
    // rises with the pH in positive, falls in negative: a pooled mean would be flat
    let y = responses(&s, |i, ph| if i < 12 { 10.0 + ph } else { 10.0 - ph });
    let report = run(&s, &y);
    assert!(report.apart.polarities);
    let found: Vec<_> = report
        .results
        .iter()
        .map(|r| (r.stratum.as_str(), r.units, r.rho.unwrap().round() as i32))
        .collect();
    assert_eq!(found, [("||negative", 6, -1), ("||positive", 6, 1)]);
}

#[test]
fn different_methods_are_kept_apart_unless_asked() {
    let mut s = reactors();
    for (i, c) in s.iter_mut().enumerate() {
        let method = if i < 10 {
            "short.m"
        } else {
            "C:\\other\\long.m"
        };
        c.file_data = Some(FileData {
            method: method.into(),
            ..FileData::default()
        });
    }
    let y = responses(&s, |_, ph| ph);
    let report = run(&s, &y);
    assert_eq!(report.apart.methods, ["method long.m", "method short.m"]);
    let n: Vec<_> = report
        .results
        .iter()
        .map(|r| (r.stratum.as_str(), r.units))
        .collect();
    assert_eq!(n, [("||method long.m", 1), ("||method short.m", 5)]);
    assert_eq!(report.results[0].descriptive, Some(Descriptive::FewUnits));

    let pooled = compare(
        &s,
        "pH",
        "",
        false,
        &[Response {
            id: "a",
            values: &y,
        }],
    );
    assert_eq!(pooled.results.len(), 1);
    assert_eq!(pooled.results[0].units, 6);
}
