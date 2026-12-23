//! Session-local engine results. Never trust a digest supplied by a caller.
use super::{key, parse, report_payload, write, Result, Value};
use mzlab_core::budget::sha256;

const MAX_REQUEST: usize = 16 * 1024 * 1024;
const MAX_SLOT: usize = 512 * 1024;

// Do not conflate overflowed numbers with JSON null. Stop before building
// a second large payload. The final encoded length is checked separately.
fn fits(value: &Value, left: &mut usize) -> bool {
    let mut spend = |n| {
        let ok = *left >= n;
        *left = left.saturating_sub(n);
        ok
    };
    if !spend(1) {
        return false;
    }
    match value {
        Value::Num(n) => n.is_finite(),
        Value::Str(s) => spend(s.len()),
        Value::Arr(items) => items.iter().all(|v| fits(v, left)),
        Value::Obj(entries) => entries.iter().all(|(k, v)| {
            if *left < k.len() {
                return false;
            }
            *left -= k.len();
            fits(v, left)
        }),
        _ => true,
    }
}

struct Slot {
    id: String,
    node: [u8; 32],
    payload: String,
}

/// Retain at most one small serialized result per registered engine.
/// The session ends when its owner drops it. One-shot clients stay stateless.
#[derive(Default)]
pub struct PayloadCache {
    inputs: Option<[u8; 32]>,
    slots: Vec<Slot>,
}

impl PayloadCache {
    pub fn run(&mut self, readiness: &str) -> Result<String> {
        self.run_with(readiness, report_payload)
    }

    fn run_with(
        &mut self,
        readiness: &str,
        evaluate: impl FnMut(&str, &Value, &Value) -> Result<Value>,
    ) -> Result<String> {
        if readiness.len() > MAX_REQUEST {
            return super::controlled(readiness, evaluate, |_, _| true, None);
        }
        super::controlled(readiness, evaluate, |_, _| true, Some(self))
    }

    pub(super) fn prepare(&mut self, inputs: &Value) {
        // Cover projected metadata even when the readiness key omits a field.
        let mut budget = MAX_REQUEST;
        if !fits(inputs, &mut budget) {
            self.inputs = None;
            self.slots.clear();
            return;
        }
        let digest = sha256(write(inputs).as_bytes());
        if self.inputs != Some(digest) {
            self.slots.clear();
            self.inputs = Some(digest);
        }
    }

    pub(super) fn get_or_run(
        &mut self,
        node: &Value,
        run: impl FnOnce() -> Result<Value>,
    ) -> Result<Value> {
        let id = key(node, "id")?;
        let mut budget = MAX_REQUEST;
        if self.inputs.is_none()
            || !fits(node, &mut budget)
            || !super::super::REPORTS.iter().any(|r| r.0 == id)
        {
            return run();
        }
        let digest = sha256(write(node).as_bytes());
        if let Some(index) = self.slots.iter().position(|slot| slot.id == id) {
            let prior = self.slots.swap_remove(index);
            if prior.node == digest {
                let value = parse(prior.payload.as_bytes())?;
                self.slots.push(prior);
                return Ok(value);
            }
        }
        let value = run()?;
        let mut budget = MAX_SLOT;
        if !value.is_null() && fits(&value, &mut budget) {
            let payload = write(&value);
            if payload.len() <= MAX_SLOT {
                self.slots.push(Slot {
                    id: id.to_owned(),
                    node: digest,
                    payload,
                });
            }
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RUN: &str = r#"{"schema":"flow-reports/1","inputs":{"files":[],"rows":[],"quantities":{}},"nodes":[{"id":"quality","version":1,"settings":{},"status":"partial"},{"id":"coverage","version":1,"settings":{},"status":"partial"}]}"#;

    #[test]
    fn only_changed_engines_run_and_results_stay_identical() {
        let mut cache = PayloadCache::default();
        let mut execute = |doc: &str, expected: &[&str]| {
            let mut calls = Vec::new();
            let result = cache
                .run_with(doc, |id, inputs, settings| {
                    calls.push(id.to_owned());
                    report_payload(id, inputs, settings)
                })
                .unwrap();
            assert_eq!(calls, expected);
            assert_eq!(result, super::super::super::with_payloads(doc).unwrap());
        };
        let both = ["quality", "coverage"];
        execute(RUN, &both);
        execute(RUN, &[]);
        let version = RUN.replacen("\"version\":1", "\"version\":2", 1);
        execute(&version, &["quality"]);
        let settings = version.replacen("\"settings\":{}", "\"settings\":{\"x\":1}", 1);
        execute(&settings, &["quality"]);
        execute(&settings.replace("\"files\"", "\"new\":0,\"files\""), &both);
    }

    #[test]
    fn cancellation_precedes_cached_hits_and_failures_retry() {
        let mut cache = PayloadCache::default();
        cache.run_with(RUN, |_, _, _| parse(b"{}")).unwrap();
        let changed = RUN.replacen("\"version\":1", "\"version\":2", 1);
        let cancelled = cache
            .run_with(&changed, |id, _, _| {
                assert_eq!(id, "quality");
                Err(mzlab_core::Error::new("err.flow.cancelled"))
            })
            .unwrap();
        assert_eq!(cancelled.matches("err.flow.cancelled").count(), 2);
        for _ in 0..2 {
            let failed = cache
                .run_with(&changed, |id, _, _| {
                    assert_eq!(id, "quality");
                    Err(super::super::bad())
                })
                .unwrap();
            assert!(failed.contains("engine_error"));
        }
        let enriched = cache.run(RUN).unwrap();
        assert!(cache.run(&enriched).is_err());
    }

    #[test]
    fn skip_missing_oversized_and_nonfinite_answers() {
        let mut cache = PayloadCache::default();
        for answer in [
            Value::Null,
            Value::Str("x".repeat(MAX_SLOT + 1)),
            Value::Num(f64::INFINITY),
        ] {
            cache.run_with(RUN, |_, _, _| Ok(answer.clone())).unwrap();
            assert!(cache.slots.is_empty());
        }
        let overflow = RUN.replace(r#""rows":[]"#, r#""rows":[1e999]"#);
        cache.run_with(&overflow, |_, _, _| parse(b"{}")).unwrap();
        assert!(cache.slots.is_empty());
    }
}
