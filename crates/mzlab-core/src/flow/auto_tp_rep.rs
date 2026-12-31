//! The replicate rule for the products the table misses (#9990): which files of a group are replicates of one treated point and which are controls,
//! written as the two glob lists `quant.targets` reads (`replicates`, `replicate_groups`, `blank_pattern`). Nothing is written when no point has two
//! treated files or no file can serve as a control, so a study without replicates plans as before.

use crate::samples::{per_tp, Sample};

/// The glob of one file: its name without the extension, then any extension (the name `quant.targets` sees may be the index of the file).
/// `None` when the name holds a character a glob or the lists give another meaning.
fn glob_of(file: &str) -> Option<String> {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    (!stem.is_empty() && !stem.contains(['*', '?', ',', ';', '[', ']']))
        .then(|| format!("{stem}.*"))
}

/// A JSON string: the step writer puts the value of a parameter into the plan as it is.
fn quoted(s: &str) -> String {
    let mut o = crate::json::Out::default();
    o.str(s);
    o.0
}

fn list(files: &[usize], samples: &[Sample]) -> Option<String> {
    let globs: Option<Vec<String>> = files.iter().map(|&i| glob_of(&samples[i].file)).collect();
    globs.map(|g| g.join(","))
}

/// The parameters of `quant.targets` for the group, or none: the controls (time zero, blank, dark) and one `;` part per treated point
/// (series and time) with two files or more.
/// The parameters written for `tpq`: name and value.
pub(super) type Rep = Vec<(&'static str, String)>;

pub(super) fn params(samples: &[Sample]) -> Rep {
    let p = per_tp(samples);
    let controls: Vec<usize> = [&p.t0, &p.blank, &p.dark]
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let mut points: Vec<((&str, u64), Vec<usize>)> = Vec::new();
    // files with no time (a study of one unnamed time) are one point of their series, as `tp.link` takes them
    for &i in p.treated.iter().chain(&p.untimed) {
        let key = (
            samples[i].series.as_str(),
            samples[i].time_min.map_or(0, f64::to_bits),
        );
        match points.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(i),
            None => points.push((key, vec![i])),
        }
    }
    points.retain(|(_, v)| v.len() > 1);
    let parts: Option<Vec<String>> = points.iter().map(|(_, v)| list(v, samples)).collect();
    match (list(&controls, samples), parts) {
        (Some(blank), Some(parts)) if !controls.is_empty() && !parts.is_empty() => vec![
            ("replicates", "true".to_string()),
            ("blank_pattern", quoted(&blank)),
            ("replicate_groups", quoted(&parts.join(";"))),
        ],
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "auto_tp_rep_tests.rs"]
mod tests;
