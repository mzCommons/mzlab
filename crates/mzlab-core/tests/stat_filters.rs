//! The filters of the PCA, blank and reference routes are checked as sent: nothing is cut, clamped or ignored.
use mzlab_core::statroute::stat_route;
use serde_json::{json, Value};

const SAMPLES: [&str; 7] = ["sample"; 7];

fn ask(path: &str, blanks: bool, name: &str, value: &Value) -> Result<Value, Value> {
    let mut roles = vec![if blanks { "blank" } else { "sample" }];
    roles.extend(SAMPLES);
    let mut body = json!({
        "matrix": [[0,1,0,0,0,0,0,0], [0,1,1,1,4,5,6,7], [0,1,2,3,4,5,6,7]],
        "roles": roles, "times": [0,1,2,3,4,5,6,7], "reference": [1], "scaling": "none"
    });
    body[name] = value.clone();
    stat_route(path, &body.to_string())
        .unwrap()
        .map(|s| serde_json::from_str(&s).unwrap())
        .map_err(|s| serde_json::from_str(&s).unwrap())
}

#[test]
fn a_setting_out_of_its_range_is_refused_with_and_without_a_blank() {
    let counts = json!([1.5, -1, 1e100]);
    for (name, key, more) in [
        ("min_samples", "err.stat.pca.filter", json!([])),
        ("min_intensity", "err.stat.pca.filter", json!([-0.5])),
        ("min_detect", "err.stat.blank.param", json!([0])),
        ("factor", "err.stat.blank.param", json!([-1])),
    ] {
        let number = name == "min_intensity" || name == "factor";
        let shared = if number {
            &[][..]
        } else {
            counts.as_array().unwrap()
        };
        for value in shared.iter().chain(more.as_array().unwrap()) {
            for blanks in [true, false] {
                let e = ask("api/stat/pca", blanks, name, value).unwrap_err();
                assert_eq!(e["error_key"], key, "{name} {value} {blanks}");
            }
            if key == "err.stat.blank.param" {
                for path in ["api/stat/blank", "api/stat/reference"] {
                    let e = ask(path, true, name, value).unwrap_err();
                    assert_eq!(e["error_key"], key, "{path} {name} {value}");
                }
            }
        }
    }
}

#[test]
fn a_reference_column_is_a_whole_number() {
    assert!(ask("api/stat/reference", true, "reference", &json!([1])).is_ok());
    assert!(ask("api/stat/reference", true, "reference", &json!([1.5])).is_err());
}

#[test]
fn the_presence_filter_keeps_its_meaning() {
    let rows =
        |n: Value| ask("api/stat/pca", false, "min_samples", &n).unwrap()["features"].clone();
    assert_eq!(rows(json!(2)), json!([1, 2]));
    assert_eq!(rows(json!(1)), json!([0, 1, 2]));
    assert_eq!(rows(json!(0)), rows(json!(1)));
}
