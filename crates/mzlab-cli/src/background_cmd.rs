//! `mzlab-cli trace background FILE`: the TIC or BPC of a file without its chemical background, the JSON of `api/tic_background`
//! (`mzlab_core::ticbg_route`, the same function as the site and the app). `--set NAME=VALUE` are the query names of the route.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::routes::{Query, Routes};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli trace background: the TIC or BPC of a file without its chemical background, as JSON.

usage: mzlab-cli trace background FILE [--sample ID] [--blank FILE [--blank-sample ID]] [--set NAME=VALUE...] [--out PATH]

  FILE        an mzML, or any single file the app reads (.raw, mzXML, .wiff, ...)
  --sample ID the sample of a file with several (.wiff), by its id from `sample list`; default the first; --blank-sample ID the same for the blank
  --blank     a blank sample, only with mode=blank: its persistent ions and their levels are the background; it needs scans of the level
  --set       kind=tic|bpc, level=N, mode=auto|quiet|blank, action=subtract|exclude, persist=0.8, res=auto|unit|hr,
              bin=1 (Da), ppm=10, block=0.01, window=15, floor=1|0, rt0=MIN, rt1=MIN (mode=quiet),
              ex=MZ:TOL,... (windows taken out), keep=MZ,... (ions left raw); NAME may carry an instance prefix (background.mode=quiet)
  --out PATH  write there instead of the standard output
  output      {\"rt\",\"y\",\"raw\",\"kind\",\"ions\":[{mz,lo,hi,persistence,cv,level,share,confidence}],\"removed\",\"windows\",\"floor\",\"params\"}
exit codes: 0 ok, 2 usage, 4 a file missing or unreadable, 5 a sample id the file does not have";

const NAMES: [&str; 15] = [
    "kind", "level", "mode", "action", "persist", "res", "bin", "ppm", "block", "window", "floor",
    "rt0", "rt1", "ex", "keep",
];

struct Request {
    file: PathBuf,
    blank: Option<PathBuf>,
    /// `--sample` and `--blank-sample` (none: the first sample).
    sample: Option<u32>,
    blank_sample: Option<u32>,
    query: Vec<(String, String)>,
    out: Option<PathBuf>,
}

fn parse(args: Vec<String>) -> std::result::Result<Option<Request>, String> {
    let mut it = args.into_iter();
    let (mut file, mut blank, mut query, mut out) = (None, None, Vec::new(), None);
    let (mut sample, mut blank_sample) = (None, None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--sample" => sample = Some(crate::items_cmd::sample_id(it.next())?),
            "--blank-sample" => blank_sample = Some(crate::items_cmd::sample_id(it.next())?),
            "--blank" => blank = Some(PathBuf::from(it.next().ok_or("--blank needs a file")?)),
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            "--set" => {
                let kv = it.next().ok_or("--set needs NAME=VALUE")?;
                let (k, v) = kv.split_once('=').ok_or("--set needs NAME=VALUE")?;
                let k = k.rsplit('.').next().unwrap_or(k);
                if !NAMES.contains(&k) {
                    return Err(format!("unknown parameter {k}"));
                }
                query.retain(|(n, _): &(String, String)| n != k);
                query.push((k.to_string(), v.to_string()));
            }
            "--help" | "-h" => return Ok(None),
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            o if file.is_none() => file = Some(PathBuf::from(o)),
            o => return Err(format!("one file only ({o})")),
        }
    }
    let file: PathBuf = file.ok_or("background needs a file (see --help)")?;
    if blank_sample.is_some() && blank.is_none() {
        return Err("--blank-sample needs --blank".into());
    }
    let mzml = |s: Option<u32>, f: Option<&PathBuf>| {
        s.is_some() && f.is_some_and(|f| crate::extract::is_mzml(f))
    };
    if mzml(sample, Some(&file)) || mzml(blank_sample, blank.as_ref()) {
        return Err(
            "--sample is for a file of several samples (.wiff, ...), an mzML holds one".into(),
        );
    }
    Ok(Some(Request {
        file,
        blank,
        sample,
        blank_sample,
        query,
        out,
    }))
}

/// The index of `file` (of its sample `id`, labelled `NAME@ID` as `dad` and `trace` label it; none: the first), the id checked first (exit 5).
pub(crate) fn index(
    file: &Path,
    id: Option<u32>,
    tmp: &Path,
    k: u32,
) -> Result<Routes<std::fs::File>> {
    let idx = tmp.join(format!("{k}.mzidx"));
    let label = match id {
        Some(i) => {
            crate::sample_select::resolve(file, &[i])?;
            let name = file
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            format!("{name}@{i}")
        }
        None => String::new(),
    };
    crate::flow_pace::build_index_of(
        file,
        &label,
        &idx,
        mzlab_core::budget_auto::native_index_budget(),
    )?;
    Ok(Routes::new(crate::open(&idx)?))
}

fn read(c: &Request, tmp: &Path) -> Result<String> {
    let mut files = HashMap::new();
    files.insert(0, index(&c.file, c.sample, tmp, 0)?);
    let mut q = Query(c.query.clone());
    if let Some(b) = &c.blank {
        files.insert(1, index(b, c.blank_sample, tmp, 1)?);
        q.0.push(("blank".into(), "1".into()));
    }
    let blank = if c.blank.is_some() { 1 } else { -1 };
    mzlab_core::ticbg_route::route_files(&mut files, 0, blank, &q)?
        .ok_or_else(|| Error::new("err.request.badValue").with("name", "file"))
}

pub fn run(args: Vec<String>) -> Outcome {
    let c = match parse(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if let Some(f) = std::iter::once(&c.file)
        .chain(c.blank.iter())
        .find(|f| !f.exists())
    {
        let e = Error::new("err.session.fileNotFound").with("name", f.display());
        return Outcome::fail_error(&e).with_hint("check the path");
    }
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("mzlab-cli-{}-background{k}", std::process::id()));
    let r = std::fs::create_dir_all(&tmp)
        .map_err(|e| Error::new("err.file.index").with("detail", e))
        .and_then(|_| read(&c, &tmp));
    let _ = std::fs::remove_dir_all(&tmp);
    match r {
        Err(e) => crate::sample_select::fail(&e),
        Ok(t) => {
            let mut o = crate::emit(t + "\n", &c.out);
            if o.code == 0 {
                // a hint only for a file read as its first sample because none was chosen
                let read = [
                    (Some(&c.file), c.sample),
                    (c.blank.as_ref(), c.blank_sample),
                ];
                for (f, s) in read {
                    if let (Some(f), None) = (f, s) {
                        o.stderr +=
                            &crate::sample_select::members::first_hint(f, "trace background");
                    }
                }
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "background_cmd_tests.rs"]
mod tests;
