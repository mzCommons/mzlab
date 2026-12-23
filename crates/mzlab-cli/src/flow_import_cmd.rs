//! `mzlab-cli flow import`: the table of another program (mzMine, MS-DIAL, FBMN/GNPS2, mzTab-M) as one `flowpkg/1`, with the external id of every row and a report of
//! what is lost. The conversion is `mzlab_feat::import::flow`, the packing `mzlab_ops::flowpkg`: the code of the site and the app; here the files are read
//! and written.

use std::path::Path;

use mzlab_core::error::Result;
use mzlab_core::flow::build_agent;
use mzlab_core::json::{parse, Value};
use mzlab_core::zip::pack;
use mzlab_feat::import::flow::run_folder;
use mzlab_ops::flowpkg::native;

use super::{exists, field, finish, put, read};
use crate::cmd::Entry;
use crate::{extract, Outcome};

const HELP: &str = "mzlab-cli flow import: a feature table of mzMine, MS-DIAL, GNPS2 or mzTab-M as a Flow result that opens in mzLab.

usage: mzlab-cli flow import FILE... --out FILE.flowpkg [--polarity P] [--dry-run] [--force] [--json]

  FILE...       one table (mzMine full CSV, FBMN quant CSV, MS-DIAL alignment or mzTab-M 2) and what goes with it: MGF, mzMine annotations, IIN edges, GNPS2 library
                matches and network. Each file is told by its columns
  --out FILE    the package, the one of `flow save`; an existing one is never replaced without --force
  --polarity P  positive or negative, when the files do not say it
  --dry-run     say what would be lost, write nothing
  --json        flow-import/1: the files, the samples and `loss` (code, count, kept, names)
inside: the table with new row ids, the names as the other program gives them (no mzLab level), the samples, and outputs/import.json with the external id of
every row and all that was read. `kept: true` in the report is there; `kept: false` is lost. Nothing is computed.
exit: 0 done; 2 usage; 3 two files with one name; 4 a FILE is missing or no table is found; 6 the package exists (no --force) or cannot be written

example: mzlab-cli flow import quant.csv spectra.mgf --polarity positive --out result.flowpkg --dry-run";

pub(in crate::cmd) const IMPORT: Entry = Entry::new(
    "flow import",
    "mzlab-cli flow import FILE... --out FILE [--polarity P] [--dry-run]   mzMine, MS-DIAL table",
    run,
)
.schema("flow-import/1")
.exits(&[0, 2, 3, 4, 6]);

/// The report as text: one line per loss, the names under it.
fn lines(report: &str) -> Result<String> {
    let v = parse(report.as_bytes())?;
    let list = |v: &Value, k: &str| v.get(k).map_or(vec![], |x| x.arr().to_vec());
    let mut t = format!(
        "{}: {} rows, {} samples\n",
        field(&v, "program"),
        v.get("features").and_then(Value::f64).unwrap_or(0.0),
        list(&v, "samples").len()
    );
    for (kept, title) in [(false, "lost"), (true, "kept in import.json only")] {
        let is = |l: &&Value| l.get("kept").and_then(Value::bool) == Some(kept);
        let all = list(&v, "loss");
        if all.iter().any(|l| is(&l)) {
            t += &format!("{title}:\n");
        }
        for l in all.iter().filter(is) {
            let n = l.get("count").and_then(Value::f64).unwrap_or(0.0);
            t += &format!("  {n} {}\n", field(l, "text"));
            for name in list(l, "names").iter().filter_map(Value::str) {
                t += &format!("    {name}\n");
            }
        }
    }
    Ok(t)
}

fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match extract::parse(args, &["--out", "--polarity"], &["--dry-run", "--force"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let (dry, out) = (p.flag("--dry-run"), p.out());
    if p.pos.is_empty() || (out.is_none() && !dry) {
        return Outcome::fail("flow import needs one or more files and --out FILE");
    }
    let polarity = p.get("--polarity").unwrap_or("");
    if !matches!(polarity, "" | "positive" | "negative") {
        return Outcome::fail("--polarity is positive or negative");
    }
    let work = || {
        if let Some(out) = out
            .as_ref()
            .filter(|o| o.exists() && !dry && !p.flag("--force"))
        {
            return Err(exists(out, 1));
        }
        let mut files = Vec::with_capacity(p.pos.len());
        for path in p.pos.iter().map(Path::new) {
            let name = path.file_name().unwrap_or(path.as_os_str());
            files.push((name.to_string_lossy().into_owned(), read(path)?));
        }
        let files: Vec<(&str, &[u8])> = files.iter().map(|f| (&f.0[..], &f.1[..])).collect();
        let agent = build_agent("mzLab", crate::flow_mzrun::build_commit());
        let got = run_folder(&files, polarity, &agent)?;
        let folder: Vec<(&str, &[u8])> = got.files.iter().map(|f| (f.0, &f.1[..])).collect();
        let package = native("save", "{}", &pack(&folder))?;
        let text = if json {
            got.report
        } else {
            lines(&got.report)?
        };
        let note = match out.as_ref().filter(|_| !dry) {
            Some(out) => {
                put(out, &package)?;
                format!("wrote {} ({} bytes)", out.display(), package.len())
            }
            None => format!("dry run: {} bytes, nothing written", package.len()),
        };
        Ok((text.into_bytes(), vec![note]))
    };
    finish(work())
}

#[cfg(test)]
#[path = "flow_import_cmd_tests.rs"]
mod tests;
