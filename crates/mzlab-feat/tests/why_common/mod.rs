//! The invented runs of `why.rs` and `why_run.rs`: a table, what each file answers and the request.
#![allow(dead_code)] // each of the two uses its part

use mzlab_core::error::Result;
use mzlab_core::json::{parse, Value};
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_feat::why::{route, Kept, Peak, Signal, Used};

/// The files of a run: what each answers, or `None` for a file the run did not keep.
#[derive(Default)]
pub struct Fake {
    pub signal: Option<Signal>,
    pub peaks: Option<Vec<Peak>>,
    pub used: Option<Used>,
}

impl Kept for Fake {
    fn signal(
        &mut self,
        _: usize,
        _: f64,
        _: f64,
        _: Option<(f64, f64)>,
        _: i8,
    ) -> Result<Option<Signal>> {
        Ok(self.signal)
    }
    fn peaks(&mut self, _: usize, _: f64, _: f64) -> Result<Option<Vec<Peak>>> {
        Ok(self.peaks.clone())
    }
    fn used(&mut self, _: usize) -> Result<Option<Used>> {
        Ok(self.used)
    }
}

pub fn samples(names: &[&str]) -> Vec<Sample> {
    let f: Vec<(String, String)> = names
        .iter()
        .map(|n| (n.to_string(), format!("hash-{n}")))
        .collect();
    propose(&f)
}

/// Rows `(mz, rt, areas)`, one area per file; an area of 0 is a file with no peak.
pub fn table(rows: &[(f64, f64, &[f64])]) -> Aligned {
    let mut t = Aligned::with_capacity(rows[0].2.len(), rows.len());
    for (mz, rt, areas) in rows {
        t.mz.push(*mz);
        t.rt.push(*rt);
        for a in *areas {
            t.area.push(*a);
            t.height.push(1e4);
            t.apex_rt.push(*rt as f32);
            t.width.push(0.1);
            t.state
                .push(if *a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    t
}

pub fn ask(t: &Aligned, names: &[&str], request: &str, kept: &mut Fake) -> Value {
    let text = route(t, &samples(names), request, kept).unwrap();
    parse(text.as_bytes()).unwrap()
}

pub fn case(v: &Value) -> &str {
    v.get("case").and_then(Value::str).unwrap()
}

pub fn say(v: &Value) -> &str {
    v.get("message").and_then(Value::str).unwrap()
}

pub const NAMES: [&str; 2] = ["a.mzML", "b.mzML"];
pub const ONE_ROW: &[(f64, f64, &[f64])] = &[(200.1, 5.0, &[1e6, 2e6])];

pub fn estimates(floor: f64, min_height: f64) -> String {
    format!(
        "{{\"noise\":{{\"floor\":{floor}}},\"min_height\":{{\"value\":{min_height}}},\"polarity\":1}}"
    )
}

/// A JSON text as the string of another JSON document.
pub fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn request(extra: &str) -> String {
    let est = esc(&estimates(1000.0, 5000.0));
    format!("{{\"mz\":300.3,\"ppm\":5,\"estimates\":[\"{est}\",\"{est}\"]{extra}}}")
}
