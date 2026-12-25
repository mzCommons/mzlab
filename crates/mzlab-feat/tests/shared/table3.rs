//! Shared: an aligned table of five rows and three files with every state of a cell.

use mzlab_feat::table::{
    Aligned, RowIdent, RowQ, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_TARGETED,
};

const STATES: [u8; 3] = [CELL_DETECTED, CELL_FILLED, CELL_TARGETED];

pub fn table() -> Aligned {
    let mut t = Aligned::with_capacity(3, 5);
    for r in 0..5usize {
        let (mz, rt) = (200.0 + 12.5 * r as f64, 3.0 + r as f64);
        t.mz.push(mz);
        t.rt.push(rt);
        for k in 0..3usize {
            let absent = (r + k) % 4 == 3;
            t.area.push(if absent {
                0.0
            } else {
                1e5 * (1 + r + 2 * k) as f64
            });
            t.height.push(1e4 * (1 + r) as f32);
            t.apex_rt.push((rt + 0.01 * k as f64) as f32);
            t.width.push(0.1 + 0.01 * k as f32);
            t.state.push(if absent {
                CELL_ABSENT
            } else {
                STATES[(r + k) % 3]
            });
        }
        let q = if r == 4 {
            RowQ {
                rt_lo: (rt - 0.1) as f32,
                rt_hi: (rt + 0.1) as f32,
                ..RowQ::NONE
            }
        } else {
            RowQ {
                rt_lo: (rt - 0.1) as f32,
                rt_hi: (rt + 0.2) as f32,
                charge: 1,
                q_shape: 0.9,
                q_snr: 12.5,
                q_fwhm: 6.0,
                qreason: if r == 2 { 5 } else { 0 },
                iso_m1: 0.25,
                ms2_file: (r % 3) as u32,
                ms2_purity: 0.75,
            }
        };
        t.meta.push(&q);
    }
    t.ident = RowIdent {
        neutral: (0..5).map(|r| 199.0 + 12.5 * r as f64).collect(),
        ion: vec![1, 1, 2, 0, 1],
        src: vec![1, 3, 5, 0, 1],
    };
    t
}
