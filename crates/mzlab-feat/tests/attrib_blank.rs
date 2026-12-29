//! `attrib/1`: the sample against the blank, in both directions. Synthetic values only.

use mzlab_core::json::{parse, Value};
use mzlab_feat::attrib;
use mzlab_feat::samples::propose;
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

/// The rows of `attrib/1` for one row per list of `(state, area)`, one cell per file.
fn rows(names: &[&str], areas: &[&[(u8, f64)]]) -> Vec<Value> {
    let mut t = Aligned::with_capacity(names.len(), areas.len());
    for (i, cells) in areas.iter().enumerate() {
        t.mz.push(200.0 + i as f64);
        t.rt.push(5.0);
        for &(state, area) in *cells {
            t.area.push(area);
            t.height.push(1e4);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state.push(state);
        }
    }
    let files: Vec<(String, String)> = names
        .iter()
        .map(|n| (n.to_string(), format!("hash-{n}")))
        .collect();
    let out = attrib::route(&t, &propose(&files), "{}").unwrap();
    let doc = parse(out.as_bytes()).unwrap();
    let mut rows = doc.get("rows").unwrap().arr().to_vec();
    let mz = |r: &Value| r.get("mz").and_then(Value::f64).unwrap();
    rows.sort_by(|a, b| mz(a).total_cmp(&mz(b)));
    rows
}

fn num(r: &Value, k: &str) -> Option<f64> {
    r.get(k).and_then(Value::f64)
}

const ON: u8 = CELL_DETECTED;

#[test]
fn sample_to_blank_is_the_sample_over_the_blank() {
    let r = rows(
        &["a.mzML", "b.mzML", "blank.mzML"],
        &[
            &[(ON, 3.0e6), (ON, 3.4e6), (ON, 1.0e5)],
            &[(ON, 3.0e6), (ON, 3.4e6), (CELL_ABSENT, 0.0)],
            &[(ON, 3.0e6), (ON, 3.4e6), (ON, 0.0)],
        ],
    );
    assert_eq!(num(&r[0], "sample_to_blank"), Some(34.0));
    assert_eq!(num(&r[0], "blank_ratio"), Some(0.03125));
    assert_eq!(num(&r[0], "sample_mean"), Some(3.2e6));
    assert_eq!(num(&r[0], "sample_max"), Some(3.4e6));
    assert_eq!(num(&r[0], "blank_mean"), Some(1.0e5));
    // the blank is there and the signal is not in it: 0, not missing
    assert_eq!(num(&r[1], "blank_mean"), Some(0.0));
    // no peak in the blank, or a blank of area zero: there is nothing to divide by
    assert_eq!(num(&r[1], "sample_to_blank"), None);
    assert_eq!(num(&r[2], "sample_to_blank"), None);
}

#[test]
fn the_procedural_blanks_are_the_reference_and_an_empty_one_counts_as_zero() {
    let names = [
        "a.mzML",
        "procedure_blank_1.mzML",
        "procedure_blank_2.mzML",
        "solvent_blank.mzML",
    ];
    let cells = [(ON, 4.0e6), (ON, 2.0e5), (CELL_ABSENT, 0.0), (ON, 4.0e6)];
    let r = rows(&names, &[&cells]);
    // mean of the two procedural blanks is 1e5; the solvent blank does not count
    assert_eq!(num(&r[0], "sample_to_blank"), Some(40.0));
}

#[test]
fn without_a_blank_file_there_is_no_ratio() {
    let r = rows(&["a.mzML", "b.mzML"], &[&[(ON, 1.0e6), (ON, 2.0e6)]]);
    assert_eq!(num(&r[0], "sample_to_blank"), None);
    assert_eq!(num(&r[0], "blank_ratio"), None);
    assert_eq!(num(&r[0], "blank_mean"), None);
    assert_eq!(num(&r[0], "sample_mean"), Some(1.5e6));
}
