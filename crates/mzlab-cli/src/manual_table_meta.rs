//! `peak table --times` and `--roles`: the per-sample JSON files that replace what a sample's name says (its time point, its role).

use std::path::PathBuf;

use mzlab_core::error::Result;
use mzlab_core::json::{Out, Value};

/// The two objects, `{"<sample>": value}`, as the caller gave them.
pub(super) type Meta<'a> = (Option<&'a Value>, Option<&'a Value>);

/// The object in the file `p` (none without the option).
pub(super) fn read(p: &Option<PathBuf>) -> Result<Option<Value>> {
    let Some(p) = p else { return Ok(None) };
    let text = std::fs::read_to_string(p).map_err(super::io)?;
    Ok(Some(mzlab_core::json::parse(text.as_bytes())?))
}

/// The `source` key of a sample listed under another name than its file or folder `p` (a maker's file: `Example.D` is the sample `Example.mzML`), with the leading comma.
pub(super) fn source(o: &mut Out, p: &std::path::Path, name: &str) {
    if let Some(file) = p.file_name().map(|f| f.to_string_lossy()) {
        if file != name {
            o.raw(",\"source\":").str(&file);
        }
    }
}

/// The `time` (minutes or null) and `kind` keys of the sample `name` in a file entry, with the leading commas.
pub(super) fn put(o: &mut Out, name: &str, (times, roles): Meta) {
    let sample = mzlab_core::manint::sample_of(name);
    if let Some(t) = times.and_then(|t| t.get(sample)) {
        match t.f64() {
            Some(m) => o.raw(",\"time\":").num(m),
            None => o.raw(",\"time\":null"),
        };
    }
    if let Some(r) = roles.and_then(|r| r.get(sample)) {
        o.raw(",\"kind\":").str(r.str().unwrap_or(""));
    }
}
