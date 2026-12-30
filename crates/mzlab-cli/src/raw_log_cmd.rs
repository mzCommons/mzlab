//! `mzlab-cli raw log FILE --series ID`: one series of the instrument log of a Thermo `.raw` (`status:<section>/<label>`, `device:<controller>/<label>`,
//! `trailer:<label>`, the ids of `method/1.log_series`), the Data view's «Instrument parameters» type. The same reader (`mzlab_lettori::open`) and writer (`mzlab_lettori::json::chromatogram_json`)
//! as the app (`natregistro`, `rpc_nat.rs`) and the site (`registroDi` of `rust-nativo.js`), so the bytes are theirs (`crates/mzlab-desktop/tests/natregistry.rs`,
//! `tests/test_raw_log_wasm.py`).

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::parse;
use mzlab_core::readers::Limits;

use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli raw log: one instrument parameter of a Thermo .raw, a trace over the run (status log channels of the instrument, the pump and the oven, and scan
trailer fields, that change during the run: spray voltage, capillary temperature, pump pressure, injection time, ...), as JSON {id, kind, q1, q3, unit, time, intensity}: time in minutes, the
values in `intensity`, in `unit`. The bytes the site and the app give for the \"Instrument parameters\" type of the Data view.

usage: mzlab-cli raw log FILE --series ID [--out PATH]

  FILE         a .raw (another vendor file answers TIC and its analog channels the same way; an mzML and the other open formats: `trace chrom FILE --id ID`)
  --series ID  status:<section>/<label>, device:<controller>/<label> or trailer:<label>, as in method/1 `log_series`; TIC is always there
  --out PATH   write there instead of the standard output
a series the file does not have: the error names the series it has (hint, stderr and error/1);
exit 0 answered, 1 the reader failed on the series (a damaged stream), 2 usage (also an open format), 4 the file is missing or not a file the app reads, 5 unknown series,
6 --out not writable";

/// The reader of the file, as the app opens it for each request (`natives::open_one`): the first sample, as the site asks (`chromatogram(0, id)`).
pub(super) fn open(f: &Path) -> Result<Box<dyn mzlab_core::readers::Reader>> {
    crate::lock_mass_opt::open(crate::flow_set::file_set(f)?, &Limits::desktop())
}

fn series(f: &Path, id: &str) -> Result<String> {
    open(f)?
        .chromatogram(0, id)
        .map(|c| mzlab_lettori::json::chromatogram_json(&c))
}

/// The ids of `method/1.log_series` of the file, for the hint of a series it lacks.
fn listed(f: &Path) -> String {
    let ids: Vec<String> = open(f)
        .and_then(|mut l| l.method(0))
        .ok()
        .and_then(|m| parse(m.as_bytes()).ok())
        .and_then(|v| {
            v.get("log_series").map(|s| {
                s.arr()
                    .iter()
                    .filter_map(|e| e.get("id").and_then(|i| i.str()).map(String::from))
                    .collect()
            })
        })
        .unwrap_or_default();
    if ids.is_empty() {
        "the file has no instrument log series (method/1 log_series is empty); TIC is always there"
            .into()
    } else {
        format!("the series of this file: TIC, {}", ids.join(", "))
    }
}

/// Whether the name is of an open format, whose chromatograms `trace chrom` reads.
fn open_format(f: &Path) -> bool {
    let name = f.to_string_lossy().to_lowercase();
    let name = name.strip_suffix(".gz").unwrap_or(&name);
    [
        ".mzml", ".mzxml", ".mzdata", ".mzmlb", ".mz5", ".imzml", ".mzpeak", ".xml", ".cdf",
    ]
    .iter()
    .any(|x| name.ends_with(x))
}

/// The failure of a series the reader does not find: a selector (exit 5) with the file's list.
fn unknown(e: &Error, f: &Path) -> Outcome {
    let mut o = Outcome::fail_error(e);
    o.code = crate::exit::SELECTOR;
    o.with_hint(&listed(f))
}

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--series", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [file] = p.pos.as_slice() else {
        return Outcome::fail("raw log takes one file: mzlab-cli raw log --help");
    };
    let Some(id) = p.get("--series") else {
        return Outcome::fail(
            "raw log needs --series ID (status:..., device:..., trailer:... or TIC)",
        );
    };
    let f = PathBuf::from(file);
    if let Some(e) = crate::raw_cmd::missing(std::slice::from_ref(&f)) {
        return crate::sample_select::fail(&e);
    }
    match series(&f, id) {
        Ok(json) => crate::emit(json, &p.out()),
        Err(e) if e.key == "err.channel.unknown" => unknown(&e, &f),
        Err(e) if e.key == "err.file.notAccepted" && open_format(&f) => Outcome::fail(&format!(
            "raw log reads vendor files; {file} is an open format: mzlab-cli trace chrom {} --id tic",
            crate::cmd::mcp::quote(file)
        )),
        Err(e) => crate::sample_select::fail(&e),
    }
}

#[cfg(test)]
#[path = "raw_log_cmd_tests.rs"]
pub(crate) mod tests;
