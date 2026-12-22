//! Inputs of the Flow plan compiler as JSON: the facts of a file from its `file info` document, and the options.
//! The page's side of `flow auto`: the same mapping as `facts_of` of mzlab-cli (tests/test_flowplan_wasm.py compares the bytes of both).
use mzlab_core::error::Result;
use mzlab_core::flow::auto::{compile, Facts, Options};
#[cfg(feature = "tp")]
pub use mzlab_core::flow::auto_input::tp_request;
pub use mzlab_core::flow::auto_input::{facts_list, options};
use mzlab_core::flow::auto_json;
pub use mzlab_core::flow::facts_of_info;
use mzlab_core::json;
use mzlab_core::step::{registry_from_value, Step};

/// The step registry of the page (`registry_json`).
pub fn registry(steps_json: &str) -> Result<Vec<Step>> {
    registry_from_value(&json::parse(steps_json.as_bytes())?)
}

/// The `flowauto/1` document for `files`.
pub fn auto_from_json(files: &[Facts], opts: &Options, steps_json: &str) -> Result<String> {
    Ok(auto_json(&compile(files, opts, &registry(steps_json)?)?))
}
