//! Resolve a batch before applying any changes. A position is never an acquisition ID.
use super::{json::bad, Sample};
use crate::{error::Result, runname::base};

fn matches(key: &Sample, row: &Sample) -> bool {
    if !key.sha256.is_empty() && !key.sha256.eq_ignore_ascii_case(&row.sha256) {
        return false;
    }
    if !key.injection_id.is_empty() && key.injection_id != row.injection_id {
        return false;
    }
    if key.sha256.is_empty()
        && key.injection_id.is_empty()
        && (base(&key.file).is_empty() || base(&key.file) != base(&row.file))
    {
        return false;
    }
    (key.sub.is_empty() || key.sub == row.sub)
        && (key.channel_id.is_empty() || key.channel_id == row.channel_id)
        && (key.polarity.is_none() || key.polarity == row.polarity)
        && (key.experiment_id.is_empty() || key.experiment_id == row.experiment_id)
        && (key.phase_id.is_empty() || key.phase_id == row.phase_id)
}

/// Return one distinct target per requested acquisition, in request order.
/// Resolve against the entire table, even for the last request: an earlier
/// selection must never make an ambiguous key look unique.
pub fn resolve_samples(keys: &[Sample], targets: &[Sample]) -> Result<Vec<usize>> {
    let mut taken = vec![false; targets.len()];
    let mut result = Vec::with_capacity(keys.len());
    for key in keys {
        let mut hits = targets
            .iter()
            .enumerate()
            .filter(|(_, row)| matches(key, row));
        let error = || bad().with("file", &key.file);
        let (i, _) = hits.next().ok_or_else(error)?;
        if hits.next().is_some() || taken[i] {
            return Err(error());
        }
        taken[i] = true;
        result.push(i);
    }
    Ok(result)
}

/// The browser and native routes take two samples/1 documents in display
/// order. Return zero-based target indices in key order, never injection order.
pub(super) fn route(input: &str) -> Result<String> {
    let v = crate::json::parse(input.as_bytes())?;
    let read = |name: &str| {
        let doc = v.get(name).ok_or_else(bad)?;
        if !matches!(doc.get("samples"), Some(crate::json::Value::Arr(_))) {
            return Err(bad());
        }
        super::from_value(doc)
    };
    let indices = resolve_samples(&read("keys")?, &read("targets")?)?;
    Ok(format!(
        "[{}]",
        indices
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(",")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samples::{from_json, to_json};

    #[test]
    fn browser_route_keeps_request_order_and_rejects_bad_documents() {
        let a = Sample::new("first", "aa", 1);
        let b = Sample::new("second", "bb", 2);
        let targets = to_json(&[a.clone(), b.clone()]);
        let keys = to_json(std::slice::from_ref(&b));
        let run = |keys: &str| {
            super::super::route_all(
                "resolve_samples",
                &format!(r#"{{"keys":{keys},"targets":{targets}}}"#),
            )
        };
        assert_eq!(run(&keys).unwrap(), "[1]");
        let mut first = a;
        first.order = 3;
        assert_eq!(run(&to_json(&[b.clone(), first])).unwrap(), "[1,0]");
        assert!(run(&to_json(&[b.clone(), b])).is_err());
        assert!(run(r#"{"schema":"samples/1","samples":false}"#).is_err());
    }

    #[test]
    fn study_keys_survive_reordering_and_renaming() {
        let mut a = Sample::new("first/raw", "aa", 1);
        assert!(!to_json(std::slice::from_ref(&a)).contains("injection_id"));
        a.experiment_id = "series A".into();
        a.phase_id = "light".into();
        a.condition_id = "control".into();
        a.reactor_id = "R".into();
        a.sample_id = "S".into();
        a.injection_id = "I".into();
        a.channel_id = "positive".into();
        a.sub = "left".into();
        a.set_time(Some(0.0), "h");
        let mut b = a.clone();
        b.order = 2;
        b.channel_id = "negative".into();
        b.file = "other/raw".into();
        b.set_time(None, "h");
        let doc = to_json(&[b.clone(), a.clone()]);
        let saved = from_json(doc.as_bytes()).unwrap();
        assert_eq!(saved, [a.clone(), b.clone()]);
        assert_eq!(doc, to_json(&saved));
        b.file = "renamed".into();
        b.sha256 = "AA".into();
        assert_eq!(resolve_samples(&[b, a], &saved).unwrap(), [1, 0]);
    }

    #[test]
    fn conflicts_duplicates_and_ambiguous_names_are_atomic_errors() {
        let mut a = Sample::new("folder/a.raw", "aa", 1);
        a.injection_id = "first".into();
        let mut b = Sample::new("other/a.raw", "bb", 2);
        b.injection_id = "second".into();
        let rows = [a.clone(), b.clone()];
        let legacy = Sample::new("a.raw", "", 0);
        assert!(resolve_samples(&[a.clone(), legacy.clone()], &rows).is_err());
        assert_eq!(resolve_samples(&[legacy], &rows[..1]).unwrap(), [0]);
        assert!(resolve_samples(&[a.clone(), a.clone()], &rows).is_err());
        a.sha256 = b.sha256;
        assert!(resolve_samples(&[a], &rows).is_err());
    }
}
