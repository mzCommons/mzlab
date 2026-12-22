//! The facts of one file for the plan compiler, from its `file info` document. The CLI (`flow auto`, `flow batch`) and the page (`flowplan` module) call this one
//! function, so a file gets the same facts everywhere.
use super::auto::Facts;
use crate::error::Result;
use crate::json::{self, Value};

/// The facts of one file (`name`, `kind` and `bytes` come from the caller: the document has no file system). The first sample stands for the file; its polarity is the
/// union over all its items, so a file with scans of both polarities says so (`both_polarities`) instead of passing as the polarity of its first item.
pub fn facts_of_info(
    name: &str,
    kind: &str,
    bytes: Option<u64>,
    info_json: &[u8],
) -> Result<Facts> {
    let doc = json::parse(info_json)?;
    let samples = doc
        .get("files")
        .and_then(|f| f.arr().first())
        .and_then(|f| f.get("samples"));
    let sample = samples.and_then(|s| s.arr().first());
    let items = sample
        .and_then(|s| s.get("items"))
        .and_then(|i| i.get("items"))
        .map_or(&[][..], |i| i.arr());
    let info = items.first();
    let at = |k: &str| info.and_then(|i| i.get("info")).and_then(|i| i.get(k));
    let text = |k: &str| at(k).and_then(|v| v.str()).unwrap_or("").to_string();
    let acquisition = match text("mode").as_str() {
        "ms2" | "scan" => "epi".to_string(),
        other => other.to_string(),
    };
    let mut polarity: Vec<i8> = Vec::new();
    for it in items {
        let p = it
            .get("info")
            .and_then(|i| i.get("polarity"))
            .and_then(Value::str);
        for v in match p {
            Some("positive") => vec![1],
            Some("negative") => vec![-1],
            Some("unknown") | Some("") | None => vec![],
            Some(_) => vec![1, -1],
        } {
            if !polarity.contains(&v) {
                polarity.push(v);
            }
        }
    }
    crate::sortc::any_by(&mut polarity, |a, b| a.cmp(b));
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
        samples: samples.map_or(1, |s| s.arr().len() as u32),
    })
}
