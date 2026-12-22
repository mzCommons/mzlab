use super::*;

// Synthetic ion C10H12N2O+H (invented, not a measured value): the pattern comes from the engine itself.
fn pattern(f: &str, z: i32) -> Vec<(f64, f64)> {
    let c: Counts = parse_formula_lenient(f)
        .into_iter()
        .map(|(e, n)| (e, n as i64))
        .collect();
    mzlab_core::isoscore::fine_pattern(&c, z, 1.0)
        .unwrap()
        .iter()
        .map(|p| (p.mz, p.rel))
        .collect()
}

fn q<'a>(ms1: &'a [(f64, f64)], formulas: &'a [&'a str], hr: bool) -> Query<'a> {
    Query {
        precursor: ms1.first().map_or(0.0, |p| p.0),
        window: Some((ms1[0].0 - 1.0, ms1[0].0 + 1.5)),
        ms1,
        formulas,
        charge: 1,
        hr,
    }
}

#[test]
fn clean_pattern_is_pure_and_scores_high() {
    let ms1 = pattern("C10H13N2O", 1);
    let c = run(&q(&ms1, &["C10H13N2O"], true));
    assert!(c.purity.unwrap() > 0.0);
    assert!(c.isotopes[0].score.unwrap() > 0.9, "{:?}", c.isotopes);
}

#[test]
fn co_isolated_ion_is_chimeric() {
    let mut ms1 = pattern("C10H13N2O", 1);
    let p = ms1[0].0;
    ms1.push((p + 0.4, 5000.0));
    let c = run(&Query {
        precursor: p,
        window: Some((p - 1.0, p + 1.0)),
        ms1: &ms1,
        formulas: &[],
        charge: 1,
        hr: false,
    });
    assert!(c.chimeric && c.purity.unwrap() < 0.8);
}

#[test]
fn low_resolution_and_bad_formula_give_no_score() {
    let ms1 = pattern("C10H13N2O", 1);
    assert_eq!(run(&q(&ms1, &["C10H13N2O"], false)).isotopes[0].score, None);
    assert!(run(&q(&ms1, &["?"], true)).isotopes[0].error.is_some());
}

#[test]
fn no_peaks_in_window_is_chimeric_without_purity() {
    let ms1 = [(100.0, 1.0)];
    let c = run(&Query {
        precursor: 500.0,
        window: None,
        ms1: &ms1,
        formulas: &[],
        charge: 1,
        hr: true,
    });
    assert_eq!(c.purity, None);
    assert!(c.chimeric);
}

/// The isotope peaks inside the window are the precursor itself, at the spacing of its charge.
#[test]
fn isotopes_in_the_window_are_not_co_isolated() {
    for charge in [1, 2] {
        let step = 1.00335 / f64::from(charge);
        let ms1 = [
            (600.3, 100.0),
            (600.3 + step, 60.0),
            (600.3 + 2.0 * step, 20.0),
        ];
        let ask = |ms1: &[(f64, f64)], charge| {
            let c = run(&Query {
                precursor: 600.3,
                window: Some((598.0, 602.6)),
                ms1,
                formulas: &[],
                charge,
                hr: true,
            });
            c.purity.unwrap()
        };
        assert_eq!(ask(&ms1, charge), 1.0);
        let other = [ms1[0], ms1[1], ms1[2], (601.1, 180.0)];
        assert_eq!(ask(&other, charge), 0.5);
    }
}
