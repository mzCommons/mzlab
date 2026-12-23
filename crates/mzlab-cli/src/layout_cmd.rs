//! `mzlab-cli layout check FILE.json [--json] [--out PATH]`: validation of a saved panel layout (`layout/1`) with `mzlab_core::viewlayout`, the same document the site gives.
//! Unknown keys are listed, never fatal; a known key of the wrong type is a row of `problems[]` and exit 1.

use mzlab_core::error::{Error, Result};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli layout check: check a saved panel layout (layout/1).

usage: mzlab-cli layout check FILE.json [--data FILE...] [--json] [--out PATH]

  FILE        a layout file (JSON, schema layout/1)
  --data FILE a data file the layout would be applied to (repeatable): files[] says, for each of its panels, whether this file can show it (skipped + reason)
  --json      accepted for scripts: the output is always JSON
  --out PATH  write there instead of the standard output

layout_check/1: {ok, name, panels, made_on[], unknown[], problems[], files[]}. files[] ({file, panels[{panel, type, skipped, reason}]}) is there only with --data; reason is no_trace, no_mrm, no_spectra or no_full_scan, and a skipped panel is never an error. unknown[] lists the keys this version does not know (places like /panels/0/color): never an error.
problems[] rows are {key, place}: a known key of the wrong type or a panel with no type. Every m/z, tolerance and range must be the text the user typed.
exit codes: 0 ok, 1 the layout has problems (the document is written), 2 usage, 3 not a layout/1 document, 4 file unreadable (the layout or a --data file), 6 --out not writable";

/// A data file that cannot be read, by its path; a disk with no room for its index is not the fault of the file.
pub(crate) fn unread(e: Error, file: &std::path::Path) -> Error {
    if e.key == "err.run.output" {
        return e;
    }
    Error::new("err.cli.file").with("path", file.display())
}

fn document(path: &std::path::Path, data: &[std::path::PathBuf]) -> Result<(String, bool)> {
    let bytes =
        std::fs::read(path).map_err(|_| Error::new("err.cli.file").with("path", path.display()))?;
    let mut files = Vec::new();
    for d in data {
        let channels = crate::channels_cmd::first_sample_json(d)
            .map_err(|e| crate::layout_cmd::unread(e, d))?;
        files.push((
            d.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            channels,
        ));
    }
    mzlab_core::viewlayout::check_files(&bytes, &files)
}

pub fn run(args: Vec<String>) -> Outcome {
    let (mut file, mut out, mut data) = (None, None, Vec::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Outcome::ok(format!("{HELP}\n").into_bytes()),
            "--json" => {}
            "--out" => match it.next() {
                Some(p) => out = Some(std::path::PathBuf::from(p)),
                None => return Outcome::fail("--out needs a path"),
            },
            "--data" => match it.next() {
                Some(p) => data.push(std::path::PathBuf::from(p)),
                None => return Outcome::fail("--data needs a file"),
            },
            o if o.starts_with('-') => return Outcome::fail(&format!("unknown option {o}")),
            _ if file.is_none() => file = Some(std::path::PathBuf::from(a)),
            _ => return Outcome::fail("layout check takes one file"),
        }
    }
    let Some(file) = file else {
        return Outcome::fail("layout check needs a layout file");
    };
    match document(&file, &data) {
        Ok((t, ok)) => {
            let mut o = crate::emit(t + "\n", &out);
            if o.code == 0 && !ok {
                o.code = crate::exit::DATA;
                o.stderr = "the layout has problems: see problems[]\n".into();
            }
            o
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "layout_cmd_tests.rs"]
mod tests;
