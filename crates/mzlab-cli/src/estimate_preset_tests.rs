//! `current` and `current_from` of `estimate/1`: the plan's own value, else the value of the preset the instance names, and the table of those
//! values checked against the registry of the steps.

use mzlab_core::json::{self, Value};

use crate::flow::steps;

#[test]
fn the_preset_values_of_the_estimate_are_those_of_the_registry() {
    let reg = steps();
    for (step, preset, param, value) in mzlab_core::estimates::PRESET_VALUES {
        let s = reg
            .iter()
            .filter(|s| s.id == *step)
            .max_by_key(|s| s.version)
            .unwrap();
        let p = s
            .presets
            .iter()
            .find(|p| p.id == *preset)
            .unwrap_or_else(|| panic!("{step} has no preset {preset}"));
        let w = p
            .params
            .iter()
            .find(|(k, _)| k == param)
            .unwrap_or_else(|| panic!("{preset} writes no {param}"));
        assert_eq!(w.1.f64(), Some(*value), "{step} {preset} {param}");
    }
}

#[test]
fn current_is_the_plan_value_else_the_preset_value_with_its_source() {
    let plan = r#"{"steps":[{"id":"d1","step":"features.detect","preset":"nominal","params":{}},{"id":"d2","step":"features.detect","preset":"hr","params":{"floor":5000}},{"id":"d3","step":"features.detect","params":{}},{"id":"d4","step":"features.detect","preset":"lr","params":{}}]}"#;
    let v = json::parse(
        mzlab_core::estimates::route(&super::synthetic_body("Da", plan))
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let cur = |inst: &str| {
        let p = v
            .get("params")
            .unwrap()
            .arr()
            .iter()
            .find(|p| {
                p.get("instance").and_then(Value::str) == Some(inst)
                    && p.get("param").and_then(Value::str) == Some("floor")
            })
            .unwrap()
            .clone();
        (
            p.get("current").and_then(Value::f64),
            p.get("current_from")
                .and_then(Value::str)
                .map(str::to_string),
        )
    };
    assert_eq!(cur("d1"), (Some(1000.0), Some("preset".to_string())));
    assert_eq!(cur("d2"), (Some(5000.0), Some("plan".to_string())));
    assert_eq!(cur("d3"), (None, None));
    // `lr` leaves the levels to the files
    assert_eq!(cur("d4"), (None, None));
}
