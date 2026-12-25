//! `mzlab-cli peak area TRACE.csv --blank B.csv... --from MIN --to MIN`: the area of a sample and of each procedural blank over the same RT bounds
//! and baseline, and the ratio, from `mzlab_core::blank_ratio::blank_ratio_json`. No subtraction; no ratio when a blank cannot divide.

use mzlab_core::baseline::Baseline;
use mzlab_core::blank_ratio::{blank_ratio_json, Named};

use crate::peaks_edges_cmd::trace_table::trace;
use crate::Outcome;

/// A blank read from its file: the name and its trace (RT, intensity); empty when the file cannot be read.
type Blank = (String, (Vec<f64>, Vec<f64>));

fn name(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

/// `peak area ... --blank B.csv...`: the ratio JSON of `blank_ratio_json` instead of the one-peak area.
pub(crate) fn ratio(src: &str, blanks: &[String], from: f64, to: f64, base: Baseline) -> Outcome {
    let s = match trace(src) {
        Ok(t) => t,
        Err(e) => return Outcome::fail(&e),
    };
    // an unreadable blank is reported in its row, never a failure of the whole call
    let bl: Vec<Blank> = blanks
        .iter()
        .map(|p| (name(p).to_string(), trace(p).unwrap_or_default()))
        .collect();
    let sample = Named {
        name: name(src),
        rt: &s.0,
        y: &s.1,
    };
    let named: Vec<Named> = bl
        .iter()
        .map(|(n, (x, y))| Named { name: n, rt: x, y })
        .collect();
    match blank_ratio_json(&sample, &named, from, to, base, None) {
        Some(t) => Outcome::ok(format!("{t}\n").into_bytes()),
        None => Outcome::fail("peak area --blank: needs finite bounds"),
    }
}

#[cfg(test)]
#[path = "blank_ratio_cmd_tests.rs"]
mod tests;
