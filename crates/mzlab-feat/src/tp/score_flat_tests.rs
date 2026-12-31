//! The share of the best rows when a flat reference cell took background rows out of the table.

use super::*;
use crate::tp::{RoleCounts, ST_CONTROL};
use std::collections::BTreeSet;

#[test]
fn rows_a_flat_reference_cell_took_out_still_count_in_the_share_of_the_best() {
    let run =
        |n: usize| -> Vec<(usize, f64)> { (0..n).map(|r| (r, -10.0 - r as f64 / 100.0)).collect() };
    let scores = |rows: &[(usize, f64)]| rows.iter().map(|x| x.1).collect::<Vec<_>>();
    // 400 scored rows and the same 300 best with the 100 last taken out: the list of the best rows is the same, and it is never longer
    let before = shown_rows(&run(400), -1.0, &[]);
    let after = shown_rows(&run(300), -1.0, &scores(&run(400)[300..]));
    assert_eq!(before, after);
    // without the hidden rows a run of 300 shows fewer
    assert!(shown_rows(&run(300), -1.0, &[]).len() < after.len());
    // hidden rows alone bring a short run to the second arm
    let long = scores(&run(60));
    assert!(shown_rows(&run(40), -1.0, &long[40..]).len() > shown_rows(&run(40), -1.0, &[]).len());
    // a hidden row is never shown, whatever its score
    assert!(shown_rows(&run(40), -1.0, &[0.0; 20])
        .iter()
        .all(|&r| r < 40));
}

#[test]
fn a_blank_that_took_background_rows_out_does_not_shorten_the_list_of_the_best() {
    // 98 rows with their scores; the 40 lowest are the background that a flat signal in the blank takes out
    let fs: Vec<String> = ["N2O3", "N2O2"]
        .iter()
        .flat_map(|e| {
            (8..=14)
                .flat_map(move |c| [6, 8, 10, 12, 14, 16, 18].map(move |h| format!("C{c}H{h}{e}")))
        })
        .collect();
    let all: Vec<&str> = fs.iter().map(String::as_str).collect();
    let c = Case::new(&all);
    let s = c.scores();
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&a, &b| s[b].total_cmp(&s[a]));
    let out: Vec<usize> = order[all.len() - 40..].to_vec();
    let shown = |taken_out: &[usize], listed: bool| {
        let mut b = block(&[ST_UNEXPLAINED].repeat(all.len()));
        for &r in taken_out {
            b.status[r] = ST_CONTROL;
        }
        b.roles = Some(RoleCounts {
            flat_rows: if listed {
                taken_out.iter().map(|&r| r as u32).collect()
            } else {
                Vec::new()
            },
            ..RoleCounts::default()
        });
        c.rank(&mut b, 100.0);
        (0..all.len())
            .filter(|&r| b.status[r] == ST_TP)
            .collect::<BTreeSet<_>>()
    };
    let with_background = shown(&[], false);
    // the blank took the 40 out: with them in the share the list is the one of before, without them it is shorter
    let after = shown(&out, true);
    assert!(after.iter().all(|r| !out.contains(r)));
    assert_eq!(
        after,
        with_background
            .iter()
            .copied()
            .filter(|r| !out.contains(r))
            .collect()
    );
    assert!(shown(&out, false).len() < with_background.len());
}
