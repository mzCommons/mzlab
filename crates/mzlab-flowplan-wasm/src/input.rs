//! Inputs of the Flow plan compiler as JSON: the facts of a file from its `file info` document, and the options.
//! The page's side of `flow auto`: the same mapping as `facts_of` of mzlab-cli (tests/test_flowplan_wasm.py compares the bytes of both).
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::auto::{compile, Facts, Library, Options};
use mzlab_core::flow::auto_json;
pub use mzlab_core::flow::facts_of_info;
use mzlab_core::json;
use mzlab_core::step::{registry_from_value, Step};

/// The `flowauto/1` document for `files`, `libraries` (`[{"name","sha256","bytes"}]`) and the options of the Flow button; `steps_json` is the step registry
/// of the page (`registry_json`).
pub fn auto_from_json(
    files: &[Facts],
    preset: &str,
    libraries: &str,
    sets: &[String],
    steps_json: &str,
) -> Result<String> {
    let reg: Vec<Step> = registry_from_value(&json::parse(steps_json.as_bytes())?)?;
    let mut libs = Vec::new();
    for l in json::parse(libraries.as_bytes())?.arr() {
        let s = |k: &str| l.get(k).and_then(|v| v.str()).unwrap_or("").to_string();
        if s("name").is_empty() {
            return Err(Error::new("err.flow.auto.preset").with("preset", "libraries"));
        }
        libs.push(Library {
            name: s("name"),
            sha256: s("sha256"),
            bytes: l.get("bytes").and_then(|v| v.f64()).map(|b| b as u64),
        });
    }
    let opts = Options {
        preset: preset.into(),
        libraries: libs,
        sets: sets.to_vec(),
        ..Options::default()
    };
    Ok(auto_json(&compile(files, &opts, &reg)?))
}
