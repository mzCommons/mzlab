use super::*;
use sci_form_qm::xtb::sto_overlap::cart_prim_overlap;

/// One atom of every element at invented positions: s, p and d shells of every row.
fn all_elements() -> (Vec<u8>, Vec<[f64; 3]>) {
    let el = super::super::ELEMENTS.to_vec();
    let at = |i: usize| [1.3 * i as f64, (i % 3) as f64 * 1.1, (i % 2) as f64 * 0.9];
    let xyz = (0..el.len()).map(at).collect();
    (el, xyz)
}

#[test]
fn contraction_gives_the_overlap_of_the_engine() {
    let (el, xyz) = all_elements();
    let s = System::new(&el, &xyz, None).unwrap();
    let pos = |ao: usize| xyz[s.basis.ao[ao].0].map(|v| v * basis::ANGSTROM_TO_BOHR);
    let prims: Vec<Vec<Prim>> = (0..s.basis.ao.len()).map(|k| s.prims(k)).collect();
    for (i, a) in prims.iter().enumerate() {
        assert!(
            !a.is_empty(),
            "the shell of function {i} is not in the table"
        );
        for (j, b) in prims.iter().enumerate() {
            let mut v = 0.0;
            for p in a {
                for q in b {
                    // cart_prim_overlap normalises each primitive itself
                    let e = [(p.alpha, p.c / norm(p.pow, p.alpha))];
                    let f = [(q.alpha, q.c / norm(q.pow, q.alpha))];
                    let ([x, y, z], [t, u, w]) = (p.pow, q.pow);
                    v += cart_prim_overlap(x, y, z, &e, &pos(i), t, u, w, &f, &pos(j));
                }
            }
            let s = s.ints.s[(i, j)];
            assert!((v - s).abs() < 1e-6, "{i} {j}: {v} {s}");
        }
    }
}
