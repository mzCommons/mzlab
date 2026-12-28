//! `file fetch`: the files of a public record (Zenodo, PRIDE, MetaboLights, Metabolomics Workbench, MassIVE, Figshare) from a link, an accession or a USI (docs/agenti/public-link.md).
//! The reading of the link and of the list is `mzlab_core::publink`, shared with the site and the app; the requests are `net`.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use mzlab_core::error::{Error, Result};
use mzlab_core::pack_read::FileSink;
use mzlab_core::publink::{Record, Run};

use crate::extract;
use crate::pack_cmd::{done_json_or_text, flags};
use crate::pack_read_cmd::DirFiles;
use crate::Outcome;
use net::{list, look, save, Net, Web};

#[path = "fetch_net.rs"]
pub mod net;

pub const FETCH_HELP: &str = "mzlab-cli file fetch: public files from an archive, by link, accession or USI.

usage: mzlab-cli file fetch LINK (--dry-run | --out DIR) [--in FILE.zip] [--file NAME]... [--all] [--force] [--json]

  LINK          a page or file address, a DOI, an accession (PXD..., MSV..., MTBLS..., ST...), zenodo:NUMBER, or a USI (mzspec:MSV...:FILE:scan:N)
  --dry-run     list the files of the record with their sizes (public-files/1) and download nothing
  --out DIR     where the files go, at their paths in the record (created if missing); an existing file is never replaced without --force
  --in FILE.zip take the files inside this .zip of the record: only its list and the bytes of the files asked for are downloaded, not the whole archive
  --file NAME   a file to download, by its name in the list; repeat it for more; a .d or .raw folder and a .wiff with its .wiff.scan are one name
  --all         every file of the record that mzLab opens
archives: Zenodo, PRIDE, Metabolomics Workbench (whole archives), MassIVE, MetaboLights, Figshare. Only these hosts are asked, with GET requests that hold the public code and nothing else.
checks: the size and, where the archive gives it, the MD5 of each file, the size and CRC of a file inside a .zip; a file that is not whole is not kept.
exit: 0 done; 2 usage, or a link that names no known archive; 3 a damaged .zip (--in); 4 the record does not exist, is closed or empty; 5 no file of this name, or --in names no .zip; 6 the archive did not answer, a file came damaged, or an output exists or cannot be written";

struct Ask {
    link: String,
    out: Option<PathBuf>,
    inside: Option<String>,
    files: Vec<String>,
    all: bool,
    force: bool,
}

/// The runs asked for: `--file`, `--all`, or the file the link names. None of them is the whole list, which only `--dry-run` may answer.
fn chosen(r: &Record, a: &Ask) -> Result<Vec<Run>> {
    let known = || r.runs().into_iter().filter(|x| x.known).collect();
    if a.all {
        return Ok(known());
    }
    if !a.files.is_empty() {
        return r.pick(&a.files);
    }
    // the file the link names is one of the record, not of an archive in it
    match r.link.file.as_ref().filter(|_| a.inside.is_none()) {
        Some(f) => r.pick(std::slice::from_ref(f)),
        None if a.out.is_none() => Ok(r.runs()),
        None => {
            let v: Vec<Run> = known();
            if v.len() == 1 {
                return Ok(v);
            }
            Err(Error::new("err.publink.choose")
                .with("n", v.len())
                .with("id", &r.link.id))
        }
    }
}

fn mb(n: u64) -> String {
    format!("{:.1} MB", n as f64 / 1e6)
}

fn text(r: &Record, runs: &[Run], saved: bool) -> String {
    let mut o = format!(
        "{} {}  {}\n",
        r.link.archive.name(),
        r.link.id,
        r.link.page()
    );
    if let Some(zip) = r.zip() {
        o.push_str(&format!("inside {zip}\n"));
    }
    for x in runs {
        let size = x.bytes().map_or_else(|| "size unknown".into(), mb);
        let note = if x.known {
            ""
        } else {
            "  (mzLab does not open it)"
        };
        o.push_str(&format!("{size:>14}  {}{note}\n", x.name));
    }
    o.push_str(&format!(
        "{} {}\n",
        runs.len(),
        if saved { "downloaded" } else { "in the list" }
    ));
    o
}

fn work(net: &dyn Net, a: &Ask) -> Result<(Record, Vec<Run>)> {
    let mut r = list(net, &a.link)?;
    if let Some(zip) = &a.inside {
        r = look(net, &r, zip)?;
    }
    let runs = chosen(&r, a)?;
    let Some(out) = &a.out else {
        return Ok((r, runs));
    };
    let mut sink = DirFiles {
        root: out.clone(),
        cur: None,
    };
    let files = || runs.iter().flat_map(|x| &x.files);
    if !a.force {
        let there: Vec<_> = files()
            .filter(|f| sink.exists(&f.path).unwrap_or(false))
            .collect();
        if let Some(f) = there.first() {
            return Err(Error::new("err.pack.exists")
                .with("path", &f.path)
                .with("count", there.len()));
        }
    }
    let total: u64 = files().filter_map(|f| f.bytes).sum();
    let (mut got, mut said) = (0u64, 0u64);
    save(
        net,
        &r,
        &runs,
        &mut sink,
        &AtomicBool::new(false),
        &mut |n| {
            got += n;
            // one line every 50 MB
            if got / 50_000_000 > said {
                said = got / 50_000_000;
                let of = if total > 0 {
                    format!(" of {}", mb(total))
                } else {
                    String::new()
                };
                eprintln!("{}{of}", mb(got));
            }
        },
    )?;
    Ok((r, runs))
}

pub fn run(args: Vec<String>) -> Outcome {
    run_with(args, &Web::default())
}

fn run_with(args: Vec<String>, net: &dyn Net) -> Outcome {
    let json = flags(&args);
    let p = match extract::parse(
        args,
        &["--out", "--in", "--file"],
        &["--dry-run", "--all", "--force"],
    ) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{FETCH_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [link] = p.pos.as_slice() else {
        return Outcome::fail("file fetch needs one LINK: an address, an accession or a USI");
    };
    let dry = p.flag("--dry-run");
    let out = p.get("--out").map(PathBuf::from).filter(|_| !dry);
    if out.is_none() && !dry {
        return Outcome::fail("file fetch needs --out DIR, or --dry-run to only list the files");
    }
    let ask = Ask {
        link: link.clone(),
        out,
        inside: p.get("--in").map(String::from),
        files: p.all("--file").into_iter().map(String::from).collect(),
        all: p.flag("--all"),
        force: p.flag("--force"),
    };
    match work(net, &ask) {
        Ok((r, runs)) => Outcome::ok(done_json_or_text(
            json,
            r.json(&runs, !dry),
            text(&r, &runs, !dry),
        )),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "fetch_cmd_tests.rs"]
mod tests;
