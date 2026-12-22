//! Inputs of the Flow plan compiler as JSON: the facts of a file from its `file info` document, and the options.
//! The page's side of `flow auto`: the same mapping as `facts_of` of mzlab-cli (tests/test_flowplan_wasm.py compares the bytes of both).
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::auto::{compile, Facts, Library, Options};
use mzlab_core::flow::auto_json;
pub use mzlab_core::flow::facts_of_info;
use mzlab_core::json::{self, Value};
use mzlab_core::step::{registry_from_value, Step};

/// The facts the page kept (`[flow_facts, ...]`).
pub fn facts_list(facts_json: &str) -> Result<Vec<Facts>> {
    let doc = json::parse(facts_json.as_bytes())?;
    let one = |v: &Value| {
        let s = |k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
        let n = |k: &str| v.get(k).and_then(Value::f64).filter(|b| *b >= 0.0);
        let polarity = v.get("polarity").map_or(&[][..], Value::arr);
        Facts {
            name: s("name"),
            sha256: s("sha256"),
            bytes: n("bytes").map(|b| b as u64),
            kind: s("kind"),
            acquisition: s("acquisition"),
            resolution: s("resolution"),
            polarity: polarity
                .iter()
                .filter_map(Value::f64)
                .map(|x| x as i8)
                .collect(),
            lc: s("lc"),
            windows_ok: v.get("windows_ok").and_then(Value::bool).unwrap_or(false),
            samples: n("samples").map_or(1, |n| n as u32),
            sample: s("sample"),
            functions: s("functions"),
        }
    };
    Ok(doc.arr().iter().map(one).collect())
}

/// The options of the Flow button: the preset (empty = `auto`), the libraries (`[{"name","sha256","bytes"}]`) and the edits, one `INSTANCE.NAME=VALUE` per line.
pub fn options(preset: &str, libraries: &str, sets: &str) -> Result<Options> {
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
    let edits = sets.lines().filter(|l| !l.is_empty());
    Ok(Options {
        preset: if preset.is_empty() { "auto" } else { preset }.into(),
        libraries: libs,
        sets: edits.map(String::from).collect(),
        ..Options::default()
    })
}

/// The TP option of the dialog (`flow_auto_tp`).
#[cfg(feature = "tp")]
pub fn tp_request(tp_json: &str) -> Result<mzlab_core::flow::auto_tp::TpRequest> {
    use mzlab_core::flow::auto_tp::{Candidate, TpRequest};
    let doc = json::parse(tp_json.as_bytes())?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    let candidates = doc
        .get("candidates")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|c| Candidate {
            id: text(c, "id"),
            name: text(c, "name"),
            formula: text(c, "formula"),
            smiles: text(c, "smiles"),
            synonyms: c
                .get("synonyms")
                .map_or(&[][..], Value::arr)
                .iter()
                .filter_map(|s| s.str().map(String::from))
                .collect(),
        })
        .collect();
    if text(&doc, "query").trim().is_empty() {
        return Err(Error::new("err.cli.usage").with(
            "message",
            "the TP option needs the molecule: name, synonym or formula",
        ));
    }
    let max = doc.get("max").and_then(Value::f64).unwrap_or(0.0);
    if !(0.0..=1000.0).contains(&max) {
        return Err(
            Error::new("err.cli.usage").with("message", "max needs a whole number from 1 to 1000")
        );
    }
    Ok(TpRequest {
        query: text(&doc, "query"),
        candidates,
        adduct: text(&doc, "adduct"),
        max_per_generation: max as u32,
        roles_confirmed: doc.get("confirmed").and_then(Value::bool).unwrap_or(false),
    })
}

/// The step registry of the page (`registry_json`).
pub fn registry(steps_json: &str) -> Result<Vec<Step>> {
    registry_from_value(&json::parse(steps_json.as_bytes())?)
}

/// The `flowauto/1` document for `files`.
pub fn auto_from_json(files: &[Facts], opts: &Options, steps_json: &str) -> Result<String> {
    Ok(auto_json(&compile(files, opts, &registry(steps_json)?)?))
}
