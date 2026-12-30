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
