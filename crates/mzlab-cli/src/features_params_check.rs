//! The `--params` file of `features`, read once before the engine: the engine keeps its default for a key it does not know or a value it cannot
//! use, so a typo used to give the table of the defaults with exit 0. Here each one is a usage error that says what to write.

use mzlab_core::flow::value_text;
use mzlab_core::json::{parse, Value};
use mzlab_feat::recipe::Recipe;

/// The keys of the top object: the numbers and switches of the panel "Pipeline" and `layers`.
const KEYS: [&str; 19] = [
    "polarity",
    "mode",
    "preset",
    "floor",
    "min_height",
    "min_points",
    "ppm",
    "rt_tol",
    "fill",
    "centroid",
    "recenter",
    "dedup",
    "dedup_overlap",
    "mz_offset",
    "rt_ref",
    "ms2_spectrum",
    "ms2_background",
    "levels",
    "layers",
];

const STEPS: [&str; 4] = [
    "features.detect",
    "features.align",
    "features.gapfill",
    "features.ms2_link",
];

/// `Err` with the message of the first key or value of the file `path` that the run would not use.
pub(super) fn check(path: &str, text: &str) -> Result<(), String> {
    let Ok(Value::Obj(fields)) = parse(text.as_bytes()) else {
        return Err(format!(
            "{path}: the params file is not a JSON object (error.badRecipe)"
        ));
    };
    once(path, &fields)?;
    for (k, v) in &fields {
        if !KEYS.contains(&k.as_str()) {
            return Err(unknown(path, k, v));
        }
        if let Some(needs) = needs(k, v) {
            return Err(format!(
                "{path}: \"{k}\" needs {needs}, not {}",
                value_text(v)
            ));
        }
        if k == "layers" {
            layers(path, v)?;
        }
    }
    Ok(())
}

/// A key written twice: only one of the two values would count.
fn once(path: &str, fields: &[(String, Value)]) -> Result<(), String> {
    for (i, (k, _)) in fields.iter().enumerate() {
        if fields[..i].iter().any(|f| f.0 == *k) {
            return Err(format!("{path}: \"{k}\" is written twice"));
        }
    }
    Ok(())
}

/// What `k` needs when `v` is a value the engine would drop; `mode` and `preset` are refused by the engine itself.
fn needs(k: &str, v: &Value) -> Option<&'static str> {
    let number = v.f64().filter(|x| x.is_finite());
    let word = |words: &[&str]| v.str().is_some_and(|s| words.contains(&s));
    let (ok, needs) = match k {
        "polarity" => (
            matches!(v, Value::Null) || number.is_some_and(|x| x.abs() == 1.0),
            "1, -1 or null",
        ),
        "floor" | "min_height" | "ppm" | "rt_tol" => {
            (number.is_some_and(|x| x > 0.0), "a number above 0")
        }
        "min_points" => (
            number.is_some_and(|x| x >= 1.0 && x.fract() == 0.0),
            "a whole number from 1",
        ),
        "dedup_overlap" => (
            number.is_some_and(|x| (0.0..=1.0).contains(&x)),
            "a number from 0 to 1",
        ),
        "fill" | "ms2_background" => (v.bool().is_some(), "true or false"),
        "centroid" => (word(&["auto", "on", "off"]), "\"auto\", \"on\" or \"off\""),
        "recenter" | "dedup" => (word(&["auto", "off"]), "\"auto\" or \"off\""),
        "ms2_spectrum" => (word(&["best", "consensus"]), "\"best\" or \"consensus\""),
        "levels" => (word(&["fixed"]), "\"fixed\""),
        "mz_offset" => (
            v.str()
                .is_some_and(|t| mzlab_core::mzcal::Spec::parse(t).is_ok()),
            "a text: \"0\", a number of Da or \"auto:MZ[@RT]\"",
        ),
        "rt_ref" => (
            v.str()
                .is_some_and(|t| mzlab_feat::rtref_align::parse(t).is_some()),
            "a text: \"off\" or \"MZ@RT[:S]\"",
        ),
        _ => (true, ""),
    };
    (!ok).then_some(needs)
}

/// `layers`: each entry names a feature step and its `params`; the engine refuses unknown names and bad values of `params` itself.
fn layers(path: &str, v: &Value) -> Result<(), String> {
    if !matches!(v, Value::Arr(_)) {
        return Err(format!(
            "{path}: \"layers\" is not a list (error.badRecipe)"
        ));
    }
    for layer in v.arr() {
        let Value::Obj(fields) = layer else {
            return Err(format!(
                "{path}: a layer is not a JSON object (error.badRecipe)"
            ));
        };
        once(path, fields)?;
        if let Some((k, _)) = fields.iter().find(|f| f.0 != "step" && f.0 != "params") {
            return Err(format!(
                "{path}: unknown key \"{k}\" in a layer; a layer has \"step\" and \"params\""
            ));
        }
        let step = layer.get("step").and_then(Value::str).unwrap_or("");
        if !STEPS.contains(&step) {
            return Err(format!(
                "{path}: unknown step \"{step}\" in a layer; steps: {}",
                STEPS.join(", ")
            ));
        }
        if let Some(Value::Obj(params)) = layer.get("params") {
            once(path, params)?;
        }
    }
    Ok(())
}

/// A key the top object does not have: when it is a parameter of one step, the `layers` form that sets it.
fn unknown(path: &str, k: &str, v: &Value) -> String {
    let said = format!("{path}: unknown key \"{k}\" in the params file");
    let one = [(k.to_string(), v.clone())];
    let of = STEPS.iter().find(|step| {
        let tried = mzlab_feat::steps::recipe_map::apply(&mut Recipe::default(), step, &one);
        tried.map_or_else(|e| e.key != "err.flow.param.unknown", |()| true)
    });
    match of {
        Some(step) => format!(
            "{said}\nhint: it is a setting of one step: {{\"layers\": [{{\"step\": \"{step}\", \"params\": {{\"{k}\": {}}}}}]}}",
            value_text(v)
        ),
        None => format!("{said}\nhint: the keys are {}", KEYS.join(", ")),
    }
}

#[cfg(test)]
#[path = "features_params_check_tests.rs"]
mod tests;
