//! Reserved for the fingerprint report. Null means no engine payload yet.
use super::{Result, Value};

pub(super) fn evaluate(_inputs: &Value, _settings: &Value) -> Result<Value> {
    Ok(Value::Null)
}
