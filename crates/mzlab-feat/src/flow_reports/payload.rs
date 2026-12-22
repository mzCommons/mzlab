//! Enrich the same readiness document on native and in the on-demand module.
mod cache;
pub use cache::PayloadCache;
mod evidence;
mod messages;
use super::{array, bad, field, key, parse, report_payload, Result, Value, VERSION};
use mzlab_core::jsonb::{text, write};

/// Consume the exact JSON from ReportSession.run. Keep the registry and
/// readiness-only results byte-for-byte stable if no engine produces data.
pub fn with_payloads(readiness: &str) -> Result<String> {
    enrich(readiness, report_payload, None)
}

fn take_nodes(doc: &mut Value) -> Result<(usize, Vec<Value>)> {
    let Value::Obj(entries) = doc else {
        return Err(bad());
    };
    let index = entries
        .iter()
        .position(|(k, _)| k == "nodes")
        .ok_or_else(bad)?;
    let Value::Arr(nodes) = std::mem::replace(&mut entries[index].1, Value::Null) else {
        return Err(bad());
    };
    Ok((index, nodes))
}

fn enrich(
    readiness: &str,
    mut evaluate: impl FnMut(&str, &Value, &Value) -> Result<Value>,
    mut cache: Option<&mut PayloadCache>,
) -> Result<String> {
    let mut doc = parse(readiness.as_bytes())?;
    if key(&doc, "schema")? != VERSION {
        return Err(bad());
    }
    if array(&doc, "nodes")?.is_empty() {
        return Ok(readiness.to_owned());
    }
    let (index, mut nodes) = take_nodes(&mut doc)?;
    let inputs = field(&doc, "inputs")?;
    if let Some(session) = cache.as_deref_mut() {
        session.prepare(inputs);
    }
    let mut changed = false;
    let mut cancelled = false;
    for node in &mut nodes {
        if node.get("payload").is_some() || node.get("summary").is_some() {
            return Err(bad());
        }
        let status = key(node, "status")?;
        if status == "failed" {
            continue;
        }
        if cancelled || status == "cancelled" {
            cancelled = true;
            mark_cancelled(node)?;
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
                mark_cancelled(node)?;
            }
            Err(_) => {
                let status = fields
                    .iter_mut()
                    .find(|(k, _)| k == "status")
                    .ok_or_else(bad)?;
                status.1 = text("failed");
                fields.push(("reason".into(), text("engine_error")));
            }
        }
        changed = true;
    }
    if !changed {
        return Ok(readiness.to_owned());
    }
    let Value::Obj(entries) = &mut doc else {
        return Err(bad());
    };
    entries[index].1 = Value::Arr(nodes);
    Ok(write(&doc))
}

// A stop ends the batch. Preserve completed reports and readiness failures.
fn mark_cancelled(node: &mut Value) -> Result<()> {
    let Value::Obj(fields) = node else {
        return Err(bad());
    };
    let status = fields
        .iter_mut()
        .find(|(k, _)| k == "status")
        .ok_or_else(bad)?;
    status.1 = text("cancelled");
    fields.retain(|(k, _)| k != "reason");
    fields.push(("reason".into(), text("err.flow.cancelled")));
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
    let result = enrich(
        input,
        |id, _, _| {
            calls.push(id.to_owned());
            if id == "quality" {
                return parse(b"{}");
            }
            Err(mzlab_core::Error::new("err.flow.cancelled"))
        },
        None,
    )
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
