//! `mzlab-cli flow preview KIND FILE...` (`flowpreview/1`): what the Preview of Flow shows before Start, read from the indexes of the files. The bytes
//! are those `mzlab_core::flowpreview` gives the site (`api/flowpreview`) and the app: numbers only, no verdict.

use std::path::PathBuf;

use mzlab_core::flowpreview::{self, Part};
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::raw_cmd::{missing, name_of};
use crate::sample_select::members::Picked;
use crate::Outcome;

pub(crate) const USAGE: &str = "mzlab-cli flow preview signal|parent|changes|group FILE... [--mz M] [--ppm P | --da D] [--win MIN] [--json] [--out PATH]   preview";

const HELP: &str = "mzlab-cli flow preview: what the Preview box of the Flow page shows before Start, as JSON (flowpreview/1). Numbers only, no verdict.

usage: mzlab-cli flow preview KIND FILE... [--mz M] [--ppm P | --da D] [--win MIN] [--json] [--out PATH]

  KIND     signal   the total signal of the MS1 scans of each file (counts)
           parent   with --mz: the height of the ion in each file, near the time of its strongest point (`rt`)
           changes  two files, the second the reference: the groups of cells the first has and the reference lacks (`new`) and the other way (`gone`)
           group    three or more files that are replicates: for each, the median number of changes against the others and `odd` when it is far above
  FILE     the order given is the order of the series
  --mz M   the m/z of the parent (kind parent)
  --ppm P  half width of its window in ppm; --da D the same in Da. Without them each file decides: 5 ppm at high resolution, 0.5 Da at unit resolution
  --win    minutes either side of the time of the parent, default 0.3
  --json   accepted: the answer is always JSON
  --out    write there instead of the standard output

A file without MS1 scans has no answer: exit 1. Cells are 0.05 min by 5 ppm (1 Da at unit resolution); a change needs 10 times the noise floor and 10 times the other file.
exit 0 answered, 1 a file could not be read, 2 usage, 4 a file is missing, 6 --out not writable";

const KINDS: [&str; 4] = ["signal", "parent", "changes", "group"];

pub(crate) fn run(args: Vec<String>) -> Outcome {
    match extract::parse(
        args,
        &["--mz", "--ppm", "--da", "--win", "--out"],
        &["--json"],
    ) {
        Ok(Some(p)) => answer(&p).unwrap_or_else(|o| o),
        Ok(None) => Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => Outcome::fail(&e),
    }
}

/// The query of the question from the kind, the number of files and the flags; a usage error when they do not fit.
fn question(p: &Parsed, kind: &str, files: &[PathBuf]) -> Result<String, Outcome> {
    let usage = |e: String| Outcome::fail(&e);
    let count = match kind {
        "changes" => files.len() == 2,
        "group" => files.len() >= 3,
        _ => !files.is_empty(),
    };
    if !count {
        return Err(usage(format!(
            "flow preview {kind} needs {} (see --help)",
            match kind {
                "changes" => "two files",
                "group" => "three or more files",
                _ => "a file",
            }
        )));
    }
    let mut query = format!(
        "kind={kind}&k={}",
        (0..files.len())
            .map(|k| k.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    for (flag, key) in [
        ("--mz", "mz"),
        ("--ppm", "ppm"),
        ("--da", "da"),
        ("--win", "win"),
    ] {
        if let Some(v) = p.num(flag).map_err(usage)? {
            if v <= 0.0 {
                return Err(usage(format!("{flag} needs a number above 0")));
            }
            query.push_str(&format!("&{key}={v}"));
        }
    }
    if p.get("--ppm").is_some() && p.get("--da").is_some() {
        return Err(usage("--ppm and --da exclude each other".into()));
    }
    if kind == "parent" && p.get("--mz").is_none() {
        return Err(usage("flow preview parent needs --mz M".into()));
    }
    Ok(query)
}

fn answer(p: &Parsed) -> Result<Outcome, Outcome> {
    let usage = |e: String| Outcome::fail(&e);
    let failed = |e: mzlab_core::error::Error| crate::sample_select::fail(&e);
    let Some((kind, files)) = p.pos.split_first() else {
        return Err(usage(
            "flow preview needs a kind and files (see --help)".into(),
        ));
    };
    if !KINDS.contains(&kind.as_str()) {
        return Err(usage(format!(
            "unknown kind {kind}; it is one of {}",
            KINDS.join(", ")
        )));
    }
    let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    let query = question(p, kind, &files)?;
    if let Some(e) = missing(&files) {
        return Err(failed(e));
    }
    let plan = match flowpreview::plan(&Query::parse(&query)) {
        Some(Ok(plan)) => plan,
        _ => {
            return Err(usage(
                "flow preview: the question cannot be read (see --help)".into(),
            ))
        }
    };
    let mut parts = Vec::new();
    for path in &files {
        let m = Picked::whole(path.clone());
        let part: Option<Part> = extract::with_tmp("preview", |tmp| {
            let mut s = extract::open_sample(&m.path, m.id, tmp)?;
            plan.measure(&mut s.routes)
        })
        .map_err(|e| failed(e.with("file", name_of(path))))?;
        match part {
            Some(x) => parts.push(x),
            None => {
                return Err(Outcome::fail(&format!(
                    "{} has no MS1 scans to read",
                    name_of(path)
                )))
            }
        }
    }
    let json = plan
        .finish(&parts)
        .ok_or_else(|| usage("flow preview: the answer cannot be written".into()))?;
    Ok(crate::emit(format!("{json}\n"), &p.out()))
}
