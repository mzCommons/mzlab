//! The routes `finder/*` of `rpc`: the samples of the page, the identity of the ions and the proofs of their origin (`mzlab_core::samples`, `mzlab_feat::legacy`), the same
//! functions the `.wasm` calls. The text errors of `legacy` come back as `error.finder` with the English text in `detail`.

use mzlab_core::{Error, Result};
use mzlab_feat::legacy;
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{text, Answer};

impl State {
    pub(crate) fn op_finder(&self, op: &str, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        match op {
            "finder/samples" => text(mzlab_core::samples::route(s("cop"), s("input"))?),
            "finder/identity_graph" => text(legacy::identity_graph(s("payload")).map_err(user)?),
            "finder/origin_evidence" => {
                text(legacy::edge::origin_evidence(s("payload")).map_err(user)?)
            }
            _ => Err(Error::new("rpc.unknown")),
        }
    }
}

fn user(e: String) -> Error {
    Error::new("error.finder").with("detail", e)
}
