//! Invented spectra of a precursor at m/z 301.1000 (charge 1).

use super::*;

const PREC: f64 = 301.1;

fn window(from: f64, to: f64, charge: u32) -> Isolation {
    Isolation {
        prec: PREC,
        lo: PREC + from,
        hi: PREC + to,
        charge,
    }
}

fn run(peaks: &[(f64, f64)], w: Isolation) -> Option<(Vec<(f64, f64)>, Isotopes)> {
    let (mz, it): (Vec<f64>, Vec<f64>) = peaks.iter().copied().unzip();
    let (m, i, found) = join(&mz, &it, w, FragTol::ppm(10.0))?;
    Some((m.into_iter().zip(i).collect(), found))
}

#[test]
fn a_window_on_m_alone_leaves_the_spectrum() {
    let peaks = [(100.05, 100.0), (101.05336, 5.0)];
    assert_eq!(run(&peaks, window(-0.75, 0.75, 1)), None);
    assert_eq!(run(&peaks, window(-1.0, 1.0, 1)), None);
}

#[test]
fn a_scan_of_m1_gets_back_the_fragments_of_m() {
    // a fragment of a third of the mass keeps the heavy atom about one time in three
    let peaks = [
        (100.05, 60.0),
        (101.05336, 30.0),
        (240.08, 20.0),
        (241.08335, 70.0),
    ];
    let (p, found) = run(&peaks, window(0.25, 1.75, 1)).unwrap();
    assert_eq!(p, vec![(100.05, 90.0), (240.08, 90.0)]);
    assert_eq!((found.isolated, found.mono), (1, false));
    assert!((found.joined - 100.0 / 180.0).abs() < 1e-9);
}

#[test]
fn a_hydrogen_is_no_isotope() {
    let peaks = [(100.05, 60.0), (101.05783, 30.0)];
    let (p, found) = run(&peaks, window(0.25, 1.75, 1)).unwrap();
    assert_eq!(p.len(), 2);
    assert_eq!(found.joined, 0.0);
}

#[test]
fn a_weak_peak_does_not_take_a_strong_one() {
    // 101.05336 is a fragment of its own: no isotope of a peak so weak can be so strong
    let peaks = [(100.05, 2.0), (101.05336, 100.0)];
    let (p, _) = run(&peaks, window(0.25, 1.75, 1)).unwrap();
    assert_eq!(p.len(), 2);
    // with M in the window an isotope peak has its natural abundance at most
    let peaks = [(100.05, 60.0), (101.05336, 30.0)];
    let (p, found) = run(&peaks, window(-0.75, 1.75, 1)).unwrap();
    assert_eq!(p.len(), 2);
    assert!(found.mono);
    let peaks = [(100.05, 100.0), (101.05336, 6.0)];
    let (p, _) = run(&peaks, window(-0.75, 1.75, 1)).unwrap();
    assert_eq!(p, vec![(100.05, 106.0)]);
}

#[test]
fn m2_joins_a_heavy_atom_and_two_carbons() {
    let peaks = [
        (100.05, 50.0),
        (101.05336, 20.0),
        (102.05671, 5.0),
        (180.02, 40.0),
        (182.01705, 90.0),
    ];
    let (p, found) = run(&peaks, window(1.25, 2.75, 1)).unwrap();
    assert_eq!(p, vec![(100.05, 75.0), (180.02, 130.0)]);
    assert_eq!(found.isolated, 2);
    // out of reach of a window on M+1
    let (p, _) = run(&peaks, window(0.25, 1.75, 1)).unwrap();
    assert_eq!(p.len(), 4);
}

#[test]
fn a_double_charge_has_its_isotopes_at_half_steps() {
    let peaks = [(150.05, 60.0), (150.55168, 30.0)];
    let (p, found) = run(&peaks, window(0.25, 0.75, 2)).unwrap();
    assert_eq!(p, vec![(150.05, 90.0)]);
    assert_eq!(found.isolated, 1);
    assert_eq!(run(&peaks, window(-0.25, 0.25, 2)), None);
}

#[test]
fn unit_resolution_and_the_precursor_region_are_left_alone() {
    let (mz, it) = ([100.05, 101.05336], [60.0, 30.0]);
    let w = window(0.25, 1.75, 1);
    assert_eq!(join(&mz, &it, w, FragTol::from(0.5)), None);
    let peaks = [(300.0, 60.0), (301.1, 50.0), (302.10336, 40.0)];
    let (p, found) = run(&peaks, w).unwrap();
    assert_eq!((p.len(), found.joined), (3, 0.0));
}

#[test]
fn bad_numbers_are_no_panic() {
    let w = window(0.25, 1.75, 1);
    let (m, i, found) = join(&[f64::NAN, -1.0], &[1.0, 2.0], w, FragTol::from(0.01)).unwrap();
    assert_eq!((m.len(), i.len(), found.joined), (0, 0, 0.0));
    let nan = Isolation {
        prec: f64::NAN,
        ..w
    };
    assert_eq!(join(&[1.0], &[1.0], nan, FragTol::from(0.01)), None);
}
