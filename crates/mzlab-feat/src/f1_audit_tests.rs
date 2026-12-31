use super::*;
use crate::quality::{Q_POINTS, Q_SHAPE, Q_SNR, REASON_BROAD};

fn peak(file: usize, time: f64) -> Observation {
    Observation {
        file,
        experiment: 1,
        minutes: Some(time),
        retention: 2.,
        reasons: 0,
    }
}

#[test]
fn one_bad_injection_preserves_both_the_warning_and_the_supported_pair() {
    let a = peak(1, 1.);
    let b = Observation {
        reasons: REASON_BROAD,
        ..peak(2, 2.)
    };
    let c = Observation {
        reasons: Q_POINTS | Q_SHAPE | Q_SNR,
        ..peak(3, 3.)
    };
    for cells in [
        [a, b, c],
        [a, c, b],
        [b, a, c],
        [b, c, a],
        [c, a, b],
        [c, b, a],
    ] {
        let result = compare(&cells, 0.05);
        assert!(result.aggregate_fails);
        assert_eq!(result.original_flags, c.reasons | REASON_BROAD);
        assert_eq!(result.supported_files, [1, 2]);
        assert!(result.distinct_times);
    }
    assert!(!compare(&[b], 0.05).aggregate_fails);
    assert_eq!(compare(&[b], 0.05).supported_files, [2]);
}

#[test]
fn unrelated_observations_cannot_supply_a_second_time() {
    let a = peak(1, 1.);
    let b = peak(2, 2.);
    for other in [
        peak(2, 1.),
        peak(1, 2.),
        peak(2, 0.),
        Observation { experiment: 2, ..b },
        Observation { minutes: None, ..b },
        Observation {
            retention: 2.2,
            ..b
        },
        Observation {
            reasons: Q_SHAPE,
            ..b
        },
    ] {
        assert!(!compare(&[a, other], 0.05).distinct_times);
    }
}

#[test]
fn warnings_retain_the_source_even_when_a_control_has_no_treatment_time() {
    let broad = Observation {
        reasons: REASON_BROAD,
        ..peak(3, 1.)
    };
    let control = Observation {
        minutes: None,
        reasons: Q_SNR,
        ..peak(1, 0.)
    };
    let other = Observation {
        experiment: 2,
        reasons: Q_POINTS | Q_SHAPE,
        ..peak(1, 1.)
    };
    let mut cells = [other, broad, control, other, peak(4, 2.)];
    let result = compare(&cells, 0.05);
    assert_eq!(
        result.warnings,
        [
            Warning {
                experiment: 1,
                file: 1,
                reasons: Q_SNR
            },
            Warning {
                experiment: 1,
                file: 3,
                reasons: REASON_BROAD
            },
            Warning {
                experiment: 2,
                file: 1,
                reasons: Q_POINTS | Q_SHAPE
            },
        ]
    );
    assert_eq!(
        result.original_flags,
        REASON_BROAD | Q_SNR | Q_POINTS | Q_SHAPE
    );
    assert!(result.aggregate_fails);
    assert_eq!(result.supported_files, [3, 4]);
    assert!(result.distinct_times);
    cells.reverse();
    assert_eq!(result, compare(&cells, 0.05));
}

#[test]
fn original_recipe_and_cell_scores_explain_each_stored_bit() {
    let recipe = crate::quality::QParams {
        min_shape: 0.75,
        min_snr: 8.,
        min_points: 9,
        ..Default::default()
    };
    let mask = Q_SHAPE | Q_SNR | Q_POINTS | REASON_BROAD | 0x80;
    let f = FileFeatures {
        qreason: vec![0, mask],
        shape: vec![1., 0.75],
        snr: vec![12., 6.],
        npts: vec![11, 0],
        ..Default::default()
    };
    let details = explain(7, 3, &f, 1, &recipe).unwrap();
    assert!(details
        .iter()
        .all(|d| (d.row, d.file, d.feature) == (7, 3, 1)));
    assert_eq!(
        details
            .iter()
            .map(|d| (d.reason, d.value, d.minimum))
            .collect::<Vec<_>>(),
        [
            (Q_SHAPE, Some(0.75), Some(0.75)),
            (Q_SNR, Some(6.), Some(8.)),
            (Q_POINTS, Some(0.), Some(9.)),
            (REASON_BROAD, None, None),
            (0x80, None, None),
        ]
    );
    assert_eq!(explain(7, 3, &f, 0, &recipe), Some(vec![]));
    assert_eq!(explain(7, 3, &f, 2, &recipe), None);
}

#[test]
fn missing_and_nonfinite_scores_keep_their_reasons() {
    let f = FileFeatures {
        qreason: vec![Q_SNR | Q_SHAPE],
        snr: vec![f32::NAN],
        ..Default::default()
    };
    let details = explain(0, 0, &f, 0, &Default::default()).unwrap();
    assert_eq!(details.len(), 2);
    assert!(details
        .iter()
        .all(|d| d.value.is_none() && d.minimum.is_some()));
}

/// Simulated rows (#9069): each is a product or not by construction. The flags are chosen by hand, so the table says what
/// each rule does with a kind of row, never how often real data hold that kind.
fn simulated() -> Vec<(&'static str, bool, Vec<Observation>)> {
    let flagged = |file, time, reasons| Observation {
        reasons,
        ..peak(file, time)
    };
    let blank = Observation {
        minutes: None,
        ..peak(9, 0.)
    };
    vec![
        (
            "two good peaks and a weak malformed injection",
            true,
            vec![peak(1, 1.), peak(2, 2.), flagged(3, 4., Q_SHAPE | Q_SNR)],
        ),
        (
            "weak transient, good at one time",
            true,
            vec![peak(1, 1.), flagged(2, 2., Q_SNR)],
        ),
        (
            "asymmetric at every time",
            true,
            vec![flagged(1, 1., Q_SHAPE), flagged(2, 2., Q_SHAPE)],
        ),
        (
            "truncated once",
            true,
            vec![peak(1, 1.), peak(2, 2.), flagged(3, 4., Q_POINTS)],
        ),
        (
            "broad at every time",
            true,
            vec![flagged(1, 1., REASON_BROAD), flagged(2, 2., REASON_BROAD)],
        ),
        (
            "also in the blank",
            false,
            vec![peak(1, 1.), peak(2, 2.), blank],
        ),
        ("one clean spike", false, vec![peak(1, 1.)]),
        (
            "one spike of few points",
            false,
            vec![flagged(1, 1., Q_POINTS)],
        ),
        ("spike reinjected", false, vec![peak(1, 1.), peak(2, 1.)]),
        (
            "two experiments at different times",
            false,
            vec![
                peak(1, 1.),
                Observation {
                    experiment: 2,
                    ..peak(2, 2.)
                },
            ],
        ),
        (
            "two compounds at different retention",
            false,
            vec![
                peak(1, 1.),
                Observation {
                    retention: 2.4,
                    ..peak(2, 2.)
                },
            ],
        ),
    ]
}

#[test]
fn simulated_rows_show_what_each_rule_keeps_and_what_it_lets_through() {
    // Current OR, one good treated peak, two distinct times; rows are kept or not in that order.
    let rules = |c: &Comparison| {
        [
            !c.aggregate_fails,
            !c.supported_files.is_empty(),
            c.distinct_times,
        ]
    };
    let mut kept = [[0; 3]; 2];
    for (name, product, cells) in simulated() {
        let got = rules(&compare(&cells, 0.05));
        let want = match name {
            "two good peaks and a weak malformed injection" | "truncated once" => {
                [false, true, true]
            }
            "weak transient, good at one time" => [false, true, false],
            "asymmetric at every time" | "one spike of few points" => [false, false, false],
            "broad at every time" | "also in the blank" => [true, true, true],
            _ => [true, true, false],
        };
        assert_eq!(got, want, "{name}");
        for (rule, keeps) in got.into_iter().enumerate() {
            kept[usize::from(!product)][rule] += u32::from(keeps);
        }
    }
    // Of 5 products and of 6 rows that are not.
    assert_eq!(kept, [[1, 4, 3], [5, 5, 1]]);
}
