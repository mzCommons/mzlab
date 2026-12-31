//! Invented reactors: each test states what a unit is and what must not count.

use super::*;

fn sample(reactor: &str, minutes: f64, ph: f64) -> Sample {
    let mut s = Sample {
        file: format!("{reactor}-{minutes}.mzML"),
        kind: "sample".into(),
        reactor_id: reactor.into(),
        time_min: Some(minutes),
        ..Sample::default()
    };
    s.set_extra("pH", Cell::Number(ph));
    s
}

/// Six reactors at pH 1..=6, each at 0 and 10 minutes.
fn reactors() -> Vec<Sample> {
    (1..=6)
        .flat_map(|r| [0., 10.].map(|t| sample(&format!("r{r}"), t, f64::from(r))))
        .collect()
}

fn values(samples: &[Sample], f: impl Fn(f64) -> f64) -> Vec<Option<f64>> {
    samples
        .iter()
        .map(|s| Some(f(number_of(s, "pH").unwrap())))
        .collect()
}

fn run(samples: &[Sample], y: &[Option<f64>]) -> Report {
    compare(samples, "pH", "", true, &[Response { id: "a", values: y }])
}

#[test]
fn units_are_counted_once_and_the_numbers_match_a_hand_calculation() {
    let s = reactors();
    // ranks of y by reactor: 2 1 3 4 5 6, so rho = 1 - 6*2/(6*35)
    let y = values(&s, |ph| {
        if ph == 1. {
            2.
        } else if ph == 2. {
            1.
        } else {
            ph
        }
    });
    let r = &run(&s, &y).results[0];
    assert_eq!(r.points.len(), 6);
    assert!((r.rho.unwrap() - (1. - 12. / 210.)).abs() < 1e-12);
    // exact: of the 720 orders, the identity, five neighbour swaps and their reverses reach it
    assert!((r.p.unwrap() - 12. / 720.).abs() < 1e-12, "{:?}", r.p);
    let [lo, hi] = r.interval.unwrap();
    assert!(lo < r.rho.unwrap() && r.rho.unwrap() < hi);
    assert_eq!(r.q, r.p);

    let mut doubled = s.clone();
    doubled.extend(s.iter().cloned());
    let again = run(
        &doubled,
        &values(&doubled, |ph| {
            if ph == 1. {
                2.
            } else if ph == 2. {
                1.
            } else {
                ph
            }
        }),
    );
    assert_eq!(again.results[0].points.len(), 6);
    assert_eq!(again.results[0].p, r.p);
}

#[test]
fn a_variable_tied_to_the_time_of_sampling_gives_no_estimate() {
    let mut s = reactors();
    for c in &mut s {
        let late = number_of(c, "pH").unwrap() > 3.;
        c.time_min = c.time_min.map(|t| if late { t + 30. } else { t });
    }
    let r = &run(&s, &values(&s, |ph| ph)).results[0];
    assert_eq!(r.descriptive, Some(Descriptive::TimesDiffer));
    assert!(r.rho.is_none() && r.p.is_none());
}

#[test]
fn constant_missing_and_opposite_groups() {
    let mut s = reactors();
    for c in &mut s {
        c.set_extra("pH", Cell::Number(7.));
    }
    let r = &run(&s, &values(&reactors(), |ph| ph)).results[0];
    assert_eq!(r.descriptive, Some(Descriptive::ConstantVariable));

    let mut s = reactors();
    s[0].extra.clear();
    s[1].extra.clear();
    s[2].kind = "blank".into();
    s[4].phase = "light".into();
    s[6].reactor_id.clear();
    let report = run(&s, &values(&reactors(), |ph| ph));
    let why: Vec<_> = report.excluded.iter().map(|e| e.1).collect();
    use Excluded::*;
    assert_eq!(
        why,
        [NoVariable, NoVariable, Control, UnconfirmedPhase, NoUnit]
    );
    // what is left was not sampled at the same times
    assert_eq!(report.results[0].points.len(), 5);
    assert_eq!(
        report.results[0].descriptive,
        Some(Descriptive::TimesDiffer)
    );
    let four = run(&reactors()[..8], &values(&reactors()[..8], |ph| ph));
    assert_eq!(four.results[0].descriptive, Some(Descriptive::FewUnits));

    // two conditions with opposite trends are two estimates, never one
    let mut s = Vec::new();
    for condition in ["c1", "c2"] {
        for mut c in reactors() {
            c.condition_id = condition.into();
            s.push(c);
        }
    }
    let y: Vec<_> = s
        .iter()
        .map(|c| {
            let ph = number_of(c, "pH").unwrap();
            Some(if c.condition_id == "c1" { ph } else { -ph })
        })
        .collect();
    let report = run(&s, &y);
    let rho: Vec<_> = report.results.iter().map(|r| r.rho.unwrap()).collect();
    assert!((rho[0] - 1.).abs() < 1e-12 && (rho[1] + 1.).abs() < 1e-12);
    assert!(report
        .results
        .iter()
        .all(|r| r.interval.is_none() && r.points.len() == 6));
}

#[test]
fn a_variable_that_moves_inside_a_unit_is_not_a_covariate_of_units() {
    let mut s = reactors();
    s[1].set_extra("pH", Cell::Number(9.));
    let report = run(&s, &values(&reactors(), |ph| ph));
    assert_eq!(report.results[0].points.len(), 5);
    assert_eq!(report.excluded.len(), 2);
}

#[test]
fn a_text_variable_compares_its_categories() {
    let mut samples = reactors();
    for (i, s) in samples.iter_mut().enumerate() {
        // two samples per reactor: the first three reactors use one lamp
        let lamp = if i < 6 { "led" } else { "uv" };
        s.set_extra("lamp", Cell::Text(lamp.into()));
    }
    let y: Vec<Option<f64>> = (0..samples.len()).map(|i| Some(i as f64)).collect();
    let responses = [Response {
        id: "1",
        values: &y,
    }];
    let report = compare(&samples, "lamp", "", true, &responses);
    assert_eq!(report.categories, ["led", "uv"]);
    let r = &report.results[0];
    // two separated groups of three: H = 27/7 with 5 degrees of the ranks, exact p = 2 / 20
    assert!(
        (r.effect.unwrap() - 27. / 35.).abs() < 1e-12,
        "{:?}",
        r.effect
    );
    assert!((r.p.unwrap() - 0.1).abs() < 1e-12, "{:?}", r.p);
    assert!(r.rho.is_none() && r.interval.is_none());
}

#[path = "covariate_design_tests.rs"]
mod design_tests;
