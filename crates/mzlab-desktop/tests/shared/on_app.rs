//! Shared: a route of the app called with a text body: the text, or the key of the error.

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;

pub fn on_app(st: &State, op: &str, body: &str) -> Result<String, String> {
    match st.rpc(op, &json!({"body": body}), &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => Err(e.key.to_string()),
    }
}
