//! `mzlab-cli sirius status` and `mzlab-cli sirius send`: the SIRIUS 6 that is open on this computer and the delivery of a `.ms` file to it (`sirius_send`).

use super::delivery::{compounds, plan_json, port_file, status_json, Service};
use crate::argv::{split, Split};
use crate::Outcome;
use mzlab_core::error::{Error, Result};

pub const HELP: &str = "mzlab-cli sirius: hands spectra to the SIRIUS 6 that is open on this computer.

usage: mzlab-cli sirius status [--port N] [--json] [--out PATH]
       mzlab-cli sirius send FILE|- [--name NAME] [--dry-run] [--port N] [--json] [--out PATH]

  send FILE      the .ms file `spectrum export --format sirius` or the export of a feature table writes; - reads it from the standard input
  --name NAME    the project of SIRIUS (letters, digits, _ and -); without it the only one open, else the project mzLab, which is made when missing
  --dry-run      list the compounds that would be sent and contact nothing
  --port N       the port of the service; without it the one SIRIUS writes in .sirius/sirius-6.port of the home folder
  --json         accepted: the answer is always JSON (sirius-status/1, sirius-send/1)
  --out PATH     write the answer there instead of the standard output

example: mzlab-cli spectrum export run.mzML --format sirius --rt 6.2 | mzlab-cli sirius send -

mzLab only delivers the spectra, on this computer. It starts no computation: a search that uses a server of SIRIUS is started by you in SIRIUS.
You log in inside SIRIUS; mzLab never asks for the account. Sending the same file twice adds the features twice.
Exit codes: 0 done, 1 SIRIUS refused or kept only a part, 2 usage, 4 the file is missing or has no compound with MS2 peaks,
6 SIRIUS is not open, nobody is logged in to it, or the account has no access to its API.";

/// The options both subcommands read, with the port already parsed.
struct Ask {
    a: Split,
    port: Option<u16>,
}

fn ask(args: Vec<String>) -> std::result::Result<Ask, Outcome> {
    let a = split(
        args,
        HELP,
        &[
            ("--name", "a project name"),
            ("--port", "a port number"),
            ("--dry-run", ""),
            ("--json", ""),
        ],
    )?;
    let port = match a.last("--port").map(str::parse::<u16>) {
        None => None,
        Some(Ok(p)) if p > 0 => Some(p),
        Some(_) => return Err(Outcome::fail("--port needs a number from 1 to 65535")),
    };
    Ok(Ask { a, port })
}

fn service(port: Option<u16>) -> Result<Service> {
    Service::find(port, port_file().as_deref())
}

fn answer(done: Result<String>, out: &Option<std::path::PathBuf>) -> Outcome {
    match done {
        Ok(j) => crate::emit(format!("{j}\n"), out),
        Err(e) => Outcome::fail_error(&e),
    }
}

fn a_bad_name(project: Option<&str>) -> bool {
    project.is_some_and(|p| !super::delivery::plain(p))
}

/// `--help` of one verb shows its own form and options, not those of the other.
fn verb_help(verb: &str, args: &[String]) -> Option<Outcome> {
    let text = || crate::cmd::verb_help::of(HELP, &format!("sirius {verb}"));
    crate::cmd::wants_help(args).then(|| Outcome::ok(format!("{}\n", text()).into_bytes()))
}

pub fn status(args: Vec<String>) -> Outcome {
    if let Some(o) = verb_help("status", &args) {
        return o;
    }
    let q = match ask(args) {
        Ok(q) => q,
        Err(o) => return o,
    };
    if let Some(o) = ["--name", "--dry-run"]
        .iter()
        .find(|o| q.a.last(o).is_some())
    {
        return Outcome::fail(&format!(
            "sirius status takes no {o}: it is for sirius send"
        ));
    }
    if !q.a.pos.is_empty() {
        return Outcome::fail("sirius status takes no file");
    }
    let done = service(q.port).and_then(|s| {
        let version = s.ready()?;
        Ok(status_json(&version, &s.projects()?))
    });
    answer(done, &q.a.out)
}

pub fn send(args: Vec<String>) -> Outcome {
    if let Some(o) = verb_help("send", &args) {
        return o;
    }
    let q = match ask(args) {
        Ok(q) => q,
        Err(o) => return o,
    };
    let [file] = q.a.pos.as_slice() else {
        return Outcome::fail("sirius send needs one .ms file (or -)");
    };
    let bytes = match crate::emit::text_in(file) {
        Ok(b) => b,
        Err(_) => {
            let e = Error::new("err.cli.file").with("path", file);
            return Outcome::fail_error(&e);
        }
    };
    if a_bad_name(q.a.last("--name")) {
        return Outcome::fail("--name takes letters, digits, _ and -");
    }
    let done = compounds(&bytes).and_then(|list| {
        if q.a.last("--dry-run").is_some() {
            return Ok(plan_json(&list));
        }
        let sent = service(q.port)?.send(list, q.a.last("--name"), false)?;
        Ok(sent.json())
    });
    answer(done, &q.a.out)
}
