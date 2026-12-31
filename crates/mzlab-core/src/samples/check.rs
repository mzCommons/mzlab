//! The check of the experimental design in one call (`sample-check/1`): what the files say of themselves laid over the sample table
//! (`from_file`), then every finding of `validate3`. `mzlab-cli sample check`, the app and the site give the same bytes.

use super::from_file::read_files;
use super::{table_to_json, validate3, validate_json};
use crate::error::Result;
use crate::json::Out;

/// `{"samples": <samples/1>, "file"?: [the entries of `from_file`]}` → `{"schema":"sample-check/1","status","check":{"warnings","blocking"},"mismatches",
/// "unmatched","samples"}`. `status` is `blocked` with an error, `warnings` with a warning or a value replaced or unmatched, else `ok` (an `info` is no conflict).
pub fn check(input: &str) -> Result<String> {
    let read = read_files(input)?;
    let found = validate3(&read.table);
    let has = |severity: &str| found.iter().any(|w| w.severity == severity);
    let status = match (has("error"), has("warning") || !read.clean()) {
        (true, _) => "blocked",
        (_, true) => "warnings",
        _ => "ok",
    };
    let mut j = Out::default();
    j.raw("{\"schema\":\"sample-check/1\",\"status\":")
        .str(status);
    j.raw(",\"check\":").raw(&validate_json(&found)).raw(",");
    read.members(&mut j);
    j.raw(",\"samples\":")
        .raw(&table_to_json(&read.table))
        .raw("}");
    Ok(j.0)
}
