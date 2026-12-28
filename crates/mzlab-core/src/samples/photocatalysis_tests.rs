use super::*;

fn row(id: &'static str, phase: Phase, value: f64) -> Observation<'static> {
    Observation {
        id,
        reactor: "A",
        phase,
        measured: Some(value),
        basis: Basis::Concentration("mg/L"),
        irradiation_min: (phase == Phase::Light).then_some(10.0),
        adsorption_min: (phase == Phase::Adsorbed).then_some(30.0),
        reconstructed: false,
        reinjection: false,
    }
}

#[test]
fn independent_denominators_and_reactors() {
    let initial = row("initial", Phase::Initial, 100.0);
    let ads = row("ads", Phase::Adsorbed, 80.0);
    let light = row("light", Phase::Light, 40.0);
    let other = Observation {
        reactor: "B",
        id: "other",
        ..light
    };
    let second = Observation {
        reactor: "B",
        id: "second",
        ..initial
    };
    let repeat = Observation {
        id: "repeat",
        reinjection: true,
        ..ads
    };
    let out = reports(&[light, second, repeat, other, ads, initial]);
    assert_eq!(out[4].apparent_adsorption.as_ref().unwrap().percent, 20.0);
    let change = out[0].light_removal.as_ref().unwrap();
    assert_eq!(
        (change.baseline, change.endpoint, change.percent),
        ("ads", "light", 50.0)
    );
    assert_eq!(out[0].total_removal.as_ref().unwrap().percent, 60.0);
    assert_eq!(out[2], Report::default());
    assert!(out[3].light_removal.is_none());
    assert_eq!(out[3].total_removal.as_ref().unwrap().baseline, "second");
}

#[test]
fn no_guessed_or_incompatible_baseline() {
    let ads = row("ads", Phase::Adsorbed, 80.0);
    let light = row("light", Phase::Light, 0.0);
    for bad in [
        Observation {
            reconstructed: true,
            ..ads
        },
        Observation {
            measured: None,
            ..ads
        },
        Observation {
            measured: Some(0.0),
            ..ads
        },
        Observation {
            basis: Basis::Concentration("g/L"),
            ..ads
        },
        Observation {
            phase: Phase::ParallelDark,
            ..ads
        },
        Observation {
            phase: Phase::Adsorption,
            ..ads
        },
    ] {
        assert_eq!(reports(&[bad, light])[1], Report::default());
    }
    assert_eq!(
        reports(&[
            ads,
            light,
            Observation {
                id: "duplicate",
                ..ads
            }
        ])[1],
        Report::default()
    );
    assert_eq!(
        reports(&[ads, light])[1]
            .light_removal
            .as_ref()
            .unwrap()
            .percent,
        100.0
    );
}

#[test]
fn dark_only_signal_loss_is_relative() {
    let mut rows = [
        row("start", Phase::Initial, 100.0),
        row("ads", Phase::Adsorbed, 80.0),
        row("control", Phase::ParallelDark, 40.0),
    ];
    for r in &mut rows {
        r.basis = Basis::RelativeSignal;
    }
    let out = reports(&rows);
    assert_eq!(
        out[1].apparent_adsorption.as_ref().unwrap().basis,
        Basis::RelativeSignal
    );
    assert!(out
        .iter()
        .all(|r| r.light_removal.is_none() && r.total_removal.is_none()));
}
