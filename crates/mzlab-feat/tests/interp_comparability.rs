#![cfg(feature = "interp")]
//! Synthetic paired-acquisition tests for `interp::comparability` (#8985).
//! Invented m/z and metadata values only.

use mzlab_feat::interp::comparability::{
    assess_comparability, compare_pair, replicate_consensus, AbsenceCause, AcquiredSpectrum,
    Comparability, CompareParams, EnergyUnit, FragPeak, FragmentOutcome, Reason,
    ReplicateConsensus, SpectrumMeta, COMPETING_ADDUCT_DELTAS,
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
    assert!(matches!(
        compare_pair(&parent, &tp_mixed, 15.9949, &params).outcomes[2],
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
fn unknown_purity_and_nonfinite_metadata_never_establish_diagnostic_absence() {
    let params = CompareParams::default();
    let parent = AcquiredSpectrum {
        meta: meta("p1", "HCD", EnergyUnit::Nce, Some(30.0)),
        peaks: vec![peak(180.0, 50.0, Some(1), None)],
    };

    let mut no_purity = meta("t_np", "HCD", EnergyUnit::Nce, Some(30.0));
    no_purity.isolation_purity = None;
    let r_np = compare_pair(
        &parent,
        &AcquiredSpectrum {
            meta: no_purity,
            peaks: vec![],
        },
        0.0,
        &params,
    );
    assert!(matches!(
        r_np.comparability,
        Comparability::Unassessable(ref reasons) if reasons.contains(&Reason::MissingIsolationPurity)
    ));
    assert_eq!(r_np.counts.diagnostic_absent_peaks, 0);

    let nan_energy = meta("t_ne", "HCD", EnergyUnit::Nce, Some(f64::NAN));
    let r_ne = compare_pair(
        &parent,
        &AcquiredSpectrum {
            meta: nan_energy,
            peaks: vec![],
        },
        0.0,
        &params,
    );
    assert!(matches!(
        r_ne.comparability,
        Comparability::Unassessable(ref reasons) if reasons.contains(&Reason::MissingEnergy)
    ));
    assert_eq!(r_ne.counts.diagnostic_absent_peaks, 0);

    let mut nan_det = meta("t_nd", "HCD", EnergyUnit::Nce, Some(30.0));
    nan_det.min_rel_detectable = Some(f64::INFINITY);
    let r_nd = compare_pair(
        &parent,
        &AcquiredSpectrum {
            meta: nan_det,
            peaks: vec![],
        },
        0.0,
        &params,
    );
    assert!(matches!(
        r_nd.outcomes[0],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::UnknownDetectability,
            ..
        }
    ));
    assert_eq!(r_nd.counts.diagnostic_absent_peaks, 0);

    let mut bad_range = meta("t_br", "HCD", EnergyUnit::Nce, Some(30.0));
    bad_range.mz_low = Some(f64::NAN);
    let r_br = compare_pair(
        &parent,
        &AcquiredSpectrum {
            meta: bad_range,
            peaks: vec![],
        },
        0.0,
        &params,
    );
    assert!(matches!(
        r_br.outcomes[0],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::UnknownDetectability,
            ..
        }
    ));
}

fn hcd_pair(
    parent_peaks: Vec<FragPeak>,
    tp_scan: &str,
    tp_peaks: Vec<FragPeak>,
) -> mzlab_feat::interp::comparability::PairReport {
    compare_pair(
        &AcquiredSpectrum {
            meta: meta("p1", "HCD", EnergyUnit::Nce, Some(30.0)),
            peaks: parent_peaks,
        },
        &AcquiredSpectrum {
            meta: meta(tp_scan, "HCD", EnergyUnit::Nce, Some(30.0)),
            peaks: tp_peaks,
        },
        0.0,
        &CompareParams::default(),
    )
}

#[test]
fn replicate_consensus_requires_distinct_comparable_scans() {
    let params = CompareParams::default();
    let order_a = vec![
        peak(f64::NAN, 20.0, Some(1), None),
        peak(180.0, 50.0, Some(1), None),
        peak(220.0, 50.0, Some(1), None),
    ];
    let order_b = vec![
        peak(220.0, 50.0, Some(1), None),
        peak(180.0, 50.0, Some(1), None),
    ];
    let r1 = hcd_pair(
        order_a.clone(),
        "t_rep1",
        vec![peak(220.0, 40.0, Some(1), None)],
    );
    let r1_dup = hcd_pair(
        order_b.clone(),
        "t_rep1",
        vec![peak(220.0, 40.0, Some(1), None)],
    );
    assert_eq!(
        replicate_consensus(std::slice::from_ref(&r1), 180.0, Some(1), &params),
        ReplicateConsensus::Unassessable
    );
    assert_eq!(
        replicate_consensus(&[r1.clone(), r1_dup], 180.0, Some(1), &params),
        ReplicateConsensus::Unassessable
    );
    let r2 = hcd_pair(order_b, "t_rep2", vec![peak(220.0, 42.0, Some(1), None)]);
    assert_eq!(
        replicate_consensus(&[r1.clone(), r2.clone()], 180.0, Some(1), &params),
        ReplicateConsensus::ConsistentDiagnosticAbsent
    );
    assert_eq!(
        replicate_consensus(&[r1, r2], 220.0, Some(1), &params),
        ReplicateConsensus::ConsistentObserved
    );
}

#[test]
fn replicate_consensus_ignores_incomparable_and_preserves_disagreement() {
    let params = CompareParams::default();
    let parent = vec![peak(180.0, 50.0, Some(1), None)];
    let r_incomp = compare_pair(
        &AcquiredSpectrum {
            meta: meta("p1", "HCD", EnergyUnit::Nce, Some(30.0)),
            peaks: parent.clone(),
        },
        &AcquiredSpectrum {
            meta: meta("t_bad", "CID", EnergyUnit::Ev, Some(30.0)),
            peaks: vec![peak(180.0, 60.0, Some(1), None)],
        },
        0.0,
        &params,
    );
    assert_eq!(
        replicate_consensus(&[r_incomp], 180.0, Some(1), &params),
        ReplicateConsensus::Unassessable
    );
    let target = &parent[0];
    let consensus = |reports: &[_]| replicate_consensus(reports, target.mz, target.charge, &params);
    let absent = hcd_pair(parent.clone(), "repeat", vec![]);
    let observed = hcd_pair(parent.clone(), "repeat", parent.clone());
    let unrelated = hcd_pair(vec![], "repeat", parent.clone());
    assert_eq!(
        consensus(&[unrelated, observed.clone()]),
        ReplicateConsensus::ConsistentObserved
    );
    for pair in [[absent.clone(), observed.clone()], [observed, absent]] {
        assert_eq!(consensus(&pair), ReplicateConsensus::Disagreement);
    }

    let r_abs = hcd_pair(parent.clone(), "t_abs", vec![]);
    let r_obs = hcd_pair(parent, "t_obs", vec![peak(180.0001, 45.0, Some(1), None)]);
    assert_eq!(
        replicate_consensus(&[r_abs, r_obs], 180.0, Some(1), &params),
        ReplicateConsensus::Disagreement
    );
}

#[test]
fn charge_aware_shifts_and_competing_adduct_explanations() {
    let params = CompareParams::default();
    let mut p_meta = meta("p2", "HCD", EnergyUnit::Nce, Some(30.0));
    p_meta.precursor_charge = Some(2);
    let mut t_meta = meta("t2", "HCD", EnergyUnit::Nce, Some(30.0));
    t_meta.precursor_charge = Some(2);

    // z=2 fragment at 150.0 with +15.9949 Da oxidation shifts by +7.99745 m/z.
    let parent = AcquiredSpectrum {
        meta: p_meta,
        peaks: vec![
            peak(150.0, 60.0, Some(2), None),
            peak(180.0, 50.0, Some(1), None),
        ],
    };
    let tp = AcquiredSpectrum {
        meta: t_meta,
        peaks: vec![
            peak(150.0 + 15.9949 / 2.0, 55.0, Some(2), None),
            // Competing Na/H adduct swap explanation for peak at 180.0 (z=1).
            peak(180.0 + COMPETING_ADDUCT_DELTAS[0], 45.0, Some(1), None),
        ],
    };
    let rep = compare_pair(&parent, &tp, 15.9949, &params);
    assert!(matches!(
        rep.outcomes[0],
        FragmentOutcome::Shifted { delta_mz, .. } if (delta_mz - 15.9949 / 2.0).abs() < 1e-6
    ));
    assert!(matches!(
        rep.outcomes[1],
        FragmentOutcome::Unobserved {
            cause: AbsenceCause::CompetingExplanation,
            ..
        }
    ));
    assert_eq!(rep.counts.diagnostic_absent_peaks, 0);
}

#[test]
fn invalid_polarity_and_zero_charge_do_not_define_matching_strata() {
    let params = CompareParams::default();
    let mut parent = meta("parent", "CID", EnergyUnit::Ev, Some(20.0));
    let mut product = meta("product", "CID", EnergyUnit::Ev, Some(20.0));
    for sign in [-1, 1] {
        parent.polarity = Some(sign);
        product.polarity = Some(sign);
        assert_eq!(
            assess_comparability(&parent, &product, &params),
            Comparability::Comparable
        );
    }
    for invalid in [-2, 0, 2] {
        product.polarity = Some(invalid);
        for first in [Some(1), Some(invalid)] {
            parent.polarity = first;
            for (a, b) in [(&parent, &product), (&product, &parent)] {
                assert_eq!(
                    assess_comparability(a, b, &params),
                    Comparability::Unassessable(vec![Reason::MissingPolarity])
                );
            }
        }
    }
    parent.polarity = Some(1);
    product.polarity = Some(1);
    for (a, b) in [(0, 1), (1, 0), (0, 0)] {
        parent.precursor_charge = Some(a);
        product.precursor_charge = Some(b);
        assert_eq!(
            assess_comparability(&parent, &product, &params),
            Comparability::Unassessable(vec![Reason::MissingCharge])
        );
    }
}

#[test]
fn invalid_search_tolerance_cannot_establish_diagnostic_absence() {
    let source = meta("source", "HCD", EnergyUnit::Nce, Some(30.0));
    let fragment = peak(source.precursor_mz.unwrap() / 2., 50., Some(1), None);
    let parent = AcquiredSpectrum {
        meta: source,
        peaks: vec![fragment],
    };
    let mut product = parent.clone();
    product.meta.scan_id = "product".into();
    let exact = CompareParams {
        tol_ppm: 0.,
        ..Default::default()
    };
    assert_eq!(
        compare_pair(&parent, &product, 0., &exact)
            .counts
            .retained_peaks,
        1
    );
    for tol_ppm in [-1., f64::NAN, f64::INFINITY] {
        let params = CompareParams {
            tol_ppm,
            ..Default::default()
        };
        let report = compare_pair(&parent, &product, 0., &params);
        assert_eq!(report.counts.diagnostic_absent_peaks, 0);
        assert!(matches!(
            report.outcomes.as_slice(),
            [FragmentOutcome::Unobserved {
                cause: AbsenceCause::UnknownDetectability,
                ..
            }]
        ));
    }
}

#[test]
fn invalid_purity_threshold_cannot_establish_diagnostic_absence() {
    let mut source = meta("source", "HCD", EnergyUnit::Nce, Some(30.0));
    source.isolation_purity = Some(1.);
    let fragment = peak(source.precursor_mz.unwrap() / 2., 50., Some(1), None);
    let parent = AcquiredSpectrum {
        meta: source,
        peaks: vec![fragment],
    };
    let mut product = parent.clone();
    product.meta.scan_id = "product".into();
    product.peaks.clear();
    for purity in [0., 1.] {
        product.meta.isolation_purity = Some(purity);
        let compare = |min_isolation_purity| {
            let params = CompareParams {
                min_isolation_purity,
                ..Default::default()
            };
            compare_pair(&parent, &product, 0., &params)
        };
        assert_eq!(compare(purity).counts.diagnostic_absent_peaks, 1);
        for threshold in [f64::NEG_INFINITY, -1., f64::NAN, 1.1, f64::INFINITY] {
            let report = compare(threshold);
            assert_eq!(
                report.comparability,
                Comparability::Unassessable(vec![Reason::MissingIsolationPurity])
            );
            assert_eq!(report.counts.diagnostic_absent_peaks, 0);
        }
    }
}
