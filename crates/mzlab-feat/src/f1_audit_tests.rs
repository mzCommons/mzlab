use super::*;
use crate::quality::{Q_POINTS, Q_SHAPE, Q_SNR};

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
