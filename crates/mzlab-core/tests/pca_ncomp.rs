//! Group ellipses need two score coordinates. Check the count before fitting.
use mzlab_core::statroute::stat_route;
use serde_json::{json, Value};

fn grouped(count: Option<Value>) -> Result<Value, String> {
    let mut body = json!({
        "matrix": [[1,2,3,4,5,6,7,8], [1,3,2,4,6,5,8,7]],
        "roles": vec!["sample"; 8],
        "groups": ["a","a","a","a","b","b","b","b"]
    });
    if let Some(value) = count {
        body["ncomp"] = value;
    }
    stat_route("api/stat/pca", &body.to_string())
        .unwrap()
        .map(|answer| serde_json::from_str(&answer).unwrap())
}

#[test]
fn reject_invalid_component_counts_before_grouping() {
    for n in json!([-1, 0, 1, 1.5, 2.5, 20.5, 21, 1e100, "NaN", "2,5", null])
        .as_array()
        .unwrap()
    {
        let error = grouped(Some(n.clone())).unwrap_err();
        let body: Value = serde_json::from_str(&error).unwrap();
        assert!(body["error"].as_str().unwrap().contains("ncomp"), "{n}");
    }
}

#[test]
fn default_and_endpoints_preserve_grouped_scores() {
    let default = grouped(None).unwrap();
    assert_eq!(default, grouped(Some(json!(5))).unwrap());
    for n in [2, 20] {
        let body = grouped(Some(json!(n))).unwrap();
        assert_eq!(body["scores"][0].as_array().unwrap().len(), 2);
        assert_eq!(body["ellipses"], default["ellipses"]);
        assert!(body["ellipses"]["a"].is_object());
    }
}
