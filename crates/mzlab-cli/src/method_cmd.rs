//! `mzlab-cli file method FILE [--sample LIST] [--sequence FILE.sld] [--json] [--out PATH]`: the acquisition parameters of the tandem-MS segments of a file (`file_method/1`):
//! precursor, collision energy and its spread, declustering potential, fill time, Q1 resolution, each `null` with its reason when the format does not hold it,
//! and the check of a mass in the name against the precursors (a warning, never a blocked result). The document is `mzlab_core::filemethod`, the same bytes the site gives.

use mzlab_core::error::Result;
use mzlab_core::json::{parse, Value};

use crate::extract::SampleRequest as Request;
use crate::Outcome;

mod peaks;

pub const HELP: &str = "mzlab-cli file method: per sample and scan segment, the precursor, collision energy (CE), its spread (CES), declustering potential (DP), fill time and Q1 resolution a file holds, as JSON (file_method/1).

usage: mzlab-cli file method FILE [--sample LIST] [--sequence FILE.sld] [--peaks] [--json] [--out PATH]

  FILE        an mzML or any single file the app reads (.wiff, .raw, ...)
  --sample LIST the samples of a file with several, by id (1,3 or 2-4): one document per line, in the order of the file; default the first; an id the file
              does not have: exit 5
  --sequence FILE.sld  add run_order (run_order/1): the row of this run (by file name) in a Thermo sequence, the nearest blank and standard before and
              after it (roles from the row names), and the injection volume or instrument method the row plans differently from what the run recorded
  --peaks     instead: the peak table the integration program left in the file (today ANDI chromatography, .cdf, or an mzML written from one), not
              mzLab's integration (`peak table` for that): vendor_peaks/1 = schema, file, table (rows[], rows_total, name?, amount_unit?; null
              when there is none), warnings. rows[]: rt_min, start_min, end_min, width_min, baseline_start_min, baseline_stop_min, name,
              amount, amount_unit, area, area_percent, height, height_percent, baseline_start_value, baseline_stop_value, start_code,
              stop_code, retention_index, asymmetry, efficiency, manually_reintegrated. Times in minutes, other numbers as the file has them;
              a table cut by a damaged copy is said in warnings
  --json      accepted for scripts: the output is always JSON
  --out PATH  write there instead of the standard output

segments[]: experiment, scan, ms_level, precursor_mz, q3_mz, mz_range, ce_eV, ce_list_eV, ces_eV, dp_V, dwell_ms, fill_time_ms,
q1_resolution (low, unit, high or open, as the SCIEX method names it; null for a scan where Q1 selects no ion).
A parameter the file does not give is null and `unavailable` says why: not_in_method (the method has no such parameter), not_in_file (the format
has no field for it), unknown (not read for this format, not established that the file holds it), damaged (a damaged method stream, listed in `damaged[]`),
per_scan (fill time only: the instrument sets it for each scan).
`acquired` is what the scans hold (precursor, CE, scan count).
`shown`: each number as the screen prints it (two decimals; the full value stays beside it).
`lc` (pump program held to the end of the run) and `dad`: every value has a `source`, read (stream, field) or inferred; eluents only if the file names them.
warnings[] names a mass in the file or sample name that is not within 1 m/z of any precursor (also on the standard error); nothing is blocked.
exit codes: 0 ok, 2 usage, 4 file unreadable, 5 unknown sample, 6 no usable data";

/// The document of one sample and the line of its name warnings for stderr.
fn read(c: &Request, id: Option<u32>, tmp: &std::path::Path) -> Result<(String, String)> {
    let mut s = crate::extract::open_sample(&c.file, id, tmp)?;
    let items = mzlab_core::lr::open_items(
        &mut s.routes.idx,
        &mut s.mzml,
        &s.name,
        &mzlab_core::lr::Sample::default(),
    )?;
    let items = crate::items_cmd::document(&items, true)?;
    // The Numpress shell supplies decoded chromatograms but omits spectrum acquisition headers.
    if crate::extract::is_mzml(&c.file) {
        s.mzml = crate::extract::open_mzml(&c.file, None, &s.name, &[])?.0;
    }
    let method = s
        .mzml
        .method(&s.name, mzlab_core::method_fit::DOC_MAX as u64)?;
    let mut doc = mzlab_core::filemethod::document(s.sample, method.as_deref(), &items)?;
    if let Some(sld) = &c.sequence {
        let order = run_order(sld, &c.file, method.as_deref())?;
        // one more key at the end of the document
        doc.pop();
        doc = format!("{doc},\"run_order\":{order}}}");
    }
    Ok((doc.clone(), s.note + &warning_lines(&doc)))
}

/// The `run_order/1` text of `run` in the sequence file `sld`, with what the run's own `method/1` text says it recorded.
fn run_order(sld: &std::path::Path, run: &std::path::Path, method: Option<&str>) -> Result<String> {
    let leaf = |p: &std::path::Path| {
        p.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let bytes = std::fs::read(sld)
        .map_err(|_| mzlab_core::Error::new("err.cli.file").with("path", sld.display()))?;
    let seq = mzlab_core::sequence::read(&bytes, &leaf(sld))?;
    let doc = method.map(|m| parse(m.as_bytes())).transpose()?;
    let sample = doc.as_ref().and_then(|d| d.get("sample"));
    Ok(mzlab_core::sequence::run_order(
        &seq,
        &leaf(sld),
        &leaf(run),
        sample.and_then(|v| v.get("injection_uL")?.f64()),
        sample.and_then(|v| v.get("method_file")?.str()),
    ))
}

/// The stderr line that points `file items` and `sample list` at `file method` (the parameters of the tandem segments are not in their documents).
pub(crate) fn hint_line(file: &str, more: &str) -> String {
    format!("hint: precursor, collision energy (CE, CES), declustering potential and fill time of each segment: mzlab-cli file method {}{more}\n", crate::cmd::mcp::quote(file))
}

/// The warnings of a document as terminal lines (catalogue text with the numbers).
pub(crate) fn warning_lines(doc: &str) -> String {
    let Ok(v) = parse(doc.as_bytes()) else {
        return String::new();
    };
    // the numbers of the line are the display strings of the document (two decimals), the same the Method window shows
    let num = |w: &Value, k: &str| {
        w.get("shown")
            .and_then(|s| s.get(k))
            .and_then(Value::str)
            .map_or(String::new(), String::from)
    };
    v.get("warnings")
        .map(Value::arr)
        .unwrap_or_default()
        .iter()
        .map(|w| {
            let key = w.get("key").and_then(Value::str).unwrap_or("");
            let par = vec![
                (
                    "name".to_string(),
                    w.get("name").and_then(Value::str).unwrap_or("").to_string(),
                ),
                ("name_mz".to_string(), num(w, "nearest_name_mz")),
                ("precursor".to_string(), num(w, "nearest_precursor")),
                ("delta".to_string(), num(w, "delta_mz")),
            ];
            format!("warning: {}\n", crate::error_text::notice_text(key, par))
        })
        .collect()
}

pub fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--peaks") {
        return peaks::run(args.into_iter().filter(|a| a != "--peaks").collect());
    }
    let c = match crate::extract::sample_request(args, "method", true) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let io = crate::extract::io;
    let r = crate::extract::with_tmp("method", |tmp| {
        let mzml = crate::extract::is_mzml(&c.file);
        // the whole list is checked before the first sample is read: no partial answer for a list with a wrong id
        let ids: Vec<Option<u32>> = match &c.sample {
            Some(w) if !mzml => crate::sample_select::resolve(&c.file, w)?
                .into_iter()
                .map(Some)
                .collect(),
            _ => vec![None],
        };
        let (mut text, mut notes) = (Vec::new(), String::new());
        for (n, id) in ids.into_iter().enumerate() {
            let sub = tmp.join(n.to_string());
            std::fs::create_dir_all(&sub).map_err(io)?;
            let (t, note) = read(&c, id, &sub)?;
            text.push(t);
            notes += &note;
        }
        Ok((text.join("\n"), notes))
    });
    match r {
        Err(e) => crate::sample_select::fail(&e),
        Ok((t, note)) => {
            let mut o = crate::emit(t + "\n", &c.out);
            if o.code == 0 {
                o.stderr = note;
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "method_tests.rs"]
mod tests;
