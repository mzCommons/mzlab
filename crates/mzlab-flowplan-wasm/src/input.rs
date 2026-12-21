//! Inputs of the Flow plan compiler as JSON: the facts of a file from its `file info` document, and the options.
//! The page's side of `flow auto`: the same mapping as `facts_of` of mzlab-cli (tests/test_flowplan_wasm.py compares the bytes of both).
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::auto::{compile, Facts, Library, Options};
use mzlab_core::flow::auto_json;
use mzlab_core::json::{self, Value};
use mzlab_core::step::{registry_from_value, Step};

/// The facts of one file from its `file info` JSON document (`name`, `kind` and `bytes` come from the caller: the document has no file system).
pub fn facts_of_info(
    name: &str,
    kind: &str,
    bytes: Option<u64>,
    info_json: &[u8],
) -> Result<Facts> {
    let doc = json::parse(info_json)?;
    let sample = doc
        .get("files")
        .and_then(|f| f.arr().first())
        .and_then(|f| f.get("samples"));
    let first = sample.and_then(|s| s.arr().first());
    let info = first
        .and_then(|s| s.get("items"))
        .and_then(|i| i.get("items"))
        .and_then(|i| i.arr().first());
    let at = |k: &str| info.and_then(|i| i.get("info")).and_then(|i| i.get(k));
    let text = |k: &str| at(k).and_then(|v| v.str()).unwrap_or("").to_string();
    let acquisition = match text("mode").as_str() {
        "ms2" | "scan" => "epi".to_string(),
        other => other.to_string(),
    };
    let polarity = match text("polarity").as_str() {
        "positive" => vec![1],
        "negative" => vec![-1],
        "" | "unknown" => vec![],
        _ => vec![1, -1],
    };
    let hr = matches!(info.and_then(|i| i.get("hr")), Some(Value::Bool(true)));
    Ok(Facts {
        name: name.into(),
        sha256: text("sha256"),
        bytes,
        kind: kind.into(),
        acquisition,
        resolution: if hr { "hr" } else { "lr" }.into(),
        polarity,
        lc: text("instrument"),
        // a DIA file is recognised from windows that cycle, so a DIA file here has them
        windows_ok: text("mode") == "dia",
        samples: sample.map_or(1, |s| s.arr().len() as u32),
    })
}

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

/// The step registry of the page (`registry_json`).
pub fn registry(steps_json: &str) -> Result<Vec<Step>> {
    registry_from_value(&json::parse(steps_json.as_bytes())?)
}

/// The `flowauto/1` document for `files`.
pub fn auto_from_json(files: &[Facts], opts: &Options, steps_json: &str) -> Result<String> {
    Ok(auto_json(&compile(files, opts, &registry(steps_json)?)?))
}
