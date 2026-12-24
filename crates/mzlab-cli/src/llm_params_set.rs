//! `llm params ... --emit-set PLAN.json`: the `param-proposal/1` of the rules as `--set INSTANCE.NAME=VALUE` lines for the instances of a plan, the
//! way `estimate --emit-set` prints its own. Nothing is applied or written: each line carries its rule, confidence and limits check as a comment,
//! and a proposal for a step the plan does not hold is a comment line, so the user decides what to pass to `flow check` and `flow run`.

use mzlab_core::error::Error;
use mzlab_core::flow::value_text;
use mzlab_core::json::{parse, Value};

use crate::Outcome;

/// The plan at `path`: a JSON object with a `steps` array.
pub(crate) fn plan_of(path: &str) -> Result<Value, Outcome> {
    let bytes = std::fs::read(path).map_err(|e| {
        Outcome::fail_error(&Error::new("err.flow.io").with("detail", format!("{path}: {e}")))
    })?;
    match parse(&bytes) {
        Ok(v) if matches!(v.get("steps"), Some(Value::Arr(_))) => Ok(v),
        Ok(_) => Err(Outcome::fail_error(
            &Error::new("err.flow.shape")
                .with("path", "steps")
                .with("expected", "array"),
        )),
        Err(_) => Err(Outcome::fail_error(&Error::new("err.flow.json"))),
    }
}

/// A value as a `--set` word: a pair is `a,b`, a text is bare.
fn word(v: &Value) -> String {
    match v {
        Value::Arr(a) => a.iter().map(word).collect::<Vec<_>>().join(","),
        Value::Str(s) => s.clone(),
        v => value_text(v),
    }
}

/// The step id without its version (`features.detect@3` -> `features.detect`).
fn bare(step: &str) -> &str {
    step.split('@').next().unwrap_or(step)
}

/// The lines for the proposals in `proposal` (a `param-proposal/1` text) and the instances of `plan`, in proposal order then plan order.
pub(crate) fn set_lines(proposal: &str, plan: &Value) -> Result<String, String> {
    let doc = parse(proposal.as_bytes()).map_err(|e| e.to_string())?;
    let instances = plan.get("steps").map_or(&[][..], Value::arr);
    let mut out = String::new();
    for p in doc.get("proposals").map_or(&[][..], Value::arr) {
        let s = |k: &str| p.get(k).and_then(Value::str).unwrap_or("");
        let value = p.get("value").map(word).unwrap_or_default();
        let only = match s("algorithm") {
            "" => String::new(),
            a => format!(", {a} only"),
        };
        let limits = match p.get("range_ok") {
            Some(Value::Bool(false)) => ", outside the step limits",
            _ => "",
        };
        let note = format!("{} {} confidence{only}{limits}", s("rule"), s("confidence"));
        let ids: Vec<&str> = instances
            .iter()
            .filter(|i| i.get("step").and_then(Value::str).map(bare) == Some(bare(s("step"))))
            .filter_map(|i| i.get("id").and_then(Value::str))
            .collect();
        if ids.is_empty() {
            out += &format!(
                "# not in the plan: {}.{}={value}   # {note}\n",
                bare(s("step")),
                s("name")
            );
        }
        for id in ids {
            out += &format!("--set {id}.{}={value}   # {note}\n", s("name"));
        }
    }
    Ok(out)
}

/// The answer of `llm params --emit-set`: the lines on stdout.
pub(crate) fn lines(proposal: &str, plan: &Value) -> Outcome {
    match set_lines(proposal, plan) {
        Ok(t) => Outcome::ok(t.into_bytes()),
        Err(e) => Outcome::fail(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposals_become_set_lines_for_the_plan_instances() {
        let proposal = r#"{"schema":"param-proposal/1","proposals":[
{"step":"features.detect@3","algorithm":"masstrace","name":"floor","value":1000,"rule":"R-floor-1","signals":["s"],"confidence":"high","range_ok":true,"proof":"inspection:f0"},
{"step":"features.align@1","name":"rt_warp","value":"piecewise","rule":"R-align-2","signals":["s"],"confidence":"low","range_ok":false,"proof":"inspection:f0"},
{"step":"features.detect@3","name":"rt_range","value":[1,20],"rule":"R-rt-1","signals":["s"],"confidence":"medium","range_ok":true,"proof":"inspection:f0"},
{"step":"tp.dig_lr@1","name":"tol_da","value":0.5,"rule":"R-dig-1","signals":["s"],"confidence":"low","range_ok":true,"proof":"inspection:f0"}]}"#;
        let plan = parse(
            br#"{"steps":[{"id":"pos","step":"features.detect@3"},{"id":"neg","step":"features.detect@1"},{"id":"al","step":"features.align@1"}]}"#,
        )
        .unwrap();
        let want = "--set pos.floor=1000   # R-floor-1 high confidence, masstrace only
--set neg.floor=1000   # R-floor-1 high confidence, masstrace only
--set al.rt_warp=piecewise   # R-align-2 low confidence, outside the step limits
--set pos.rt_range=1,20   # R-rt-1 medium confidence
--set neg.rt_range=1,20   # R-rt-1 medium confidence
# not in the plan: tp.dig_lr.tol_da=0.5   # R-dig-1 low confidence
";
        assert_eq!(set_lines(proposal, &plan).unwrap(), want);
    }
}
