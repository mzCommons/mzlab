use super::*;

fn scan(level: u8, path: &[(f64, &str, f64)], peaks: &[(f64, f64)]) -> MsnScan {
    MsnScan {
        level,
        path: Some(
            path.iter()
                .map(|(m, a, e)| (*m, a.to_string(), *e))
                .collect(),
        ),
        mz: peaks.iter().map(|p| p.0).collect(),
        it: peaks.iter().map(|p| p.1).collect(),
    }
}

/// Two infusion files read one after the other: the scans of the same path are one spectrum, the other energy is another.
#[test]
fn two_energies_are_two_spectra_and_the_scans_of_a_path_are_one() {
    let p30 = [(305.0, "cid", 30.0)];
    let p45 = [(305.0, "cid", 45.0)];
    let scans = vec![
        scan(1, &[], &[(305.1, 1e6)]),
        scan(2, &p30, &[(261.08, 1000.0), (244.06, 500.0), (200.0, 2.0)]),
        scan(2, &p30, &[(261.08, 2000.0), (244.06, 900.0), (200.0, 4.0)]),
        scan(2, &p45, &[(217.12, 800.0), (261.08, 100.0)]),
    ];
    let got = spectra_of(&scans, None);
    assert_eq!(got.len(), 2);
    let (a, b) = (&got[0], &got[1]);
    assert_eq!((a.level, a.energy, a.scans), (2, 30.0, 2));
    assert_eq!((b.level, b.energy, b.scans), (2, 45.0, 1));
    assert_eq!(a.activation, "cid");
    assert_eq!(a.precursor_mz, 305.0);
    // percent of the base peak, the peak under 0.5 % (200.0: 0.2 %) left out
    assert_eq!(a.mz.len(), 2);
    // the peaks run from low to high m/z: 244.06 at 47.5 %, 261.08 the base peak
    assert!((a.rel[1] - 100.0).abs() < 1e-9);
    assert!((a.rel[0] - 47.5).abs() < 1e-9);
    assert!(a.formulas.iter().all(Option::is_none));
    assert_eq!(b.mz.len(), 2);
    let mut o = Out::default();
    list_json(&mut o, &got);
    assert!(o.0.starts_with(
        "[{\"id\":\"305@cid30\",\"level\":2,\"activation\":\"cid\",\"collision_energy\":30"
    ));
}

#[test]
fn no_msn_scan_gives_no_spectrum() {
    assert!(spectra_of(&[scan(1, &[], &[(305.1, 1e6)])], None).is_empty());
    assert!(spectra_of(&[], None).is_empty());
}
