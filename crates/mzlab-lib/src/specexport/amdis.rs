//! The `amdis` format of `spectrum-export/1`: the NIST MSP text AMDIS imports as a library, one record per EI spectrum (a detected GC-MS peak). AMDIS matches nominal masses,
//! so the m/z are rounded to whole numbers (peaks on one mass are summed) and the intensities scaled to a base peak of 999. The retention time is in minutes.

use super::text::{done, given, one};
use super::{Note, Spec, Written};
use mzlab_core::json::Value;
use mzlab_core::specwrite::fixed;

/// Nominal-mass peaks of a spectrum: sums by rounded m/z, base peak 999, drops what rounds to 0; sorted by mass.
fn nominal(s: &Spec) -> Vec<(i64, i64)> {
    let mut m: std::collections::BTreeMap<i64, f64> = std::collections::BTreeMap::new();
    for &(mz, y) in &s.peaks {
        if mz >= 0.5 && y > 0.0 && mz.is_finite() && y.is_finite() {
            *m.entry(mz.round() as i64).or_insert(0.0) += y;
        }
    }
    let top = m.values().fold(0.0_f64, |a, &b| a.max(b));
    m.into_iter()
        .map(|(k, v)| (k, (v / top * 999.0).round() as i64))
        .filter(|p| p.1 > 0)
        .collect()
}

pub(crate) fn amdis(p: &Value, spectra: &[Spec]) -> Written {
    let (mut blocks, mut skipped) = (Vec::new(), 0);
    for s in spectra {
        let peaks = nominal(s);
        if peaks.is_empty() {
            skipped += 1;
            continue;
        }
        let name = match one(&s.name).as_str() {
            "" => given(p, "name").unwrap_or_else(|| format!("{}_scan_{}", s.file, s.sid)),
            n => n.to_string(),
        };
        let mut l = vec![format!("Name: {name}")];
        if let Some(f) = given(p, "formula") {
            l.push(format!("Formula: {f}"));
        }
        // an unknown time is left out: written as 0 it would be read as a real one
        let mut at = String::new();
        if let Some(rt) = s.rt {
            let rt = fixed(rt, 4);
            l.push(format!("RT: {rt}"));
            at = format!("RT={rt} min; ");
        }
        l.push(format!("Comments: {at}EI; nominal mass; base peak 999"));
        l.push(format!("Num Peaks: {}", peaks.len()));
        for row in peaks.chunks(5) {
            let cells: Vec<String> = row.iter().map(|(m, y)| format!("{m} {y};")).collect();
            l.push(cells.join(" "));
        }
        blocks.push(l.join("\n"));
    }
    let warnings = if skipped > 0 {
        vec![Note(
            "warn.export.skipped",
            vec![("n", skipped.to_string())],
        )]
    } else {
        Vec::new()
    };
    let text = if blocks.is_empty() {
        String::new()
    } else {
        blocks.join("\n\n") + "\n"
    };
    done(text, blocks.len(), warnings, None)
}
