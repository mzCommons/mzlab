//! The op `sequence` of `rpc`: the rows (or, with `run`, the row of one run) of a Thermo sequence file (`.sld`) the page holds. The same `mzlab_core::sequence` calls as `mzlab-cli file sequence`,
//! so the `sequence/1` text is that of the CLI byte for byte (parity test: `tests/parity_sequence.rs`). The file is not one of the session: the page sends its bytes.

use base64::Engine;
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{text, Answer};

impl State {
    /// `sequence {name, data, run?: {name, injection_uL?, method_file?}}`: `name` is the file name, `data` its bytes in base64 (as `lr_metodo_m`); the answer is the `sequence/1` document, or the engine's error.
    pub(crate) fn op_sequence(&self, p: &Value) -> Result<Answer> {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(p["data"].as_str().unwrap_or(""))
            .map_err(|_| {
                Error::new("err.file.notSld").with("name", p["name"].as_str().unwrap_or(""))
            })?;
        let seq = mzlab_core::sequence::read(&bytes, p["name"].as_str().unwrap_or(""))?;
        // `run`: the answer is where that run sits in the sequence (`run_order/1`) instead of the table
        match p["run"]["name"].as_str() {
            Some(run) => text(mzlab_core::sequence::run_order(
                &seq,
                p["name"].as_str().unwrap_or(""),
                run,
                p["run"]["injection_uL"].as_f64(),
                p["run"]["method_file"].as_str(),
            )),
            None => text(mzlab_core::sequence::to_json(&seq)),
        }
    }
}
