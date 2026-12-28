//! `mzlab-cli sample vars`: the variables of a set of files (`sample-vars/1`), from their names and, with `--read`, from the files: the instrument the header
//! names and the folder, the two facts the page and the app send for «Group by» (`samples/facts.rs`).

use std::path::Path;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_core::mzmlhead::Mzml;

use super::list;
use crate::Outcome;

/// The arguments of `vars`: the names, the manual variable as the tail of the body, `--read`.
struct Args {
    names: Vec<String>,
    manual: String,
    read: bool,
}

fn parse(args: Vec<String>) -> std::result::Result<Args, String> {
    let (mut src, mut pos, mut sep, mut has) = ("-".to_string(), None, None, None);
    let (mut substring, mut read) = (false, false);
    // the names as words (`sample vars NAME...`, as its usage says), else the lines of --names or stdin
    let mut given: Vec<String> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--names" => src = it.next().ok_or("--names needs a file")?,
            "--pos" => {
                let p = it.next().ok_or("--pos needs a number")?;
                pos = Some(p.parse::<i64>().map_err(|_| "--pos needs a number")?);
            }
            "--sep" => sep = Some(it.next().ok_or("--sep needs characters")?),
            "--has" => has = Some(it.next().ok_or("--has needs terms")?),
            "--substring" => substring = true,
            "--read" => read = true,
            "--json" => {} // the answer is JSON already
            o if !o.starts_with('-') => given.push(o.to_string()),
            o => return Err(format!("unknown option {o}")),
        }
    }
    if pos.is_some() && has.is_some() {
        return Err("--pos and --has are two manual variables: one at a time".into());
    }
    if (sep.is_some() && pos.is_none()) || (substring && has.is_none()) {
        return Err("--sep needs --pos, --substring needs --has".into());
    }
    if !given.is_empty() && src != "-" {
        return Err("--names and NAME words do not go together".into());
    }
    let names = if given.is_empty() {
        crate::argv::names(&src)?
    } else {
        given
    };
    let mut manual = String::new();
    if let Some(p) = pos {
        let mut o = Out::default();
        o.str(sep.as_deref().unwrap_or("_-. "));
        manual = format!(",\"manual\":{{\"pos\":{p},\"sep\":{}}}", o.0);
    }
    if let Some(h) = has {
        let terms: Vec<String> = h.split(',').map(|t| t.trim().to_string()).collect();
        manual = format!(
            ",\"manual\":{{\"has\":{},\"substring\":{substring}}}",
            list(&terms)
        );
    }
    Ok(Args {
        names,
        manual,
        read,
    })
}

/// The instrument as `file items` tells it (`info.instrument`), from the header alone: no index, no scan is read.
fn instrument(path: &Path) -> Result<String> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mzml"))
    {
        let f = std::fs::File::open(path).map_err(crate::items_cmd::io)?;
        let size = f.metadata().map_err(crate::items_cmd::io)?.len();
        return Ok(Mzml::new(f, size).metadata()?.instrument);
    }
    let mut l = crate::lock_mass_opt::open(
        crate::flow_set::file_set(path)?,
        &mzlab_core::readers::Limits::desktop(),
    )?;
    let shell = mzlab_core::readers_mzml::guscio(l.as_mut(), 0)?;
    let size = shell.len() as u64;
    Ok(Mzml::new(shell, size).metadata()?.instrument)
}

/// One file of the body: the name alone or, with `--read`, the file name with its folder and its instrument.
fn file(name: &str, read: bool) -> Result<String> {
    let mut o = Out::default();
    if !read {
        o.raw("{\"name\":").str(name).raw("}");
        return Ok(o.0);
    }
    let path = Path::new(name);
    if !path.exists() {
        return Err(Error::new("err.session.fileNotFound").with("name", name));
    }
    let whole = std::path::absolute(path).map_err(crate::items_cmd::io)?;
    let text =
        |p: Option<&std::ffi::OsStr>| p.map_or(String::new(), |s| s.to_string_lossy().into_owned());
    o.raw("{\"name\":").str(&text(whole.file_name()));
    o.raw(",\"folder\":")
        .str(&text(whole.parent().map(Path::as_os_str)));
    o.raw(",\"instrument\":").str(&instrument(path)?).raw("}");
    Ok(o.0)
}

fn answer(a: &Args) -> Result<String> {
    let files = a
        .names
        .iter()
        .map(|n| file(n, a.read))
        .collect::<Result<Vec<_>>>()?;
    let body = format!("{{\"files\":[{}]{}}}", files.join(","), a.manual);
    mzlab_core::samples::route_app("variables", &body)
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&a) {
        Ok(t) => Outcome::ok((t + "\n").into_bytes()),
        // without --read the message is the one of the other name operations
        Err(e) if !a.read => Outcome::fail(&format!("{} {:?}", e.key, e.params)),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "samples_vars_tests.rs"]
mod tests;
