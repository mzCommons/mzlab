use super::*;
use mzlab_feat::table::{CELL_DETECTED, CELL_FILLED};

#[test]
fn only_observations_can_stop_a_series() {
    let mut t = Aligned::with_capacity(4, 1);
    t.mz.push(100.0);
    t.rt.push(1.0);
    t.area.extend([20., 30., 2., 1.]);
    t.state.extend([CELL_DETECTED; 4]);
    let r = TpRoles {
        t0: vec![0],
        blank: vec![1],
        treated: vec![2, 3],
        minutes: vec![0., f64::NAN, 1., 2.],
        ..Default::default()
    };
    let resolve = |t: &Aligned, rt| check(t, t.mz[0], 0.001, rt, &r, false).map_err(|e| e.key);
    assert_eq!(resolve(&t, None).unwrap_err(), "err.flow.link.parentBlank");
    t.state[1] = CELL_FILLED;
    assert_eq!(resolve(&t, None).unwrap(), 1.);
    t.area = vec![20., 30., 20., 20.];
    assert_eq!(
        resolve(&t, Some(1.)).unwrap_err(),
        "err.flow.link.parentFlat"
    );
    assert_eq!(
        resolve(&t, Some(3.)).unwrap_err(),
        "err.flow.link.parentRetention"
    );
    t.mz.push(t.mz[0]);
    t.rt.push(1.2);
    t.state.extend([CELL_DETECTED; 4]);
    t.area.extend([50., 1., 10., 5.]);
    // two comparable rows no longer stop the run: the one nearest the given time, else the strongest, is taken
    assert_eq!(resolve(&t, Some(1.)).unwrap(), 1.);
    assert_eq!(resolve(&t, Some(1.4)).unwrap(), 1.4);
    let unit = |t: &Aligned| check(t, t.mz[1], OFFSET_MAX, None, &r, true);
    // the second row has the larger area at time zero
    assert_eq!(unit(&t).unwrap(), 1.2);
    t.mz[1] += OFFSET_MAX / 2.;
    assert_eq!(unit(&t).unwrap(), t.rt[1]);
    t.mz[1] = t.mz[0];
    t.rt[1] = 4.;
    t.height = vec![1.; 8];
    t.width = vec![0.2; 8];
    t.apex_rt = vec![1., 1., 1., 1., 4., 4., 4., 4.];
    let bytes = mzlab_feat::store::write_table(
        &t,
        &mzlab_feat::recipe::Recipe::default(),
        &Default::default(),
    );
    let c = super::resolve(&bytes, t.mz[0], None, &r).unwrap();
    assert_eq!((c.rt, c.others, c.given), (4.0, vec![1.0], false));
    let c = super::resolve(&bytes, t.mz[0], Some(4.), &r).unwrap();
    assert_eq!((c.rt, c.others, c.given), (4.0, vec![], true));
    // a given time that lands on a flat series still stops the run
    let e = super::resolve(&bytes, t.mz[0], Some(1.), &r).unwrap_err();
    assert_eq!(e.key, "err.flow.link.parentFlat");
}

/// Two rows of the same mass, apart in time, with these areas at time zero and one treated file.
fn rivals(first: f64, second: f64) -> (Aligned, TpRoles) {
    let mut t = Aligned::with_capacity(2, 2);
    for (rt, start, end) in [(5.0, first, first / 4.0), (7.5, second, second * 3.0)] {
        t.mz.push(100.0);
        t.rt.push(rt);
        t.area.extend([start, end]);
        t.state.extend([CELL_DETECTED; 2]);
    }
    let r = TpRoles {
        t0: vec![0],
        treated: vec![1],
        minutes: vec![0., 10.],
        ..Default::default()
    };
    (t, r)
}

#[test]
fn a_trace_of_the_same_mass_does_not_stop_the_search() {
    for (first, second, rt) in [(1000., 100., 5.0), (3., 1000., 7.5)] {
        let (t, r) = rivals(first, second);
        for unit in [false, true] {
            assert_eq!(check(&t, 100.0, 0.001, None, &r, unit).unwrap(), rt);
        }
    }
}

#[test]
fn comparable_rows_take_the_strongest_and_name_the_others() {
    let (t, r) = rivals(1000., 101.);
    let c = pick(&t, 100.0, 0.001, None, &r, false).unwrap();
    assert_eq!((c.rt, c.others, c.given), (5.0, vec![7.5], false));
    // the other row is the one the user wants: its time goes in the card, and then it is the nearest
    let c = pick(&t, 100.0, 0.001, Some(7.4), &r, false).unwrap();
    assert_eq!((c.rt, c.given), (7.4, true));
    // the same choice whatever the order of the rows
    let (mut u, _) = rivals(101., 1000.);
    u.rt.swap(0, 1);
    u.area.swap(0, 2);
    u.area.swap(1, 3);
    let c = pick(&u, 100.0, 0.001, None, &r, false).unwrap();
    assert_eq!((c.rt, c.others), (7.5, vec![5.0]));
}

#[test]
fn rows_absent_from_time_zero_are_never_dominant() {
    let (mut t, r) = rivals(1000., 1.);
    t.state[0] = CELL_FILLED;
    t.state[2] = CELL_FILLED;
    let c = pick(&t, 100.0, 0.001, None, &r, false).unwrap();
    assert_eq!(c.others.len(), 1);
}

#[test]
fn a_more_distant_unit_ion_cannot_mask_the_selected_rows_controls() {
    let (mut t, mut roles) = rivals(100., 100.);
    t.rt[1] = t.rt[0];
    t.mz[1] += OFFSET_MAX / 2.;
    let ion = t.mz[0] + OFFSET_MAX / 8.;
    let resolve =
        |table: &Aligned, roles: &TpRoles| check(table, ion, OFFSET_MAX, None, roles, true);
    assert_eq!(resolve(&t, &roles).unwrap(), t.rt[0]);
    t.area[1] = t.area[0];
    assert_eq!(
        resolve(&t, &roles).unwrap_err().key,
        "err.flow.link.parentFlat"
    );
    roles.blank = vec![1];
    roles.treated.clear();
    assert_eq!(
        resolve(&t, &roles).unwrap_err().key,
        "err.flow.link.parentBlank"
    );
    t.state[1] = CELL_FILLED;
    assert_eq!(resolve(&t, &roles).unwrap(), t.rt[0]);
}
