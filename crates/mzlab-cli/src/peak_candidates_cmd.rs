//! `mzlab-cli peak candidates TRACE.csv`: the chromatographic candidates of a trace, the CWT peaks a real elution supports (S/N over a local
//! baseline, contiguous scans at half height, enough points, no acquisition gap), with every refused peak and its reason. Stdout is
//! `trace-candidates/1`, the bytes of mzlab-wasm `trace_candidates` (the lens of the spectrum and the XIC of the 2D map); one log line on stderr.

use mzlab_core::peakq::candidates::{candidates, CandParams};

use crate::peaks_edges_cmd::trace_table::trace;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli peak candidates: the peaks of a trace that a real elution supports, and why the others are not, as JSON (trace-candidates/1).

usage: mzlab-cli peak candidates TRACE.csv|- [--set NAME=VALUE...]

  TRACE.csv    two columns, RT (min, ascending) and intensity; - = the standard input
  --set        min_sn (3: height over the local baseline / noise of the raw trace), min_points (5: points from edge to edge),
               max_gap (3: a step inside the peak longer than this many median steps is an acquisition gap)
  rule         CWT peaks with the default settings of the engine on the whole trace; noise = 1.4826 MAD of the first differences / sqrt 2
               (their mean deviation x 1.2533 when the MAD is 0, a counting trace of zeros);
               baseline = the line between the means of 3 raw points at each edge; a candidate needs S/N >= min_sn (sn null when the noise
               is 0), 3 or more contiguous scans at half height (fewer is a spike), min_points and no gap. A peak with 1-2 scans above half
               height cannot be told from a spike: it is refused as spike
  output       {\"schema\":\"trace-candidates/1\",\"method\":\"cwt\",\"state\":ok|short|signed|invalid,\"noise\",\"params\",
               \"candidates\":[{apex, from, to, i:[apex,lo,hi], base:[y0,y1], height, sn, scans, points}],\"refused\":[{apex, reason}]};
               reason: baseline, sn, spike, points, gap; times in min
  exit         0 ok (whatever was found), 2 usage, 4 missing trace";

fn set(p: &mut CandParams, kv: &str) -> Result<(), String> {
    let (k, v) = kv.split_once('=').ok_or("--set needs NAME=VALUE")?;
    let n: f64 = v
        .parse()
        .ok()
        .filter(|x: &f64| x.is_finite() && *x >= 0.0)
        .ok_or(format!("{k} must be a number not below 0"))?;
    match k {
        "min_sn" => p.min_sn = n,
        "min_points" if (1.0..=1_000_000.0).contains(&n) => p.min_points = n as usize,
        "max_gap" if n > 1.0 => p.max_gap = n,
        "min_points" => return Err("min_points must be from 1 to 1000000".into()),
        "max_gap" => return Err("max_gap must be above 1".into()),
        _ => return Err(format!("unknown parameter {k}")),
    }
    Ok(())
}

pub fn run(args: Vec<String>) -> Outcome {
    let mut it = args.into_iter();
    let (mut src, mut p) = (None, CandParams::default());
    let res = (|| -> Result<(), String> {
        while let Some(a) = it.next() {
            match a.as_str() {
                "--set" => set(&mut p, &it.next().ok_or("--set needs NAME=VALUE")?)?,
                "--help" | "-h" => return Err(String::new()),
                o if o.starts_with("--") => return Err(format!("unknown option {o}")),
                o if src.is_none() => src = Some(o.to_string()),
                _ => return Err("peak candidates takes one trace".into()),
            }
        }
        Ok(())
    })();
    match res {
        Err(e) if e.is_empty() => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
        Ok(()) => {}
    }
    let Some(src) = src else {
        return Outcome::fail("peak candidates needs a trace (see --help)");
    };
    let (x, y) = match trace(&src) {
        Err(e) => return Outcome::fail(&e),
        Ok(t) => t,
    };
    let c = candidates(&x, &y, p);
    let mut o = Outcome::ok(format!("{}\n", c.to_json(&x)).into_bytes());
    o.stderr = format!(
        "note: {} candidate(s), {} refused (state {}, noise {}, min_sn {}, min_points {}, max_gap {})\n",
        c.found.len(),
        c.refused.len(),
        c.state,
        c.noise,
        p.min_sn,
        p.min_points,
        p.max_gap
    );
    o
}

#[cfg(test)]
#[path = "peak_candidates_cmd_tests.rs"]
mod tests;
