//! Two touching peaks end at the same valley in all the samples (`agree.rs`), on counting traces with invented values.

use super::whole_tests::{counted, truth, TABLE};
use super::*;
use mzlab_core::json::Value;

/// The areas of the row in each trace, the samples of one run.
fn areas(traces: &[Channel]) -> Vec<f64> {
    let params = [("baseline".to_string(), Value::Str("edges".into()))];
    let samples: Vec<_> = (traces.iter().enumerate())
        .map(|(i, c)| (format!("s{i}"), vec![c.clone()]))
        .collect();
    let text = channels_text(&params, TABLE, &samples).unwrap();
    let mut lines = text.lines();
    let at = (lines.next().unwrap().split(','))
        .position(|h| h == "area")
        .unwrap();
    lines
        .map(|l| l.split(',').nth(at).unwrap().parse().unwrap())
        .collect()
}

/// The areas with each sample alone.
fn alone(traces: &[Channel]) -> Vec<f64> {
    (traces.iter())
        .flat_map(|c| areas(std::slice::from_ref(c)))
        .collect()
}

fn spread(v: &[f64]) -> f64 {
    let (lo, hi) = (v.iter())
        .copied()
        .fold((f64::MAX, 0.0), |(a, b): (f64, f64), x| {
            (a.min(x), b.max(x))
        });
    hi / lo
}

#[test]
fn a_shallow_valley_is_the_limit_in_every_sample() {
    let seed = &mut 11;
    let pair = [(2.0, 200.0), (1.76, 130.0)];
    let traces: Vec<_> = (0..20).map(|_| counted(&pair, 0.5, seed)).collect();
    let (one, all) = (alone(&traces), areas(&traces));
    assert!(
        spread(&one) > 1.3,
        "alone the samples already agree: {one:?}"
    );
    assert!(spread(&all) < 1.25, "{all:?}");
    for a in &all {
        // both peaks together are 1.65 times the first one; its cut takes a little of the flank of the other
        assert!((0.9..1.25).contains(&(a / truth(200.0))), "{a}");
    }
}

#[test]
fn a_single_peak_is_the_same_alone_and_with_the_others() {
    let seed = &mut 13;
    for h in [10.0, 60.0, 900.0] {
        let traces: Vec<_> = (0..12).map(|_| counted(&[(2.0, h)], 0.5, seed)).collect();
        assert_eq!(alone(&traces), areas(&traces), "{h}");
    }
}

#[test]
fn a_valley_of_few_samples_does_not_cut_the_peak_of_the_others() {
    let seed = &mut 17;
    let mut traces: Vec<_> = (0..8)
        .map(|_| counted(&[(2.0, 900.0)], 0.5, seed))
        .collect();
    let pair = [(2.0, 900.0), (1.7, 600.0)];
    traces.extend((0..3).map(|_| counted(&pair, 0.5, seed)));
    assert_eq!(alone(&traces), areas(&traces));
}

#[test]
fn the_order_of_the_samples_does_not_change_the_areas() {
    let seed = &mut 19;
    let pair = [(2.0, 900.0), (2.23, 450.0)];
    let mut traces: Vec<_> = (0..9).map(|_| counted(&pair, 0.5, seed)).collect();
    let mut first = areas(&traces);
    traces.reverse();
    first.reverse();
    assert_eq!(first, areas(&traces));
}
