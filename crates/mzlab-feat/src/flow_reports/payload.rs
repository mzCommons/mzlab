//! Enrich the same readiness document on native and in the on-demand module.
mod cache;
pub use cache::PayloadCache;
mod evidence;
mod messages;
#[cfg(test)]
use super::array;
use super::{bad, field, key, parse, report_payload, Result, Value, VERSION};
use mzlab_core::jsonb::{text, write};

/// Consume the exact JSON from ReportSession.run. Keep the registry and
/// readiness-only results byte-for-byte stable if no engine produces data.
pub fn with_payloads(readiness: &str) -> Result<String> {
    with_progress(readiness, |_, _| true)
}

/// Return false to stop. Poll before and after an engine so that a stop
/// during a calculation discards its result but preserves earlier reports.
pub fn with_progress(
    readiness: &str,
    progress: impl FnMut(usize, usize) -> bool,
) -> Result<String> {
    controlled(readiness, report_payload, progress, None)
}

#[cfg(test)]
fn enrich(
    readiness: &str,
    evaluate: impl FnMut(&str, &Value, &Value) -> Result<Value>,
) -> Result<String> {
    controlled(readiness, evaluate, |_, _| true, None)
}

fn controlled(
    readiness: &str,
    evaluate: impl FnMut(&str, &Value, &Value) -> Result<Value>,
    progress: impl FnMut(usize, usize) -> bool,
    mut cache: Option<&mut PayloadCache>,
) -> Result<String> {
    let mut doc = parse(readiness.as_bytes())?;
    if key(&doc, "schema")? != VERSION {
        return Err(bad());
    }
    let Value::Obj(entries) = &mut doc else {
        return Err(bad());
    };
    let index = entries
        .iter()
        .position(|(k, _)| k == "nodes")
        .ok_or_else(bad)?;
    let Value::Arr(mut nodes) = std::mem::replace(&mut entries[index].1, Value::Null) else {
        return Err(bad());
    };
    if nodes.is_empty() {
        return Ok(readiness.to_owned());
    }
    let inputs = field(&doc, "inputs")?;
    if let Some(session) = cache.as_deref_mut() {
        session.prepare(inputs);
    }
    let changed = fill(&mut nodes, inputs, evaluate, progress, cache)?;
    if !changed {
        return Ok(readiness.to_owned());
    }
    let Value::Obj(entries) = &mut doc else {
        return Err(bad());
    };
    entries[index].1 = Value::Arr(nodes);
    Ok(write(&doc))
}

fn fill(
    nodes: &mut [Value],
    inputs: &Value,
    mut evaluate: impl FnMut(&str, &Value, &Value) -> Result<Value>,
    mut progress: impl FnMut(usize, usize) -> bool,
    mut cache: Option<&mut PayloadCache>,
) -> Result<bool> {
    let mut changed = false;
    let mut cancelled = false;
    let total = nodes.len();
    for (done, node) in nodes.iter_mut().enumerate() {
        if !cancelled && !progress(done, total) {
            cancelled = true;
        }
        if node.get("payload").is_some() || node.get("summary").is_some() {
            return Err(bad());
        }
        let status = key(node, "status")?;
        if status == "failed" {
            continue;
        }
        if cancelled || status == "cancelled" {
            cancelled = true;
            mark(node, "cancelled", "err.flow.cancelled")?;
            changed = true;
            continue;
        }
        let id = key(node, "id")?.to_owned();
        let settings = field(node, "settings")?;
        // Registry clients may request readiness before selecting targets.
        if id == "occurrence" && settings.get("targets").is_none() {
            continue;
        }
        let mut run = || evaluate(&id, inputs, settings);
        let payload = match cache.as_deref_mut() {
            Some(session) => session.get_or_run(node, run),
            None => run(),
        };
        if !progress(done, total) {
            mark(node, "cancelled", "err.flow.cancelled")?;
            cancelled = true;
            changed = true;
            continue;
        }
        let Value::Obj(fields) = node else {
            return Err(bad());
        };
        match payload {
            Ok(Value::Null) => continue,
            Ok(value) => {
                let summary = evidence::summary(&id, fields, &value, inputs);
                fields.push(("summary".into(), summary));
                fields.push(("payload".into(), value));
            }
            Err(error) if error.key == "err.flow.cancelled" => {
                cancelled = true;
                mark(node, "cancelled", "err.flow.cancelled")?;
            }
            Err(error) => {
                // too many rows for the memory is not a wrong input: say which of the two it is
                let memory = error.key == "error.memoryBudget";
                let reason = if memory {
                    &error.key
                } else {
                    "engine_error"
                };
                mark(node, "failed", reason)?;
            }
        }
        changed = true;
    }
    if !cancelled {
        progress(total, total);
    }
    Ok(changed)
}

// Replace the readiness reason so a node always has one unambiguous reason.
fn mark(node: &mut Value, state: &str, reason: &str) -> Result<()> {
    let Value::Obj(fields) = node else {
        return Err(bad());
    };
    let status = fields
        .iter_mut()
        .find(|(k, _)| k == "status")
        .ok_or_else(bad)?;
    status.1 = text(state);
    fields.retain(|(k, _)| k != "reason");
    fields.push(("reason".into(), text(reason)));
    Ok(())
}

#[test]
fn cancel_stops_the_batch_and_keeps_finished_results() {
    let input = r#"{"schema":"flow-reports/1","inputs":{"files":[],"rows":[]},"nodes":[
        {"id":"quality","settings":{},"status":"partial"},
        {"id":"mixtures","settings":{},"status":"ready"},
        {"id":"coverage","settings":{},"status":"partial"},
        {"id":"paired","settings":{},"status":"failed","reason":"invalid_settings"}
    ]}"#;
    let mut calls = Vec::new();
    let result = enrich(input, |id, _, _| {
        calls.push(id.to_owned());
        if id == "quality" {
            return parse(b"{}");
        }
        Err(mzlab_core::Error::new("err.flow.cancelled"))
    })
    .unwrap();
    assert_eq!(calls, ["quality", "mixtures"]);
    let doc = parse(result.as_bytes()).unwrap();
    let nodes = array(&doc, "nodes").unwrap();
    assert!(nodes[0].get("payload").is_some());
    assert!(nodes[0].get("summary").is_some());
    for node in &nodes[1..3] {
        assert_eq!(key(node, "status").unwrap(), "cancelled");
        assert_eq!(key(node, "reason").unwrap(), "err.flow.cancelled");
        assert!(node.get("payload").is_none() && node.get("summary").is_none());
    }
    assert_eq!(key(&nodes[3], "reason").unwrap(), "invalid_settings");
}

#[test]
fn engine_errors_are_local() {
    let input = r#"{"schema":"flow-reports/1","inputs":{"files":[],"rows":[],"quantities":{}},"nodes":[{"id":"occurrence","settings":{"targets":false},"status":"partial"},{"id":"coverage","settings":{},"status":"partial"}]}"#;
    let out = with_payloads(input).unwrap();
    let v = parse(out.as_bytes()).unwrap();
    let nodes = array(&v, "nodes").unwrap();
    assert_eq!(key(&nodes[0], "reason").unwrap(), "engine_error");
    assert_eq!(
        key(field(&nodes[1], "payload").unwrap(), "schema").unwrap(),
        "coverage/1"
    );
    assert!(with_payloads(&out).is_err());
}

#[test]
fn a_report_too_large_for_the_memory_says_so() {
    let input = r#"{"schema":"flow-reports/1","inputs":{"files":[],"rows":[]},"nodes":[
        {"id":"blank","settings":{},"status":"ready"},{"id":"quality","settings":{},"status":"ready"}]}"#;
    let result = controlled(
        input,
        |id, _, _| match id {
            "blank" => Err(super::Error::memory_budget()),
            _ => parse(b"{}"),
        },
        |_, _| true,
        None,
    )
    .unwrap();
    let v = parse(result.as_bytes()).unwrap();
    let nodes = array(&v, "nodes").unwrap();
    assert_eq!(key(&nodes[0], "reason").unwrap(), "error.memoryBudget");
    assert_eq!(key(&nodes[1], "status").unwrap(), "ready");
}

#[test]
fn stop_during_evaluation_discards_only_unfinished_reports() {
    let input = r#"{"schema":"flow-reports/1","inputs":{"files":[],"rows":[]},"nodes":[
        {"id":"quality","settings":{},"status":"partial"},
        {"id":"mixtures","settings":{},"status":"ready"},
        {"id":"coverage","settings":{},"status":"partial"}
    ]}"#;
    let calls = std::cell::Cell::new(0);
    let result = controlled(
        input,
        |_, _, _| {
            calls.set(calls.get() + 1);
            parse(b"{}")
        },
        |done, total| {
            assert_eq!(total, 3);
            assert!(done <= 1);
            calls.get() < 2
        },
        None,
    )
    .unwrap();
    assert_eq!(calls.get(), 2);
    let doc = parse(result.as_bytes()).unwrap();
    let nodes = array(&doc, "nodes").unwrap();
    assert!(nodes[0].get("payload").is_some());
    for node in &nodes[1..] {
        assert_eq!(key(node, "status").unwrap(), "cancelled");
        assert_eq!(key(node, "reason").unwrap(), "err.flow.cancelled");
        assert!(node.get("payload").is_none());
    }
}
