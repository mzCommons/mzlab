//! Validate report selections before projecting data or touching a cache slot.
//! Nested maps (sample IDs, targets and evidence) belong to the respective engine.
use super::{Error, Result, Value};

pub(super) fn settings(id: &str, options: &Value) -> Result<()> {
    // The same list drives both acceptance and the correction shown to the user.
    let valid = match id {
        "blank" => "blank_types, statistic",
        "quality" => "ions",
        "occurrence" | "campaigns" => "samples, targets",
        "paired" => "measure, method_version, reference, treatment, unit",
        "coverage" => "thresholds",
        "emerging" => "campaigns, mappings",
        "mixtures" => "cancelled, max_pairs, samples, targets",
        "fingerprint" => "",
        "follow_up" => "aliquots, blank, blank_kind, candidates, coverage, cycle_capacity, mode, quality, questions",
        "libraries" => "after, before",
        "agreement" => "file_methods, first, second, tables, targets",
        _ => return Err(Error::new("err.flow.report.unknown").with("report", id)),
    };
    for (name, _) in options.entries() {
        // Source references have their own readiness checks, including per-node dependencies.
        if name != "sources"
            && !valid
                .split(',')
                .any(|k| !k.is_empty() && k.strip_prefix(' ').unwrap_or(k) == name)
        {
            let mut allowed = String::from("sources");
            if !valid.is_empty() {
                allowed.push_str(", ");
                allowed.push_str(valid);
            }
            return Err(Error::new("err.flow.report.setting")
                .with("report", id)
                .with("setting", name)
                .with("valid", allowed));
        }
    }
    Ok(())
}

pub(super) fn filenames(files: &[Value]) -> Result<()> {
    let mut names: Vec<_> = files.iter().filter_map(|v| v.get("file")?.str()).collect();
    mzlab_core::sortc::slice_ord(&mut names);
    if let Some(pair) = names.windows(2).find(|p| p[0] == p[1]) {
        return Err(Error::new("err.flow.report.duplicateFile").with("file", pair[0]));
    }
    Ok(())
}
