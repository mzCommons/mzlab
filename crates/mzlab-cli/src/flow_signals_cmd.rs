//! `mzlab-cli flow signals FILE.mzfeatf`: the strongest signals `features.detect` found in one file (`signals/1`). The bytes are those of the page
//! (`flow_signals`) and of the app (`flow/batch/signals`): one engine, `mzlab_feat::signals`.

use std::path::PathBuf;

use mzlab_feat::signals::{signals_json, MOST};

use crate::Outcome;

pub(crate) const USAGE: &str =
    "mzlab-cli flow signals FILE.mzfeatf [--top N] [--out PATH]   signals of one file";

const HELP: &str = "mzlab-cli flow signals: the strongest signals found in one file (signals/1).

usage: mzlab-cli flow signals FILE.mzfeatf [--top N] [--json] [--out PATH]

  FILE.mzfeatf  what `features.detect` wrote for one file of a run (`flow run`, `flow batch`)
  --top N       how many signals, the ones with the largest area (default 400, 0 all)
  --json        accepted: the answer is always JSON
  --out PATH    write there instead of the standard output

`count` is how many signals the file has; `mz`, `rt` (min) and `area` hold the ones given, in the order of their time. It can be read while the run goes on.
Exit codes: 0 ok; 2 usage; 4 the file is missing or is not a .mzfeatf; 6 --out cannot be written.";

struct Job {
    file: PathBuf,
    top: usize,
    out: Option<PathBuf>,
}

/// None when the help was asked.
fn job(args: Vec<String>) -> Result<Option<Job>, String> {
    let (mut file, mut top, mut out) = (None, MOST, None);
    let mut a = args.into_iter();
    while let Some(x) = a.next() {
        match x.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => {}
            "--top" => {
                let v = a.next().ok_or("--top needs a number")?;
                let n: usize = v
                    .parse()
                    .map_err(|_| format!("--top needs a whole number, not {v:?}"))?;
                top = if n == 0 { usize::MAX } else { n };
            }
            "--out" => out = Some(a.next().ok_or("--out needs a path")?.into()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ if file.is_some() => return Err(format!("one file at a time: {x}")),
            _ => file = Some(x.into()),
        }
    }
    let file = file.ok_or("no .mzfeatf file")?;
    Ok(Some(Job { file, top, out }))
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Some(j)) => j,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let read = std::fs::File::open(&j.file).and_then(|f| Ok((f.metadata()?.len(), f)));
    let unreadable = |why: &dyn std::fmt::Display| {
        Outcome::fail_error(&crate::error_text::file_error(j.file.display(), why))
    };
    let (size, mut f) = match read {
        Ok(x) => x,
        Err(e) => return unreadable(&e),
    };
    match signals_json(&mut f, size, j.top) {
        Ok(t) => crate::emit(t + "\n", &j.out),
        Err(e) if e.key == "error.badMzfeat" => unreadable(&"not a .mzfeatf"),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "flow_signals_cmd_tests.rs"]
mod tests;
