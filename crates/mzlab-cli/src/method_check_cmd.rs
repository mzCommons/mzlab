//! `mzlab-cli method check METHOD FILE [--sample ID] [--out PATH]`: a method file against a data file, the rows the Method window of the site and the app shows
//! (`methodcheck::check_against`, the same bytes). A difference is a result, never a refusal: the rows are always written; exit 1 says there is one.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Out};
use mzlab_core::labmethods::Lab;
use mzlab_core::methodcheck::{check_against, write_rows, Row};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli method check: a method file against a data file, as {\"schema\":\"method_check/1\",...}: the rows the Method window shows.

usage: mzlab-cli method check METHOD FILE [--sample ID] [--json] [--out PATH]

  METHOD      a method file the program reads (SCIEX .dam, Thermo .meth, Waters MassLynx .EXP, Shimadzu .lcm), or an Agilent method folder (.m): its ions are checked against the run when the run names that method file
  FILE        an mzML, or any single file the app reads (.raw, mzXML, .wiff, ...)
  --sample ID the sample of a file with several (.wiff), by its id from `sample list`; default the first; an id the file does not have: exit 5
  --json      accepted for scripts: the output is always JSON
  --out PATH  write there instead of the standard output

checks[]: one per item of the file ({item, kind, differences, rows[]}); a row is {what, method, data, status} with status ok, diff or na (not comparable);
what, method and data are plain text or a message {key, params}. status: match (rows were compared and none differs), differs (at least one does),
not_compared (no row has both sides: every row is na, or there is none).
A .m folder holds no acquisition settings, so the rows are its name against the method file the run records and, when they are the same name, each compound's ions against the SIM ions or the mass range of the run; with another name one row says `na`.
A difference is not an error: the rows are written (with --json and exit 1 they are the `report` of an error/1) and the exit code is 1. A method that cannot be read stops with exit 4.
exit codes: 0 match or not_compared, 1 differs, 2 usage, 4 method or file unreadable, 5 a sample id the file does not have, 6 output not written";

/// Whether the row compares something: both sides have a value.
fn compared(r: &Row) -> bool {
    r.status != "na"
}

/// The `status` of the document: `n` rows differ, `any` row was compared. No row to compare is never a match.
fn verdict(n: usize, any: bool) -> &'static str {
    match (n, any) {
        (0, false) => "not_compared",
        (0, true) => "match",
        _ => "differs",
    }
}

type Parsed = (PathBuf, PathBuf, Option<u32>, Option<PathBuf>);

fn parse(args: Vec<String>) -> std::result::Result<Option<Parsed>, String> {
    let (mut files, mut sample, mut out) = (Vec::new(), None, None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => {}
            "--sample" => sample = Some(crate::items_cmd::sample_id(it.next())?),
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ => files.push(PathBuf::from(a)),
        }
    }
    match <[PathBuf; 2]>::try_from(files) {
        Ok([m, f]) => Ok(Some((m, f, sample, out))),
        Err(_) => Err("method check needs a method file and a data file".into()),
    }
}

fn base(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// The files of a method folder: (path inside it with `/`, bytes), sorted, hidden files and files above 4 MB left out (as the site reads the folder).
fn folder_files(dir: &Path, rel: &str, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
    let bad = |_| Error::new("err.cli.file").with("path", dir.display());
    let mut es: Vec<_> = std::fs::read_dir(dir).map_err(bad)?.flatten().collect();
    es.sort_by_key(|e| e.file_name());
    for e in es {
        let n = e.file_name().to_string_lossy().into_owned();
        let r = if rel.is_empty() {
            n.clone()
        } else {
            format!("{rel}/{n}")
        };
        let p = e.path();
        if n.starts_with('.') {
            continue;
        } else if p.is_dir() {
            folder_files(&p, &r, out)?;
        } else if p.metadata().is_ok_and(|m| m.len() <= 4 << 20) {
            out.push((r, std::fs::read(&p).map_err(bad)?));
        }
    }
    Ok(())
}

/// A `.m` folder against the run of `file`: the rows of `agilent::quant::check`, the bytes the site's Method window shows.
fn check_folder(
    dir: &Path,
    file: &Path,
    sample: Option<u32>,
    tmp: &Path,
) -> Result<(String, usize)> {
    let name = base(dir);
    let mut owned = Vec::new();
    folder_files(dir, "", &mut owned)?;
    let files: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let m_doc = json::parse(mzlab_core::agilent::quant::metodo_m(&name, &files).as_bytes())?;
    let mut s = crate::extract::open_sample(file, sample, tmp)?;
    let run = s
        .mzml
        .method(&s.name, mzlab_core::method_fit::DOC_MAX as u64)?;
    let run_doc = json::parse(run.as_deref().unwrap_or("{}").as_bytes())?;
    let rows = mzlab_core::agilent::quant::check::check_run(&name, &m_doc, &run_doc);
    let n = rows.iter().filter(|r| r.status == "diff").count();
    let mut o = Out::default();
    o.raw("{\"schema\":\"method_check/1\",\"method\":")
        .str(&name)
        .raw(",\"file\":")
        .str(&s.name);
    o.raw(",\"checks\":[{\"item\":")
        .str(&s.name)
        .raw(",\"kind\":\"agilent-m\",\"differences\":")
        .int(n as i64)
        .raw(",\"rows\":");
    write_rows(&rows, &mut o);
    o.raw("}],\"differences\":")
        .int(n as i64)
        .raw(",\"status\":")
        .str(verdict(n, rows.iter().any(compared)))
        .raw("}");
    Ok((o.0, n))
}

/// The document and the number of rows that differ.
fn check(method: &Path, file: &Path, sample: Option<u32>, tmp: &Path) -> Result<(String, usize)> {
    if method.is_dir() {
        return check_folder(method, file, sample, tmp);
    }
    let bytes = std::fs::read(method)
        .map_err(|_| Error::new("err.cli.file").with("path", method.display()))?;
    let lab = Lab::read(&base(method), bytes);
    let m = lab
        .res
        .as_ref()
        .map_err(|why| Error::new("err.dam.unreadable").with("message", why.clone()))?;
    let mut s = crate::extract::open_sample(file, sample, tmp)?;
    let items = mzlab_core::lr::open_items(
        &mut s.routes.idx,
        &mut s.mzml,
        &s.name,
        &mzlab_core::lr::Sample::default(),
    )?;
    let mut o = Out::default();
    o.raw("{\"schema\":\"method_check/1\",\"method\":")
        .str(&lab.name)
        .raw(",\"file\":")
        .str(&s.name)
        .raw(",\"checks\":[");
    let (mut total, mut any) = (0, false);
    for (i, it) in items.iter().enumerate() {
        let name = json::parse(it.info.as_bytes())?
            .get("file")
            .and_then(json::Value::str)
            .unwrap_or(&s.name)
            .to_string();
        let data = mzlab_core::itemroutes::item_method(&s.routes.idx, &mut s.mzml, &name)?;
        let v = json::parse(data.as_bytes())?;
        let rows = check_against(&v, m);
        let n = rows.iter().filter(|r| r.status == "diff").count();
        total += n;
        any |= rows.iter().any(compared);
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"item\":")
            .str(&name)
            .raw(",\"kind\":")
            .str(v.get("kind").and_then(json::Value::str).unwrap_or(""))
            .raw(",\"differences\":")
            .int(n as i64)
            .raw(",\"rows\":");
        write_rows(&rows, &mut o);
        o.raw("}");
    }
    o.raw("],\"differences\":")
        .int(total as i64)
        .raw(",\"status\":")
        .str(verdict(total, any))
        .raw("}");
    Ok((o.0, total))
}

pub fn run(args: Vec<String>) -> Outcome {
    let (method, file, sample, out) = match parse(args) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match crate::extract::with_tmp("mcheck", |tmp| check(&method, &file, sample, tmp)) {
        Err(e) => crate::sample_select::fail(&e),
        Ok((t, differs)) => {
            let mut o = crate::emit(t + "\n", &out);
            if o.code == 0 && differs > 0 {
                o.code = crate::exit::DATA;
                o.stderr = format!("{differs} rows differ between the method and the data file: see rows[].status\n");
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "method_check_tests.rs"]
mod tests;
