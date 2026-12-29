//! `mzlab-cli lib default`: which spectral-library packages to download for these files (`lib-default/1`). The MS2 scans of each file are counted by polarity
//! and `mzlab_lib::pick` chooses against the catalogue, the same function the site and the app call for the button "Download recommended libraries".

use std::path::{Path, PathBuf};

use mzlab_core::ei;
use mzlab_core::error::{Error, Result};
use mzlab_lib::pick::{pick_json, Counts};

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli lib default: the library packages to download by default for these files, as JSON (lib-default/1: `polarity` pos, neg, both or none,
`reason`, `ms2_scans` by polarity, `gc_ei`, `packages` with `size_bytes`, `total_bytes`), the same choice as the button \"Download recommended libraries\" of the site and the app.

usage: mzlab-cli lib default FILE... --catalog PATH|URL [--out PATH]

  FILE...         the open files: their MS2 scans (level 2 and up, MSe and All Ions too) decide the polarity; only positive: ESI+, only negative: ESI-,
                  both: both; no file, or none with a known polarity: both. GC/MS files (electron ionisation) only: the EI package, `polarity` none (`gc_ei`)
  --catalog PATH  `static/librerie/catalogo.json` of the site (a file, or an https address that is read with one GET and nothing else sent)
  --dry-run       this command only says what would be downloaded; with it nothing is written, not even --out (the answer goes to stdout)
  --out PATH      write there instead of the standard output
exit codes: 0 answered, 2 usage, 3 a file was read only in part (the answer is still whole on stdout), 4 a file or the catalog is missing, not readable or not a libraries/2 catalog, 6 --out not writable";

const VALUES: &[&str] = &["--catalog", "--out"];
const FLAGS: &[&str] = &["--dry-run"];

/// A ChemStation GC/MS file (type bytes 01 32 like the reader checks) or a `.D` folder with one: electron ionisation without a precursor, for which only an EI package helps.
fn is_gc(f: &Path) -> bool {
    let data_ms = |p: &Path| {
        p.file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("data.ms"))
            && std::fs::File::open(p).is_ok_and(|mut f| {
                use std::io::Read;
                let mut head = [0u8; 2];
                f.read_exact(&mut head).is_ok() && head == [0x01, 0x32]
            })
    };
    data_ms(f)
        || (f.is_dir()
            && std::fs::read_dir(f).is_ok_and(|d| d.flatten().any(|e| data_ms(&e.path()))))
}

/// The MS2 scans of one file by polarity: (positive, negative, unknown); `None` for an electron ionisation run of any maker (`mzlab_core::ei`).
fn ms2_scans(f: &Path) -> Result<Option<(u64, u64, u64)>> {
    extract::with_tmp("libdefault", |tmp| {
        let mut s = extract::open_sample(f, None, tmp)?;
        let scans = &s.routes.idx.scans;
        if scans.iter().any(|x| ei::in_filter(&x.filter))
            || ei::in_components(&s.mzml.metadata()?.components)
        {
            return Ok(None);
        }
        let mut n = (0, 0, 0);
        for sc in s.routes.idx.scans.iter().filter(|x| x.level >= 2) {
            match sc.polarity.signum() {
                1 => n.0 += 1,
                -1 => n.1 += 1,
                _ => n.2 += 1,
            }
        }
        Ok(Some(n))
    })
}

fn catalogue_error(what: &str, e: impl std::fmt::Display) -> Error {
    Error::new("err.cli.libdefault.catalogue")
        .with("what", what)
        .with("detail", e.to_string())
}

/// The catalogue text: a file, or one GET of an https address with a time limit (not on WASI, which has no network client).
fn catalogue(what: &str) -> Result<String> {
    if what.starts_with("https://") {
        return remote(what);
    }
    std::fs::read_to_string(what).map_err(|e| catalogue_error(what, e))
}

#[cfg(not(target_family = "wasm"))]
fn remote(what: &str) -> Result<String> {
    let r = crate::network::agent(what)
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .get(what)
        .call()
        .map_err(|e| catalogue_error(what, e))?;
    r.into_string().map_err(|e| catalogue_error(what, e))
}

#[cfg(target_family = "wasm")]
fn remote(what: &str) -> Result<String> {
    Err(Error::new("err.cli.libdefault.https").with("what", what))
}

fn counts_of(files: &[PathBuf]) -> Result<Counts> {
    let mut c = Counts {
        files: files.len() as u64,
        ..Counts::default()
    };
    let mut gc = 0;
    for f in files {
        if is_gc(f) {
            gc += 1;
            continue;
        }
        let Some((p, n, u)) = ms2_scans(f)? else {
            gc += 1;
            continue;
        };
        c.pos += p;
        c.neg += n;
        c.unknown += u;
    }
    c.gc_ei = gc > 0 && gc == files.len();
    Ok(c)
}

fn run_with(p: &Parsed) -> Result<String> {
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    let cat = catalogue(p.get("--catalog").unwrap_or_default())?;
    let c = counts_of(&files)?;
    let counts = format!(
        "{{\"files\":{},\"pos\":{},\"neg\":{},\"unknown\":{},\"gc_ei\":{}}}",
        c.files, c.pos, c.neg, c.unknown, c.gc_ei
    );
    pick_json(&cat, &counts).map_err(|e| catalogue_error("catalogue", e))
}

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, VALUES, FLAGS) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.get("--catalog").is_none() {
        return Outcome::fail(
            "lib default needs --catalog PATH|URL (the catalogo.json of the site)",
        );
    }
    if let Some(f) = p.pos.iter().find(|f| !Path::new(f).exists()) {
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", f.as_str()));
    }
    match run_with(&p) {
        Err(e) => crate::sample_select::fail(&e),
        // a dry run writes nothing: the answer goes to the standard output even with --out
        Ok(doc) => crate::emit(
            doc + "\n",
            &if p.flag("--dry-run") { None } else { p.out() },
        ),
    }
}

const SOURCES_HELP: &str = "mzlab-cli lib sources: list the public library links bundled with Identification > Libraries > Download.

usage: mzlab-cli lib sources

The JSON (lib-sources/1) preserves the menu order and original fields in sources, including
nome (name), formato (format), licenza (license), sito (source page) and url (download).
This reads no sample, contacts no server and downloads nothing. For package recommendations use lib default.";

/// Use the page asset at compile time. Never open a path or URL from the caller.
pub fn sources(args: Vec<String>) -> Outcome {
    if matches!(args.as_slice(), [arg] if arg == "--help" || arg == "-h") {
        return Outcome::ok(format!("{SOURCES_HELP}\n").into_bytes());
    }
    if !args.is_empty() {
        return Outcome::fail("lib sources takes no arguments");
    }
    let asset = include_str!("../../../mzlab/web/librerie-pubbliche.json");
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(asset) else {
        return Outcome::fail("invalid bundled library catalog");
    };
    let Some(rows) = doc["librerie"].as_array() else {
        return Outcome::fail("missing bundled library list");
    };
    let output = serde_json::json!({"schema": "lib-sources/1", "sources": rows});
    Outcome::ok(format!("{output}\n").into_bytes())
}

#[cfg(test)]
#[path = "lib_default_cmd_tests.rs"]
mod tests;
