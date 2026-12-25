//! `groups/1`: the dark controls of a condition become a dark course (`dark`) only when they have known times; without them the key is absent.
//! A control that ends before a row says nothing of it.

mod groups_common;

use groups_common::*;
use mzlab_feat::groups::{build, GroupOpts, Prev};
use mzlab_feat::table::CELL_NA;

/// One condition "A" at two times (duplicates), plus dark controls of the same series at the same times (`dark_t` = their times).
fn run(dark_t: &[Option<f64>]) -> mzlab_feat::groups::GroupsOut {
    let mut v = vec![file("t0.mzML", "t0", "", Some(0.0), 1)];
    for t in [10.0, 20.0] {
        for r in 0..2 {
            let n = v.len() as u32 + 1;
            v.push(file(&format!("A_{t}_{r}.mzML"), "sample", "A", Some(t), n));
        }
    }
    for (i, t) in dark_t.iter().enumerate() {
        let n = v.len() as u32 + 1;
        v.push(file(&format!("A_dark_{i}.mzML"), "dark", "A", *t, n));
    }
    let cs = files(v);
    let mut cells = vec![x()];
    for a in [1e5, 1e5, 4e5, 4e5] {
        cells.push(d(a));
    }
    for i in 0..dark_t.len() {
        cells.push(d(2e4 * (i as f64 + 1.0)));
    }
    let rows = vec![(meta(0, "TP 1", 300.0), cells)];
    build(&table(rows, cs.len()), &cs, &GroupOpts::default()).unwrap()
}

#[test]
fn dark_course_follows_the_dark_times() {
    let g = run(&[Some(10.0), Some(20.0)]);
    let c = &g.rows[0].cond[0];
    assert_eq!(c.dark.len(), 2);
    assert_eq!((c.dark[0].t, c.dark[0].area), (10.0, 2e4));
    assert_eq!((c.dark[1].t, c.dark[1].area), (20.0, 4e4));
    assert!(mzlab_feat::groups::to_json(&g).contains("\"dark\":[{\"t\":10"));
}

#[test]
fn no_dark_course_without_times() {
    for dark_t in [vec![], vec![None]] {
        let g = run(&dark_t);
        assert!(g.rows[0].cond[0].dark.is_empty());
        assert!(!mzlab_feat::groups::to_json(&g).contains("\"dark\":[{"));
    }
}

/// The suggestion of a product at one treated time, with its MS2, whose blank, time 0 and standard hold `ctrl`.
fn prev_with(ctrl: [(u8, f64); 3]) -> Prev {
    let cs = files(vec![
        file("blank.mzML", "blank", "", None, 1),
        file("t0.mzML", "t0", "", Some(0.0), 2),
        file("std.mzML", "std", "", None, 3),
        file("A_10.mzML", "sample", "A", Some(10.0), 4),
    ]);
    let mut m = meta(0, "TP 1", 300.0);
    m.ms2_files = vec![3];
    let cells = ctrl.into_iter().chain([d(1e5)]).collect();
    let g = build(&table(vec![(m, cells)], 4), &cs, &GroupOpts::default()).unwrap();
    g.rows[0].cond[0].prev.clone().unwrap()
}

#[test]
fn a_control_that_did_not_measure_the_row_does_not_clear_it() {
    let na = (CELL_NA, f64::NAN);
    let clean = prev_with([x(), x(), x()]);
    assert_eq!((clean.absent_blank, clean.absent_t0), ("pass", "pass"));
    assert_eq!(clean.verdict, "Prev. likely");
    // the time 0 ends before the product: as with no time 0, the product is possible and not likely
    let short = prev_with([x(), na, na]);
    assert_eq!((short.absent_blank, short.absent_t0), ("pass", "na"));
    assert_eq!(
        (short.in_parent_std, short.verdict),
        ("na", "Prev. possible")
    );
    // the ion is in the blank, whatever the time 0 did
    let there = prev_with([d(9e4), na, x()]);
    assert_eq!(
        (there.absent_blank, there.verdict),
        ("fail", "Prev. unlikely")
    );
}
