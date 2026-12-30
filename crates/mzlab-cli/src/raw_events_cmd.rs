//! `mzlab-cli raw events FILE`: what the instrument reported while it acquired (`raw-events/1`). The entries are those of `method/1.log`, the document the site
//! (`api/metodo`) and the app (`lr_metodo`) show in the Method window and in the «Instrument events» list, written with the same bytes
//! (`crates/mzlab-desktop/tests/natevents.rs`, `tests/test_raw_log_wasm.py`).

use std::path::Path;

use mzlab_core::error::Result;
use mzlab_core::json::{parse, write_value, Out, Value};
use mzlab_core::readers::Limits;

use crate::extract::{is_mzml, SampleRequest};
use crate::{sample_select, Outcome};

pub const HELP: &str = "mzlab-cli raw events: what the instrument reported while it acquired (warnings, errors, start and end states), as JSON (raw-events/1): the entries of
the «Instrument events» list and of the instrument log of the Method window, with the bytes the site and the app give.

usage: mzlab-cli raw events FILE [--sample ID] [--out PATH]

  FILE         a file the app reads (.raw, .wiff, .d, ...) or an mzML that mzLab wrote from one
  --sample ID  the sample of a file with several (1,3 or 2-4: one document per line); default the first
  --out PATH   write there instead of the standard output
events[]: text, and what the file gives of: t_min (retention time, minutes), clock_min (minutes on the clock of the log, which starts before the scans: not a
retention time), at (date and time of the computer), level (Info, Warning, Error), when (start, end of the run), source (the module). A time the file
does not give is absent. Thermo .raw and Bruker .d (TDF, TSF) give t_min, SCIEX .wiff clock_min, Agilent GC/MS .D at; other formats have no log that is
read: n is 0, exit 0.
exit 0 answered (also with no entries), 2 usage, 4 the file is missing or not a file the app reads, 5 unknown sample, 6 --out not writable";

/// The `method/1` document of a sample: from the reader of the maker's file, else the one the mzML carries or its header gives.
fn method(f: &Path, name: &str, id: Option<u32>) -> Result<String> {
    if is_mzml(f) {
        let mut m = crate::extract::open_mzml(f, None, name, &[])?.0;
        let doc = m.method(name, mzlab_core::method_fit::DOC_MAX as u64)?;
        return Ok(doc.unwrap_or_default());
    }
    let mut l =
        crate::lock_mass_opt::open_sample(crate::flow_set::file_set(f)?, &Limits::desktop(), id)?;
    let k = id.and_then(|id| l.samples().iter().position(|s| s.id == id));
    l.method(k.unwrap_or(0))
}

fn document(f: &Path, id: Option<u32>) -> Result<String> {
    let name = f
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let doc = parse(method(f, &name, id)?.as_bytes()).unwrap_or(Value::Null);
    let log = doc.get("log").map(Value::arr).unwrap_or_default();
    let origin = |k: &str| doc.get("origin").and_then(|o| o.get(k));
    let mut o = Out::default();
    o.raw("{\"schema\":\"raw-events/1\",\"file\":").str(&name);
    for (key, v) in [("sample", origin("sample")), ("format", origin("format"))] {
        o.raw(",").str(key).raw(":");
        write_value(&mut o, v.unwrap_or(&Value::Null));
    }
    o.raw(",\"n\":").int(log.len() as i64).raw(",\"events\":[");
    for (i, e) in log.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        write_value(&mut o, e);
    }
    o.raw("]}\n");
    Ok(o.0)
}

fn answer(r: &SampleRequest) -> Result<String> {
    let ids = match &r.sample {
        Some(w) => sample_select::resolve(&r.file, w)?
            .into_iter()
            .map(Some)
            .collect(),
        None => vec![None],
    };
    ids.into_iter().map(|id| document(&r.file, id)).collect()
}

pub fn run(args: Vec<String>) -> Outcome {
    let r = match crate::extract::sample_request(args, "raw events", true) {
        Ok(Some(r)) => r,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if let Some(e) = crate::raw_cmd::missing(std::slice::from_ref(&r.file)) {
        return sample_select::fail(&e);
    }
    match answer(&r) {
        Ok(json) => {
            let mut o = crate::emit(json, &r.out);
            if r.sample.is_none() {
                o.stderr += &sample_select::members::first_hint(&r.file, "raw events");
            }
            o
        }
        Err(e) => sample_select::fail(&e),
    }
}

#[cfg(test)]
#[path = "raw_events_cmd_tests.rs"]
mod tests;
