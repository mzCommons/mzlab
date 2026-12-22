use mzlab_core::{kendrick::units, statroute::stat_route};
use serde_json::{json, Value};

fn routes(options: Value) -> Result<Value, Value> {
    let mut body = options;
    body["features"] = json!([]);
    let run = |path| stat_route(path, &body.to_string()).unwrap();
    let answer = run("api/kmd");
    assert_eq!(answer, run("api/stat/kmd"));
    answer
        .map(|s| serde_json::from_str(&s).unwrap())
        .map_err(|s| serde_json::from_str(&s).unwrap())
}

#[test]
fn only_omitted_options_take_defaults() {
    let default = routes(json!({})).unwrap();
    assert_eq!(
        default,
        routes(json!({"unit":"CF2","tolMDa":3,"minMembers":3})).unwrap()
    );
    for u in units() {
        let result = routes(json!({"unit":u.id,"tol_mda":0,"min_members":2})).unwrap();
        assert_eq!(result["unit"]["id"], u.id);
        assert_eq!(result["tolMDa"], 0);
        assert_eq!(result["minMembers"], 2);
    }
}

#[test]
fn invalid_unit_lists_available_choices() {
    for unit in [
        json!("C2H4O"),
        json!(""),
        json!(null),
        json!(5),
        json!(false),
    ] {
        let err = routes(json!({"unit":unit})).unwrap_err();
        assert_eq!(err["error_key"], "err.stat.kmd.unit");
        assert_eq!(err["params"]["allowed"], units().map(|u| u.id).join(", "));
    }
}

#[test]
fn invalid_numbers_are_never_clamped_truncated_or_defaulted() {
    for name in ["min_members", "minMembers"] {
        for value in [
            json!(1),
            json!(1.5),
            json!(1e100),
            json!(4294967296_u64),
            json!("1,5"),
            json!(null),
        ] {
            let err = routes(json!({(name):value})).unwrap_err();
            assert_eq!(err["error_key"], "err.stat.kmd.members");
        }
    }
    for name in ["tol_mda", "tolMDa"] {
        for value in [json!(-1), json!("NaN"), json!("1,5"), json!(null)] {
            let err = routes(json!({(name):value})).unwrap_err();
            assert_eq!(err["error_key"], "err.stat.kmd.tolerance");
        }
        assert_eq!(routes(json!({(name):1.5})).unwrap()["tolMDa"], 1.5);
    }
}
