//! `mzlab-cli sample check`: the check of the experimental design before a run (`samples::check`, `sample-check/1`): roles, times, controls, replicates,
//! dilution and volume of a `samples/1`, and with FILE... what the headers of the files say (polarity, instrument, method, m/z range). It writes nothing.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};

use crate::{extract, Outcome};

pub const HELP: &str = "mzlab-cli sample check: whether the files of a samples/1 can be compared, before a run (sample-check/1).

usage: mzlab-cli sample check SAMPLES.json [FILE...] [--json]

  SAMPLES.json   the samples/1 (`sample table`, `sample import`)
  FILE...        the files themselves: polarity, instrument, method, m/z range and date are read from each one and compared; a file is given to
                 its row by SHA-256, else by name, and one that fits no row or several is listed in `unmatched`, never guessed
  --json         the sample-check/1 document on stdout ({schema, status, check: {warnings, blocking}, mismatches, unmatched, samples}); without it one line per finding
Findings are read per series, experiment and reactor: missing or unconfirmed times, no control, one time point, a wash as the only blank, dilution or volume missing in some files.
Between the files of one experiment and polarity: `instrumentMixed`, `methodMixed`, `rangeMixed` (less than half of the wider m/z range in common) and `concUnitMixed` (mass and amount
units); the value most files have is the reference and each file that departs from it is named. A header that says nothing is no difference. Nothing is refused: the user decides.
Exit codes: 0 no conflict (`ok`; information only); 1 conflicts (`warnings`, `blocked`; the document is still written); 2 usage; 3 the samples file is not a valid samples/1; 4 a file missing or unreadable.";

/// The entry of `from_file` for one sample of a file: its name and SHA-256, and what its scans and header say.
fn entry(file: &Path, id: Option<u32>, name: &str, sha: &str) -> Result<String> {
    extract::with_tmp("check", |tmp| {
        let mut s = extract::open_sample(file, id, tmp)?;
        let r = mzlab_core::samples::summary_from_scans(&s.routes.idx.scans);
        let instrument = s.mzml.metadata()?.instrument;
        let method = s
            .mzml
            .method(&s.name, mzlab_core::method_fit::DOC_MAX as u64)
            .ok()
            .flatten()
            .filter(|m| parse(m.as_bytes()).is_ok());
        let mut o = Out::default();
        o.raw("{\"name\":").str(name).raw(",\"sha256\":").str(sha);
        o.raw(",\"polarity\":")
            .raw(match (r.polarity, r.polarity_mixed) {
                (_, true) => "[1,-1]",
                (Some(1), _) => "[1]",
                (Some(_), _) => "[-1]",
                _ => "[]",
            });
        for (lo, hi, range) in [("rt_min", "rt_max", r.rt), ("mz_min", "mz_max", r.mz)] {
            if let Some((a, b)) = range {
                o.raw(&format!(",\"{lo}\":")).num(a);
                o.raw(&format!(",\"{hi}\":")).num(b);
            }
        }
        if let Some(n) = r.scans {
            o.raw(",\"scans\":").int(i64::from(n));
        }
        if !instrument.is_empty() {
            o.raw(",\"instrument\":").str(&instrument);
        }
        if let Some(m) = method {
            o.raw(",\"method_json\":").raw(&m);
        }
        o.raw("}");
        Ok(o.0)
    })
}

/// The entries of all the files, one per sample of a `.wiff` with several, named as `sample table` names them.
fn entries(paths: &[PathBuf]) -> std::result::Result<Vec<String>, Outcome> {
    let mut out = Vec::new();
    let (mut before, mut k) = (None, 0);
    for (p, name, one_of_several) in crate::sample_label::wiff_names::listed(paths) {
        k = if before.as_ref() == Some(&p) {
            k + 1
        } else {
            0
        };
        let read = if one_of_several {
            crate::sample_select::named(&p)
                .and_then(|ids| entry(&p, ids.get(k).map(|x| x.0), &name, ""))
        } else {
            crate::flow_set::digest_for(&p, false).and_then(|(_, sha)| entry(&p, None, &name, &sha))
        };
        out.push(read.map_err(|e| crate::sample_select::fail(&e))?);
        before = Some(p);
    }
    Ok(out)
}

/// One line per finding: severity, code, the file (or series, experiment and reactor) and the field; then the values the headers replaced and the files without a row.
fn lines(doc: &Value, names: &[String]) -> String {
    let list = |v: Option<&Value>| v.map_or(&[][..], Value::arr).to_vec();
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
    let rows = list(doc.get("samples").and_then(|s| s.get("samples")));
    let file = |v: Option<&Value>| {
        let i = v.and_then(Value::f64)?;
        rows.get(i as usize).map(|r| text(r, "file"))
    };
    let mut out = format!("{}\n", text(doc, "status"));
    for w in list(doc.get("check").and_then(|c| c.get("warnings"))) {
        out += &format!("{}\t{}", text(&w, "severity"), text(&w, "code"));
        if let Some(f) = file(w.get("file")) {
            out += &format!("\tfile={f}");
        }
        for k in ["series", "experiment", "reactor", "column"] {
            let v = text(&w, k);
            if !v.is_empty() {
                out += &format!("\t{k}={v}");
            }
        }
        out.push('\n');
    }
    for m in list(doc.get("mismatches")) {
        let f = file(m.get("index")).unwrap_or_default();
        let (field, a, b) = (text(&m, "field"), text(&m, "before"), text(&m, "after"));
        out += &format!("warning\treplaced\tfile={f}\t{field}: {a} -> {b}\n");
    }
    for n in list(doc.get("unmatched")) {
        let i = n.f64().unwrap_or(0.0) as usize;
        let f = names.get(i).map_or("", String::as_str);
        out += &format!("warning\tunmatched\tfile={f}\n");
    }
    out
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let rest: Vec<String> = args.into_iter().filter(|a| a != "--json").collect();
    let p = match extract::parse(rest, &[], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let Some((samples, files)) = p.pos.split_first() else {
        return Outcome::fail("sample check needs SAMPLES.json: mzlab-cli sample check --help");
    };
    let text = match std::fs::read_to_string(samples) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            return crate::samples_import::engine(&Error::new("error.badSamples"))
        }
        Err(e) => return Outcome::fail_error(&crate::error_text::unread(samples, &e)),
    };
    // a text that is no JSON would break the request below: it is no samples/1 either
    if parse(text.as_bytes()).is_err() {
        return crate::samples_import::engine(&Error::new("error.badSamples"));
    }
    let paths: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    if let Some(e) = crate::raw_cmd::missing(&paths) {
        return crate::sample_select::fail(&e);
    }
    let read = match entries(&paths) {
        Ok(r) => r,
        Err(o) => return o,
    };
    let body = format!("{{\"samples\":{text},\"file\":[{}]}}", read.join(","));
    let doc = match mzlab_core::samples::check(&body) {
        Ok(d) => d,
        Err(e) => return crate::samples_import::engine(&e),
    };
    let v = parse(doc.as_bytes()).unwrap_or(Value::Null);
    let shown = if json {
        doc + "\n"
    } else {
        let listed = crate::sample_label::wiff_names::listed(&paths);
        lines(&v, &listed.into_iter().map(|x| x.1).collect::<Vec<_>>())
    };
    Outcome {
        code: u8::from(v.get("status").and_then(Value::str) != Some("ok")),
        stdout: shown.into_bytes(),
        stderr: String::new(),
        error: None,
    }
}

#[cfg(test)]
#[path = "sample_check_tests.rs"]
pub(crate) mod tests;
