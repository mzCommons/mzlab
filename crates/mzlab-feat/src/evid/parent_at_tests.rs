//! Where the parent is, on an invented table of three files (t0, two treated) with the ions 300 (the parent), 283 (its fragment) and 410 (unrelated).

use super::*;
use crate::table::{CELL_ABSENT, CELL_FILLED, ROLE_ISF, ROLE_M};

/// A row: its members (the first is the reference ion) as (m/z, RT, role), and the states of the three files.
type Row<'a> = (&'a [(f64, f64, u8)], [u8; 3]);

fn table(rows: &[Row]) -> Aligned {
    let mut t = Aligned {
        n_files: 3,
        member_start: vec![0],
        ..Aligned::default()
    };
    for (members, state) in rows {
        t.mz.push(members[0].0);
        t.rt.push(members[0].1);
        t.state.extend(state);
        t.area
            .extend(state.map(|s| if s == CELL_ABSENT { 0. } else { 1. }));
        for m in *members {
            t.member_mz.push(m.0);
            t.member_rt.push(m.1 as f32);
            t.member_role.push(m.2);
        }
        t.member_start.push(t.member_mz.len() as u32);
    }
    t
}

const SEEN: [u8; 3] = [CELL_DETECTED; 3];
const LATE: [u8; 3] = [CELL_ABSENT, CELL_DETECTED, CELL_DETECTED];
const FILLED: [u8; 3] = [CELL_FILLED, CELL_DETECTED, CELL_DETECTED];

fn rows(t: &Aligned, rt: Option<f64>, t0: &[usize]) -> Vec<usize> {
    let all = places(t, 300.0, 0.0015, rt, t0);
    all.iter().map(|p| p.row).collect()
}

#[test]
fn a_member_gives_its_own_time_and_mass() {
    let t = table(&[
        (&[(283.0, 5.0, ROLE_ISF), (300.0005, 5.25, ROLE_M)], SEEN),
        (&[(410.0, 5.0, ROLE_M)], SEEN),
    ]);
    let want = Place {
        row: 0,
        rt: 5.25,
        member_mz: Some(300.0005),
    };
    assert_eq!(places(&t, 300.0, 0.0015, None, &[0]), [want]);
    assert_eq!(places(&t, 300.0, 0.0015, Some(5.5), &[0]), [want]);
    // 0.3 min from the time of the ion, not from the one of the row
    assert!(rows(&t, Some(4.9), &[0]).is_empty());
    assert!(places(&t, 555.0, 0.0015, None, &[0]).is_empty());
}

#[test]
fn a_reference_ion_comes_before_a_member_and_an_isotope_is_never_the_parent() {
    let family: Row = (&[(283.0, 5.0, ROLE_ISF), (300.0, 5.0, ROLE_M)], SEEN);
    let own: Row = (&[(300.0, 7.0, ROLE_M)], SEEN);
    assert_eq!(rows(&table(&[family, own]), None, &[0]), [1]);
    let isotope: Row = (&[(299.0, 5.0, ROLE_M), (300.0, 5.0, ROLE_ISOTOPE)], SEEN);
    assert!(rows(&table(&[isotope]), None, &[0]).is_empty());
}

#[test]
fn a_row_with_a_peak_in_the_t0_comes_first() {
    let late: Row = (&[(300.0, 9.0, ROLE_M)], LATE);
    let filled: Row = (&[(300.0, 8.0, ROLE_M)], FILLED);
    let own: Row = (&[(300.0, 5.0, ROLE_M)], SEEN);
    let family: Row = (&[(283.0, 5.0, ROLE_ISF), (300.0, 5.0, ROLE_M)], SEEN);
    assert_eq!(rows(&table(&[late, filled, own]), None, &[0]), [2]);
    assert_eq!(rows(&table(&[late, family]), None, &[0]), [1]);
    // without a t0, or with no row in it, every reference ion stays
    assert_eq!(rows(&table(&[late, own]), None, &[]), [0, 1]);
    assert_eq!(rows(&table(&[late, filled]), None, &[0]), [0, 1]);
}

#[test]
fn an_unusable_baseline_cannot_hide_a_detected_family_member() {
    let ion = f64::from(u8::MAX);
    let own: Row = (&[(ion, 5., ROLE_M)], SEEN);
    let family: Row = (&[(ion / 2., 5., ROLE_ISF), (ion, 5., ROLE_M)], SEEN);
    for (order, reference) in [([own, family], 0), ([family, own], 1)] {
        let mut t = table(&order);
        for area in [0., -1., f64::NAN, f64::INFINITY] {
            t.area[reference * t.n_files] = area;
            let found = places(&t, ion, 0., None, &[0]);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].row, 1 - reference);
            assert_eq!(found[0].member_mz, Some(ion));
            // A second observed baseline restores the reference ion's priority.
            assert_eq!(places(&t, ion, 0., None, &[0, 1])[0].row, reference);
        }
    }
}

#[test]
fn a_trace_beside_the_parent_is_left_out_whatever_its_place() {
    let one = |mz: f64, rt: f64| (vec![(mz, rt, ROLE_M)], SEEN);
    // the trace comes first, is nearer in m/z and in the same peak: no step may take it for the parent
    let ions = [one(300.0, 5.0), one(300.001, 5.2)];
    let mut t = table(
        &ions
            .iter()
            .map(|(m, s)| (m.as_slice(), *s))
            .collect::<Vec<_>>(),
    );
    t.area = vec![10.0, 900.0, 900.0, 100.0, 50.0, 20.0];
    assert_eq!(rows(&t, None, &[0]), [1]);
    assert_eq!(rows(&t, Some(5.1), &[0]), [1]);
    // asked at a time where only the trace is, the trace is given
    assert_eq!(rows(&t, Some(4.8), &[0]), [0]);
    // comparable rows and an unknown t0 keep both
    t.area[0] = 10.1;
    assert_eq!(rows(&t, Some(5.1), &[0]), [0, 1]);
    assert_eq!(rows(&t, None, &[]), [0, 1]);
    // in a wide window (unit resolution) a weak ion of another mass is not a trace
    t.area[0] = 1.0;
    t.mz[1] = 300.3;
    assert_eq!(places(&t, 300.0, 0.5, None, &[0]).len(), 2);
}

#[test]
fn stale_baseline_indices_cannot_borrow_the_next_rows_signal() {
    let ion = [(f64::from(u8::MAX), 5., ROLE_M)];
    let mut t = table(&[(&ion, SEEN), (&ion, SEEN)]);
    t.area = vec![12., 1., 1., 15., 1., 1.];
    let candidates = |files: &[usize]| places(&t, ion[0].0, 0., None, files);
    assert_eq!(candidates(&[t.n_files]), candidates(&[]));
    assert_eq!(start(&t, 0, &[0, t.n_files]), 12.);
    assert_eq!(candidates(&[usize::MAX, 0]), candidates(&[0]));
}

#[test]
fn infinite_baseline_area_cannot_make_a_competing_parent_a_trace() {
    let ion = [(f64::from(u8::MAX), 5., ROLE_M)];
    let mut t = table(&[(&ion, SEEN), (&ion, SEEN)]);
    t.area = vec![f64::INFINITY, 12., 1., 15., 15., 1.];
    assert_eq!(start(&t, 0, &[0, 1]), 12.);
    assert_eq!(places(&t, ion[0].0, 0., None, &[0, 1]).len(), 2);
}
