//! The levels a run takes from the files do not depend on their polarity: the series of `flow_neglr_tests.rs` has the same intensities in both, so the record
//! must hold the same numbers, whether the plan writes the polarity or not. Child of `flow_neglr_tests.rs`.

use mzlab_core::json::Value;

use super::{activity, fixture, run, with};

/// Every `floor` and `min_height` in the record of the detection and of the filling (of the step or of each of its files), for a series of polarity `pol`.
fn levels(tag: &str, pol: i8, hr: bool, written: bool) -> Vec<(String, f64)> {
    let d = fixture(tag, pol, hr);
    let mut text = with("]}");
    if written {
        let det = r#""in":{"index":["idx.index"]}}"#;
        let own = format!(r#""in":{{"index":["idx.index"]}},"params":{{"polarity":{pol}}}}}"#);
        assert!(text.contains(det));
        text = text.replacen(det, &own, 1);
    }
    let prov = run(&d, &text);
    let _ = std::fs::remove_dir_all(&d);
    let mut out = Vec::new();
    for id in ["det", "gap"] {
        numbers(activity(&prov, id), id, &mut out);
    }
    out
}

/// The numbers under a `floor` or `min_height` key anywhere in `v`, with their path.
fn numbers(v: &Value, path: &str, out: &mut Vec<(String, f64)>) {
    match v {
        Value::Obj(kv) => {
            for (k, x) in kv {
                numbers(x, &format!("{path}.{k}"), out);
            }
        }
        Value::Arr(xs) => {
            for (i, x) in xs.iter().enumerate() {
                numbers(x, &format!("{path}.{i}"), out);
            }
        }
        // `params.floor`, or `by_file.floor.0.value` where the files disagree
        Value::Num(x) if is_level(path) => {
            out.push((path.to_string(), *x));
        }
        _ => {}
    }
}

fn is_level(path: &str) -> bool {
    let name = path.strip_suffix(".value").unwrap_or(path);
    let name = name.trim_end_matches(|c: char| c == '.' || c.is_ascii_digit());
    name.ends_with(".floor") || name.ends_with(".min_height")
}

#[test]
fn a_negative_series_takes_its_levels_from_the_files_like_a_positive_one() {
    let positive = levels("lv_hrp", 1, true, true);
    // the constants of an Orbitrap: what a file with no measure keeps
    let of = |k: &str| {
        let own = positive
            .iter()
            .filter(|p| p.0.starts_with("det.") && p.0.contains(k));
        own.map(|p| p.1).collect::<Vec<f64>>()
    };
    let (floors, heights) = (of(".floor"), of(".min_height"));
    assert!(
        !floors.is_empty() && floors.iter().all(|&x| x < 20_000.0),
        "{positive:?}"
    );
    assert!(
        !heights.is_empty() && heights.iter().all(|&x| x < 200_000.0),
        "{positive:?}"
    );
    assert_eq!(levels("lv_hrn", -1, true, true), positive);
    assert_eq!(levels("lv_hrn0", -1, true, false), positive);
    assert_eq!(levels("lv_hrp0", 1, true, false), positive);
}

#[test]
fn a_negative_unit_resolution_series_takes_the_levels_of_a_positive_one() {
    let positive = levels("lv_lrp", 1, false, true);
    assert!(!positive.is_empty());
    assert_eq!(levels("lv_lrn", -1, false, true), positive);
    assert_eq!(levels("lv_lrn0", -1, false, false), positive);
}
