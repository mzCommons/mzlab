//! The `edge` flag where the limit of the window falls on a point of the trace and the subtraction rounds.

use super::*;

#[test]
fn a_peak_cut_exactly_at_the_window_limit_is_flagged_edge() {
    // 1.2 s cycle: 2.5 - 0.2 is the point 2.3, but |2.3 - 2.5| is above 0.2 in binary
    let t: Vec<f64> = (0..300).map(|k| f64::from(k) * 1.2 / 60.0).collect();
    let y = (t.iter())
        .map(|x| 50.0 + 1e4 * (-0.5 * ((x - 2.25) / 0.05).powi(2)).exp())
        .collect();
    let channel = Channel {
        q1: 200.5,
        q3: None,
        polarity: Some(1),
        t,
        y,
    };
    let table = "name;q1;q3;polarity;rt;rt_window\nA;200.5;;+;2.5;0.2\n";
    let out = channels_text(&[], table, &[("a.mzML".into(), vec![channel])]).unwrap();
    let rows: Vec<Vec<&str>> = out.lines().map(|l| l.split(',').collect()).collect();
    let i = rows[0].iter().position(|h| *h == "peak").unwrap();
    assert_eq!(rows[1][i], "edge", "{out}");
}
