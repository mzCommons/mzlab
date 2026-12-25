use super::*;
use sci_form_qm::xtb::d4::D4Model as Original;

/// Every element next to every other one, against the original with its full tables (its `exp` is the one of the system: last bits differ).
#[test]
fn every_pair_of_elements_as_the_original() {
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1e-6);
    for &a in &ELEMENTS {
        for &b in &ELEMENTS {
            let el = [a, b, 1, 6];
            let pos = [
                [0.0, 0.0, 0.0],
                [0.0, 0.3, 3.1],
                [1.9, 0.0, -0.8],
                [-2.4, 1.1, 0.7],
            ];
            let q = [0.21, -0.34, 0.08, 0.05];
            let (m, o) = (D4Model::new(&el, &pos), Original::new(&el, &pos));
            let (w, ow) = (m.weight_references(&q), o.weight_references(&q));
            assert!(close(m.get_energy(&w), o.get_energy(&ow)), "{a} {b}");
            assert!(
                close(m.get_atm_energy(&pos), o.get_atm_energy(&pos)),
                "{a} {b}"
            );
            for (x, y) in m.get_potential(&w).iter().zip(o.get_potential(&ow)) {
                assert!(close(*x, y), "{a} {b}: {x} {y}");
            }
        }
    }
}
