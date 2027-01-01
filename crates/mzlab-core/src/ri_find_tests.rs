use super::{alkane_like, alkane_like_above_57, find, Candidate};
use crate::ri::Method;

/// An invented EI spectrum of the n-alkane of `n` carbons; `m` = the molecular ion is visible.
fn alkane(n: u32, m: bool) -> Vec<(f64, f64)> {
    let mut v = vec![
        (41.0, 30.0),
        (43.0, 95.0),
        (55.0, 20.0),
        (57.0, 100.0),
        (69.0, 8.0),
        (71.0, 60.0),
        (85.0, 40.0),
        (99.0, 12.0),
    ];
    if m {
        v.push((super::alkane_mass(n), 1.5));
    }
    v
}

fn peak(rt: f64, ions: Vec<(f64, f64)>) -> Candidate {
    Candidate {
        rt,
        height: 1000.0,
        ions,
    }
}

/// Invented times whose spacing shrinks slowly, as in a temperature programme.
fn time(n: u32) -> f64 {
    let k = f64::from(n) - 8.0;
    3.0 + 1.5 * k - 0.02 * k * k
}

fn carbons(f: &super::Found) -> Vec<u32> {
    f.ladder.members.iter().map(|m| m.carbons).collect()
}

#[test]
fn only_saturated_hydrocarbons_are_members() {
    assert!(alkane_like(&alkane(20, true)));
    // an alkene (55 and 69 above 57 and 71), an aromatic and a methyl ester are not
    assert!(!alkane_like(&[
        (55.0, 100.0),
        (57.0, 60.0),
        (69.0, 80.0),
        (71.0, 30.0),
        (85.0, 20.0)
    ]));
    assert!(!alkane_like(&[(91.0, 100.0), (92.0, 60.0)]));
    assert!(!alkane_like(&[(74.0, 100.0), (87.0, 70.0), (57.0, 10.0)]));
    assert!(!alkane_like(&[]));
    // column bleed does not hide the alkane below it
    let mut late = alkane(38, false);
    late.push((207.0, 400.0));
    assert!(alkane_like(&late));
}

#[test]
fn a_full_series_with_weak_molecular_ions_at_the_end() {
    // C10 to C30, molecular ion seen up to C24; two branched alkanes just after C17 and C18
    let mut c: Vec<Candidate> = (10..=30)
        .map(|n| peak(time(n), alkane(n, n <= 24)))
        .collect();
    c.push(peak(time(17) + 0.04, alkane(19, false)));
    c.push(peak(time(18) + 0.08, alkane(20, false)));
    // something else
    c.push(peak(6.2, vec![(91.0, 100.0), (92.0, 60.0)]));
    let f = find(&c, None, Method::Linear, None).unwrap();
    assert_eq!(carbons(&f), (10..=30).collect::<Vec<_>>());
    assert_eq!(f.left_out, vec![time(17) + 0.04, time(18) + 0.08]);
    for m in &f.ladder.members {
        assert_eq!(m.molecular_ion, m.carbons <= 24, "C{}", m.carbons);
        assert!((m.rt - time(m.carbons)).abs() < 1e-9);
    }
    assert_eq!(f.ladder.shown_at(time(15)), Some(1500.0));
}

#[test]
fn an_even_numbered_series() {
    let c: Vec<Candidate> = (5..=14)
        .map(|k| peak(time(2 * k), alkane(2 * k, k <= 11)))
        .collect();
    let f = find(&c, None, Method::Linear, None).unwrap();
    assert_eq!(carbons(&f), (5..=14).map(|k| 2 * k).collect::<Vec<_>>());
}

#[test]
fn a_missing_member_keeps_the_numbering() {
    let c: Vec<Candidate> = (10..=22)
        .filter(|&n| n != 15 && n != 20)
        .map(|n| peak(time(n), alkane(n, n <= 17)))
        .collect();
    let f = find(&c, None, Method::Linear, None).unwrap();
    assert_eq!(
        carbons(&f),
        vec![10, 11, 12, 13, 14, 16, 17, 18, 19, 21, 22]
    );
}

#[test]
fn the_user_numbers_a_series_without_molecular_ions() {
    let mut c: Vec<Candidate> = (25..=31).map(|n| peak(time(n), alkane(n, false))).collect();
    let mut twin = peak(time(27) + 0.03, alkane(27, false));
    twin.height = 200.0;
    c.push(twin);
    let e = find(&c, None, Method::Linear, None).unwrap_err();
    assert_eq!(e.key, "err.ri.noCarbon");
    let f = find(&c, Some(25), Method::Linear, None).unwrap();
    assert_eq!(carbons(&f), (25..=31).collect::<Vec<_>>());
    assert!(f.ladder.members.iter().all(|m| !m.molecular_ion));
}

#[test]
fn the_first_carbon_of_the_user_wins() {
    let c: Vec<Candidate> = (10..=16).map(|n| peak(time(n), alkane(n, true))).collect();
    let f = find(&c, Some(11), Method::Linear, None).unwrap();
    assert_eq!(carbons(&f), (11..=17).collect::<Vec<_>>());
}

#[test]
fn a_run_without_alkanes_is_refused() {
    let c = vec![
        peak(2.0, vec![(91.0, 100.0)]),
        peak(3.0, alkane(12, true)),
        peak(4.0, alkane(13, true)),
    ];
    let e = find(&c, None, Method::Linear, None).unwrap_err();
    assert_eq!(e.key, "err.ri.noSeries");
    assert_eq!(e.params, vec![("found", "2".to_string())]);
    let e = find(&[], None, Method::Linear, None).unwrap_err();
    assert_eq!(e.key, "err.ri.noSeries");
}

#[test]
fn a_run_scanned_from_70_is_read_by_the_ions_it_has() {
    let short = |n: u32| {
        let mut v = alkane(n, true);
        v.retain(|i| i.0 >= 70.0);
        v
    };
    assert!(!alkane_like(&short(16)));
    assert!(alkane_like_above_57(&short(16)));
    // an alkene and an ester seen from 70
    assert!(!alkane_like_above_57(&[
        (70.0, 70.0),
        (71.0, 30.0),
        (83.0, 100.0),
        (85.0, 20.0),
        (99.0, 8.0)
    ]));
    assert!(!alkane_like_above_57(&[
        (74.0, 100.0),
        (87.0, 70.0),
        (143.0, 20.0)
    ]));
    let c: Vec<_> = (10..=16).map(|n| peak(time(n), short(n))).collect();
    let f = find(&c, None, Method::Linear, None).unwrap();
    assert_eq!(carbons(&f), (10..=16).collect::<Vec<_>>());
}
