//! Facts of one file and of one library for `flow batch`: the same reading of `file info` that `flow auto` does (kept apart so the two
//! commands do not share a file while both change; merge them once `flow auto` settles).

use std::path::Path;

use mzlab_core::flow::auto::{Facts, Library};
use mzlab_core::json::{self, Value};

use crate::Outcome;

/// One value of `file info` of a file, as the facts the compiler needs.
pub(super) fn facts_of(path: &Path) -> Result<Facts, Outcome> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let o = crate::file_info_cmd::run(vec![path.to_string_lossy().into_owned()]);
    if o.code != 0 {
        return Err(o);
    }
    let doc = json::parse(&o.stdout).map_err(|e| Outcome::fail_error(&e))?;
    let sample = doc
        .get("files")
        .and_then(|f| f.arr().first())
        .and_then(|f| f.get("samples"))
        .and_then(|s| s.arr().first());
    let info = sample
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
    let kind = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mzml"))
    {
        "mzml"
    } else {
        "raw"
    };
    Ok(Facts {
        name,
        sha256: text("sha256"),
        bytes: std::fs::metadata(path).ok().map(|m| m.len()),
        kind: kind.into(),
        acquisition,
        resolution: if hr { "hr" } else { "lr" }.into(),
        polarity,
        lc: text("instrument"),
        // a DIA file is recognised from windows that cycle, so a DIA file here has them
        windows_ok: text("mode") == "dia",
        samples: doc
            .get("files")
            .and_then(|f| f.arr().first())
            .and_then(|f| f.get("samples"))
            .map_or(1, |s| s.arr().len() as u32),
    })
}

pub(super) fn library_of(path: &Path) -> Result<Library, Outcome> {
    let sha = std::fs::File::open(path)
        .and_then(mzlab_core::budget::sha256_hex_read)
        .map_err(|e| Outcome::fail(&format!("{}: {e}", path.display())))?;
    Ok(Library {
        name: path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        sha256: sha,
        bytes: std::fs::metadata(path).ok().map(|m| m.len()),
    })
}
