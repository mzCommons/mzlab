#![cfg(feature = "interp")]
//! Isotope and adduct rules of the parent/product comparison on invented spectra (#8985): see `comparability_iso.rs` for the rules.

use mzlab_feat::interp::comparability::{
    compare_pair, isotope_groups, AbsenceCause, AcquiredSpectrum, CompareParams, EnergyUnit,
    FragPeak, FragmentOutcome, SpectrumMeta,
};

fn meta(id: &str, polarity: i8) -> SpectrumMeta {
    SpectrumMeta {
        scan_id: id.into(),
        method: "hcd".into(),
        instrument: "orbitrap".into(),
        energy_unit: EnergyUnit::Nce,
        energy_value: Some(30.0),
        polarity: Some(polarity),
        precursor_mz: Some(300.0),
        precursor_charge: Some(1),
        isolation_purity: Some(0.95),
        mz_low: Some(50.0),
        mz_high: Some(400.0),
        min_rel_detectable: Some(1.0),
        filtered: false,
        missing_scan: false,
    }
}

fn peak(mz: f64, rel: f64) -> FragPeak {
    FragPeak {
        mz,
        rel,
        charge: None,
        corr_group: None,
    }
}

fn spectrum(id: &str, polarity: i8, peaks: Vec<FragPeak>) -> AcquiredSpectrum {
    AcquiredSpectrum {
        meta: meta(id, polarity),
        peaks,
    }
}

#[test]
fn isotope_peaks_are_grouped_with_the_stronger_peak_only() {
    let mut peaks = vec![
        peak(150.0, 100.0),
        peak(151.003_355, 8.0),
        peak(152.006_71, 1.0),
        peak(200.0, 5.0),
        peak(201.003_355, 50.0),
    ];
    isotope_groups(&mut peaks, 10.0);
    assert!(peaks[0].corr_group.is_some());
    assert_eq!(peaks[0].corr_group, peaks[1].corr_group);
    assert_eq!(peaks[0].corr_group, peaks[2].corr_group);
    // a stronger peak one spacing above is not an isotope of the weaker one
    assert_eq!(peaks[3].corr_group, None);
    assert_eq!(peaks[4].corr_group, None);
    // other charges are never grouped
    let mut doubly = vec![peak(150.0, 100.0), peak(151.003_355, 8.0)];
    doubly[1].charge = Some(2);
    isotope_groups(&mut doubly, 10.0);
    assert_eq!(doubly[0].corr_group, None);
    // an unusable tolerance groups nothing
    let mut none = vec![peak(150.0, 100.0), peak(151.003_355, 8.0)];
    isotope_groups(&mut none, f64::NAN);
    assert_eq!(none[1].corr_group, None);
}

#[test]
fn a_match_on_the_isotope_of_a_stronger_product_peak_is_told_as_competing() {
    // the product holds 120.0 (strong) and 121.003355, which is also where the parent ion 121.003355 should be kept
    let parent = spectrum("p", 1, vec![peak(121.003_355, 40.0)]);
    let product = spectrum("t", 1, vec![peak(120.0, 100.0), peak(121.003_355, 8.0)]);
    let r = compare_pair(&parent, &product, 0.0, &CompareParams::default());
    assert!(
        matches!(
            r.outcomes[0],
            FragmentOutcome::Retained { competing: 1, .. }
        ),
        "{:?}",
        r.outcomes
    );
    // alone, the same peak has no competing reading
    let alone = spectrum("t", 1, vec![peak(121.003_355, 8.0)]);
    let r = compare_pair(&parent, &alone, 0.0, &CompareParams::default());
    assert!(matches!(
        r.outcomes[0],
        FragmentOutcome::Retained { competing: 0, .. }
    ));
}

#[test]
fn the_adducts_follow_the_polarity() {
    // 100.0 is missing; a peak 21.981943 above it (sodium swap) is only an alternative in positive mode, one 35.976678 above (chloride) only in negative mode
    let sodium = 100.0 + 21.981_943;
    let chloride = 100.0 + 35.976_678;
    let cause = |polarity: i8, other: f64| {
        let parent = spectrum("p", polarity, vec![peak(100.0, 50.0)]);
        let product = spectrum("t", polarity, vec![peak(other, 80.0)]);
        match compare_pair(&parent, &product, 0.0, &CompareParams::default()).outcomes[0] {
            FragmentOutcome::Unobserved { cause, .. } => cause,
            ref x => panic!("{x:?}"),
        }
    };
    assert_eq!(cause(1, sodium), AbsenceCause::CompetingExplanation);
    assert_eq!(cause(-1, sodium), AbsenceCause::DiagnosticAbsent);
    assert_eq!(cause(-1, chloride), AbsenceCause::CompetingExplanation);
    assert_eq!(cause(1, chloride), AbsenceCause::DiagnosticAbsent);
}
