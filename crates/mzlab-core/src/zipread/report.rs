//! What `file unzip` and the page say about an archive once it is unpacked.
use super::{display_name, Entry, Plan};
use crate::json::Out;

/// `unzip-run/1`: what was (or, with `dry_run`, would be) written, with the sizes, and how many entries were left out. The CLI and the page print these bytes.
pub fn run_json(entries: &[Entry], p: &Plan, dry_run: bool) -> String {
    let mut o = Out(String::new());
    o.raw("{\"schema\":\"unzip-run/1\",\"ok\":true,\"dry_run\":")
        .raw(if dry_run { "true" } else { "false" })
        .raw(",\"files\":[");
    for (i, &k) in p.keep.iter().enumerate() {
        o.raw(if i > 0 { ",{\"path\":" } else { "{\"path\":" })
            .str(&entries[k].name)
            .raw(",\"name\":")
            .str(&display_name(&entries[k].name))
            .raw(",\"size\":")
            .int(entries[k].size as i64)
            .raw("}");
    }
    o.raw("],\"bytes\":")
        .int(p.bytes as i64)
        .raw(",\"ignored\":")
        .int(p.ignored as i64)
        .raw("}\n");
    o.0
}
