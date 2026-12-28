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
    assert_eq!(
        resolve(&t, Some(1.)).unwrap_err(),
        "err.flow.link.parentAmbiguous"
    );
    assert_eq!(resolve(&t, Some(1.4)).unwrap(), 1.4);
    let unit = |t: &Aligned| check(t, t.mz[1], OFFSET_MAX, None, &r, true);
    assert_eq!(unit(&t).unwrap_err().key, "err.flow.link.parentAmbiguous");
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
    assert_eq!(
        super::resolve(&bytes, t.mz[0], None, &r).unwrap_err().key,
        "err.flow.link.parentAmbiguous"
    );
    assert_eq!(super::resolve(&bytes, t.mz[0], Some(4.), &r).unwrap(), 4.);
}
