#![cfg(feature = "interp")]
//! Synthetic paired-acquisition tests for `interp::comparability` (#8985).
//! Invented m/z and metadata values only.

use mzlab_feat::interp::comparability::{
    assess_comparability, compare_pair, replicate_consensus, AbsenceCause, AcquiredSpectrum,
    Comparability, CompareParams, EnergyUnit, FragPeak, FragmentOutcome, Reason,
    ReplicateConsensus, SpectrumMeta,
};

fn meta(scan_id: &str, method: &str, unit: EnergyUnit, energy: Option<f64>) -> SpectrumMeta {
    SpectrumMeta {
        scan_id: scan_id.into(),
        method: method.into(),
        instrument: "SynthOrbitrap".into(),
        energy_unit: unit,
        energy_value: energy,
        polarity: Some(1),
        precursor_mz: Some(300.1),
        precursor_charge: Some(1),
        isolation_purity: Some(0.95),
        mz_low: Some(60.0),
        mz_high: Some(320.0),
        min_rel_detectable: Some(5.0),
        filtered: false,
        missing_scan: false,
    }
}

fn peak(mz: f64, rel: f64, charge: Option<u8>, corr_group: Option<u32>) -> FragPeak {
    FragPeak {
        mz,
        rel,
        charge,
        corr_group,
    }
}

#[test]
fn paired_matched_hcd_classifies_retained_shifted_and_diagnostic_absent_without_double_counting() {
    let parent = AcquiredSpectrum {
        meta: meta("scan:10", "HCD", EnergyUnit::Nce, Some(30.0)),
        peaks: vec![
            // Retained peak with correlated isotope sibling in group 1.
            peak(100.0, 80.0, Some(1), Some(1)),
            peak(101.00335, 10.0, Some(1), Some(1)),
            // Shifted peak (+15.9949 Da) with competing hit nearby.
            peak(150.0, 60.0, Some(1), None),
            // Diagnostic absent peak: in window, adequate detectability, clean isolation.
            peak(200.0, 40.0, Some(1), None),
        ],
    };
    let tp = AcquiredSpectrum {
        meta: meta("scan:20", "HCD", EnergyUnit::Nce, Some(30.0)),
        peaks: vec![
            peak(100.0002, 75.0, Some(1), Some(1)),
            peak(101.0036, 9.0, Some(1), Some(1)),
            peak(165.9949, 55.0, Some(1), None),
            peak(165.9956, 12.0, Some(1), None),
        ],
    };
    let rep = compare_pair(&parent, &tp, 15.9949, &CompareParams::default());
    assert_eq!(rep.parent_scan_id, "scan:10");
    assert_eq!(rep.tp_scan_id, "scan:20");
    assert_eq!(rep.comparability, Comparability::Comparable);
    assert_eq!(rep.counts.retained_peaks, 2);
    assert_eq!(rep.counts.retained_groups, 1);
    assert_eq!(rep.counts.shifted_peaks, 1);
    assert_eq!(rep.counts.shifted_groups, 1);
    assert_eq!(rep.counts.diagnostic_absent_peaks, 1);
    assert_eq!(rep.counts.diagnostic_absent_groups, 1);
    assert!(matches!(
        rep.outcomes[2],
        FragmentOutcome::Shifted { competing: 1, .. }
    ));
    assert!(matches!(
        rep.outcomes[3],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::DiagnosticAbsent,
            ..
        }
    ));
}

#[test]
fn never_equates_ev_with_nce_and_flags_strata_mismatches() {
    let p = CompareParams::default();
    let ev = meta("s1", "HCD", EnergyUnit::Ev, Some(30.0));
    let nce = meta("s2", "HCD", EnergyUnit::Nce, Some(30.0));
    assert_eq!(
        assess_comparability(&ev, &nce, &p),
        Comparability::Incomparable(vec![Reason::EnergyUnitMismatch])
    );

    let cid = meta("s3", "CID", EnergyUnit::Ev, Some(30.0));
    assert_eq!(
        assess_comparability(&ev, &cid, &p),
        Comparability::Incomparable(vec![Reason::MethodMismatch])
    );

    let mut other_inst = ev.clone();
    other_inst.instrument = "SynthQTOF".into();
    assert_eq!(
        assess_comparability(&ev, &other_inst, &p),
        Comparability::Incomparable(vec![Reason::InstrumentMismatch])
    );

    let mut high_e = ev.clone();
    high_e.energy_value = Some(50.0);
    assert_eq!(
        assess_comparability(&ev, &high_e, &p),
        Comparability::Incomparable(vec![Reason::EnergyMismatch])
    );
}

#[test]
fn distinguishes_low_mass_cutoff_out_of_window_low_signal_missing_filtered_and_mixed() {
    let params = CompareParams::default();
    let parent = AcquiredSpectrum {
        meta: meta("p1", "CID", EnergyUnit::Ev, Some(25.0)),
        peaks: vec![
            peak(45.0, 50.0, Some(1), None),
            peak(350.0, 50.0, Some(1), None),
            peak(120.0, 2.0, Some(1), None),
        ],
    };
    let tp_ok = AcquiredSpectrum {
        meta: meta("t1", "CID", EnergyUnit::Ev, Some(25.0)),
        peaks: vec![],
    };
    let r = compare_pair(&parent, &tp_ok, 15.9949, &params);
    assert_eq!(r.counts.diagnostic_absent_peaks, 0);
    assert_eq!(r.counts.non_diagnostic_unobserved, 3);
    assert!(matches!(
        r.outcomes[0],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::LowMassCutoff,
            ..
        }
    ));
    assert!(matches!(
        r.outcomes[1],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::OutOfWindow,
            ..
        }
    ));
    assert!(matches!(
        r.outcomes[2],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::LowSignal,
            ..
        }
    ));

    let mut tp_mixed = tp_ok.clone();
    tp_mixed.meta.isolation_purity = Some(0.4);
    let r_mixed = compare_pair(&parent, &tp_mixed, 15.9949, &params);
    assert!(matches!(
        r_mixed.outcomes[2],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::MixedPrecursor,
            ..
        }
    ));

    let mut tp_filt = tp_ok.clone();
    tp_filt.meta.filtered = true;
    assert!(matches!(
        compare_pair(&parent, &tp_filt, 15.9949, &params).outcomes[2],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::FilteredSpectrum,
            ..
        }
    ));

    let mut tp_miss = tp_ok;
    tp_miss.meta.missing_scan = true;
    assert!(matches!(
        compare_pair(&parent, &tp_miss, 15.9949, &params).outcomes[2],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::MissingScan,
            ..
        }
    ));
}

#[test]
fn missing_metadata_is_unassessable_and_replicate_disagreement_is_preserved() {
    let params = CompareParams::default();
    let parent = AcquiredSpectrum {
        meta: meta("p1", "HCD", EnergyUnit::Nce, Some(30.0)),
        peaks: vec![peak(180.0, 50.0, Some(1), None)],
    };
    let mut tp_unknown = meta("t_u", "", EnergyUnit::Unknown, None);
    tp_unknown.min_rel_detectable = None;
    let r_u = compare_pair(
        &parent,
        &AcquiredSpectrum {
            meta: tp_unknown,
            peaks: vec![],
        },
        0.0,
        &params,
    );
    assert!(matches!(r_u.comparability, Comparability::Unassessable(_)));
    assert!(matches!(
        r_u.outcomes[0],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::UnassessableAcquisition,
            ..
        }
    ));
    assert_eq!(
        replicate_consensus(&[r_u], 0),
        ReplicateConsensus::Unassessable
    );

    let r_obs = compare_pair(
        &parent,
        &AcquiredSpectrum {
            meta: meta("t_rep1", "HCD", EnergyUnit::Nce, Some(30.0)),
            peaks: vec![peak(180.0001, 45.0, Some(1), None)],
        },
        0.0,
        &params,
    );
    let r_abs = compare_pair(
        &parent,
        &AcquiredSpectrum {
            meta: meta("t_rep2", "HCD", EnergyUnit::Nce, Some(30.0)),
            peaks: vec![],
        },
        0.0,
        &params,
    );
    assert_eq!(
        replicate_consensus(&[r_obs, r_abs.clone()], 0),
        ReplicateConsensus::Disagreement
    );
    assert_eq!(
        replicate_consensus(&[r_abs], 0),
        ReplicateConsensus::ConsistentDiagnosticAbsent
    );
}
