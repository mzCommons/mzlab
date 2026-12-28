//! `mzlab-cli quant peptides`: the peptides of a list measured in SRM and PRM runs. The answer is that of `mzlab_core::peptide_panel::route`, the same
//! function as the site and the app; here the files are opened and their traces read.

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_core::peptide_panel::route::Session;

use crate::extract::{self, Parsed};
use crate::sample_select::members::{expand, first_sample_note, notes, told_apart, Picked};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant peptides: peptides of a list measured in SRM or PRM runs, against labelled standards or calibration runs.

usage: mzlab-cli quant peptides --targets LIST FILE... [--standards LIST] [--sample LIST] [--set NAME=VALUE...] [--format json|csv] [--out PATH]

  FILE...            the runs: mzML, or the file or folder of a maker. SRM chromatograms are used when the file has them, else its MS2 scans (PRM)
  --targets LIST     CSV with a header and one row per transition: peptide,charge,ion and, when known, q1,q3,rt,window,quantifier,amount.
                     peptide is ProForma 2.1; ion is y7, b3, y7^2 or y4-H3PO4; m/z values left out are computed. A light and a heavy peptide that differ
                     only in the labels ([Label:13C(6)15N(2)]) are measured together, and the heavy one is the standard
  --standards LIST   CSV file,amount of the calibration runs, by file name with or without extension: one curve per peptide
  --sample LIST      the samples to read in a file with several, such as 1,3-5 (default: the first)
  --set min_sn=N     the lowest signal to noise of an ion (default 5)
  --set min_r=N      the lowest correlation of an ion with the peak from twice min_sn up (default 0.9)
  --set share_tol=N  how far the share of an ion may be from its reference (default 0.3, that is 30 %)
  --set min_points=N the fewest points across a peak (default 7)
  --set mz_tol=N     m/z tolerance between the list and the SRM transitions of the run (default 0.05)
  --set ppm=N        half width of a product ion in MS2 scans, ppm (default 10)
  --set model=NAME   linear (default) or quadratic; --set weight=NAME: 1, 1/x (default), 1/x2, 1/y or 1/y2
  --format csv       one row per run and transition instead of the JSON
  --out PATH         write there instead of the standard output

One NAME=VALUE for each --set. The peak is chosen once for all the ions and labels of a peptide. Doubts are listed as flags and remove nothing.
Without --standards the amount is the ratio times the amount of the heavy peptide in the list. Areas are above the background.
output             peptide-panel/1; times in minutes; range says whether an amount is inside, below or above the calibration
exit codes: 0 ok, 2 usage or a list that cannot be used, 4 a file missing or not read, 5 a sample the file does not have, 6 the output cannot be written";

fn usage(why: &str) -> Error {
    Error::new("err.cli.usage").with("message", why)
}

fn text_of(path: &str) -> std::result::Result<String, Outcome> {
    let bytes = crate::quant_targets_cmd::read_list(std::path::Path::new(path));
    let bytes = bytes.map_err(|e| Outcome::fail_error(&e))?;
    Ok(mzlab_core::csv_safe::decoded(&bytes).into_owned())
}

/// The request of the route, as the page writes it.
fn body(p: &Parsed) -> std::result::Result<String, Outcome> {
    let Some(list) = p.get("--targets") else {
        let why = "quant peptides needs --targets LIST and one or more files";
        return Err(Outcome::fail_error(&usage(why)));
    };
    let mut o = Out::default();
    o.raw("{\"panel\":").str(&text_of(list)?);
    if let Some(list) = p.get("--standards") {
        o.raw(",\"standards\":").str(&text_of(list)?);
    }
    o.raw(",\"set\":{");
    for (i, one) in p.all("--set").iter().enumerate() {
        let Some((name, value)) = one.split_once('=') else {
            let why = format!("--set takes NAME=VALUE, not {one}");
            return Err(Outcome::fail_error(&usage(&why)));
        };
        o.raw(if i > 0 { "," } else { "" });
        o.str(name.trim()).raw(":").str(value.trim());
    }
    o.raw("}");
    match p.csv() {
        Ok(true) => o.raw(",\"format\":\"csv\"}"),
        Ok(false) => o.raw("}"),
        Err(e) => return Err(Outcome::fail(&e)),
    };
    Ok(o.0)
}

/// The runs to read and the lines for stderr about their samples.
fn runs(p: &Parsed) -> Result<(Vec<Picked>, String)> {
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    if files.is_empty() {
        return Err(usage("quant peptides needs one or more files"));
    }
    if let Some(f) = files.iter().find(|f| !f.exists()) {
        return Err(Error::new("err.session.fileNotFound").with("name", f.display()));
    }
    let Some(list) = p.get("--sample") else {
        let said = files
            .iter()
            .map(|f| first_sample_note(f, "note.quant.firstSample"));
        let said = said.collect();
        return Ok((files.into_iter().map(Picked::whole).collect(), said));
    };
    let picked = expand(&files, &crate::sample_select::parse(list)?)?;
    let said = notes(&picked);
    Ok((picked, said))
}

fn measure(s: &mut Session, picked: &[Picked]) -> Result<()> {
    let ask = s.request();
    let paths: Vec<PathBuf> = picked.iter().map(|m| m.path.clone()).collect();
    let names = (picked.iter())
        .map(|m| match m.column.is_empty() {
            true => (m.path.file_name()).map_or(String::new(), |n| n.to_string_lossy().into()),
            false => m.column.clone(),
        })
        .collect();
    for (m, name) in picked.iter().zip(told_apart(&paths, names)) {
        let traces = extract::with_tmp("panel", |tmp| {
            let mut one = extract::open_sample(&m.path, m.id, tmp)?;
            let scans = &one.routes.idx.scans;
            mzlab_core::target_traces::answer(&mut one.mzml, &one.chroms, scans, &ask)
        })?;
        s.add(&name, &traces)?;
    }
    Ok(())
}

pub fn run(args: Vec<String>) -> Outcome {
    let known = [
        "--targets",
        "--standards",
        "--sample",
        "--set",
        "--format",
        "--out",
    ];
    let p = match extract::parse(args, &known, &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let body = match body(&p) {
        Ok(b) => b,
        Err(o) => return o,
    };
    let made = Session::new(&body).and_then(|mut s| {
        let (picked, said) = runs(&p)?;
        measure(&mut s, &picked)?;
        Ok((s.answer(), said))
    });
    match made {
        Ok((mut text, said)) => {
            if !text.ends_with('\n') {
                text.push('\n');
            }
            let mut o = crate::emit(text, &p.out());
            o.stderr.insert_str(0, &said);
            o
        }
        Err(e) if e.key.starts_with("err.sample.") => crate::sample_select::fail(&e),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "panel_cmd_tests.rs"]
mod tests;
