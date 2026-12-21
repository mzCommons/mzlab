//! `mzlab-cli spectrum link DECISIONS.json --row N --file NAME --precursor MZ [--unlink] [--ce V] [--rt MIN] [--note TEXT] [--out PATH]`: one manual
//! decision of `features.ms2_link` (link the MS2 of a file to a row, or take an automatic link away) appended to a decisions file (`ms2links/1`,
//! `mzlab_feat::ms2links::decide_text`, the same text as the page). The file goes back to the step on its `decisions` port.

use std::path::PathBuf;

use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, write, Obj};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli spectrum link: one manual MS2 link or unlink, appended to a decisions file (ms2links/1) for the decisions port of features.ms2_link.

usage: mzlab-cli spectrum link DECISIONS.json --row N --file NAME --precursor MZ [--unlink] [--ce V] [--rt MIN] [--note TEXT] [--out PATH]

  DECISIONS.json  the decisions so far (an earlier ms2links/1 result works too); a missing file starts an empty list
  --row N         row id of the feature table; --file NAME the MS2 file as the step names it; --precursor MZ its precursor
  --unlink        take the links of the row to that file away (default: link the file's MS2 to the row)
  --ce V          only this collision energy (default: every CE); --rt MIN center of the RT window of a link (default: the row RT)
  --out PATH      write there instead of the standard output (never over DECISIONS.json: an input is never overwritten)

Every decision is recorded with actor user. Exit codes: 0 written; 2 usage or a bad decision (err.ms2links.decision); 4 unreadable file; 6 output.";

pub fn run(args: Vec<String>) -> Outcome {
    let (mut file, mut out, mut d) = (None, None, Obj::new().put("op", text("link")));
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = |what: &str| it.next().ok_or(format!("{what} needs a value"));
        let num = |v: String, what: &str| {
            v.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .map(Value::Num)
                .ok_or(format!("{what} needs a number"))
        };
        let r: Result<(), String> = match a.as_str() {
            "--help" | "-h" => return Outcome::ok(format!("{HELP}\n").into_bytes()),
            "--unlink" => {
                d.set("op", text("unlink"));
                Ok(())
            }
            "--out" => val("--out").map(|v| out = Some(PathBuf::from(v))),
            "--file" | "--note" => val(&a).map(|v| d.set(&a[2..], text(&v))),
            "--row" | "--precursor" | "--ce" | "--rt" => {
                val(&a).and_then(|v| num(v, &a)).map(|x| d.set(&a[2..], x))
            }
            f if f.starts_with("--") => Err(format!("unknown option {f}")),
            _ if file.is_none() => {
                file = Some(PathBuf::from(a));
                Ok(())
            }
            _ => Err("spectrum link takes one decisions file".into()),
        };
        if let Err(m) = r {
            return Outcome::fail(&m);
        }
    }
    let Some(file) = file else {
        return Outcome::fail("spectrum link needs a decisions file");
    };
    let before = match std::fs::read(&file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            let mut o = Outcome::fail(&format!("{}: {e}", file.display()));
            o.code = 4;
            return o;
        }
    };
    match mzlab_feat::ms2links::decide_text(&before, write(&d.done()).as_bytes()) {
        Ok(t) => crate::emit(t, &out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "ms2_link_cmd_tests.rs"]
mod tests;
