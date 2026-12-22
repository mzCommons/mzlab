//! `mzlab-cli lib manifest`: the installed libraries as a portable list (`lib-manifest/1`), and its comparison with the list of another machine.
//! The same function (`mzlab_lib::manifest`) as the Library window of the site and the app, so the bytes agree.

use mzlab_core::error::Error;
use mzlab_lib::flowmatch::installed::Mode;

use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli lib manifest: list spectral libraries as JSON (lib-manifest/1: per library `name`, `kind`, `tech`, `source`, `version`, `sha256` of the source,
`fingerprint` of the content, `spectra`, `licenses`). With --against FILE (a list made on another machine) the answer also has `diff`: `same`, `changed` (the same source in
another version), `only_here`, `only_there`. Nothing is downloaded or changed: use the list to fetch the same packages again.

usage: mzlab-cli lib manifest FILE... [--pol pos|neg] [--against LIST.json] [--out PATH]

  FILE...         .mzlib, .msp, .mgf or other library files (a text library has no source or version, only its fingerprint)
  --pol MODE      only the libraries a Flow match searches in that ion mode (pos or neg; not GC-EI), in the order of the file names, at most 16 (the others
                  are named in `left_out`): the list `spectra.match` and `table.match` use for the installed libraries. An empty list is the answer: no library; nothing is downloaded
  --against FILE  a lib-manifest/1 document from another machine
exit codes: 0 answered, 2 usage, 4 a file is missing, not readable or not a lib-manifest/1 document, 6 --out not writable";

const VALUES: &[&str] = &["--against", "--out", "--pol"];

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, VALUES, &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    if p.pos.is_empty() {
        return Outcome::fail("lib manifest needs at least one FILE");
    }
    let read = |f: &str| std::fs::read(f).map_err(|_| Error::new("err.cli.file").with("path", f));
    let mut files = Vec::new();
    for f in &p.pos {
        match read(f) {
            Ok(b) => files.push((f.clone(), b)),
            Err(e) => return Outcome::fail_error(&e),
        }
    }
    let against = match p
        .get("--against")
        .map(|f| read(f).map(|b| String::from_utf8_lossy(&b).into_owned()))
    {
        Some(Err(e)) => return Outcome::fail_error(&e),
        Some(Ok(t)) => Some(t),
        None => None,
    };
    let named: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let mode = match p.get("--pol").map(Mode::parse) {
        Some(None) => return Outcome::fail("--pol is pos or neg"),
        Some(m) => m,
        None => None,
    };
    let done = match mode {
        Some(m) => mzlab_lib::manifest::manifest_named_for(&named, against.as_deref(), m),
        None => mzlab_lib::manifest::manifest_named(&named, against.as_deref()),
    };
    match done {
        Err(e) if e.key == "err.lib.manifest.format" => Outcome::fail_error(
            &Error::new("err.cli.file").with("path", p.get("--against").unwrap_or("")),
        ),
        Err(e) => crate::sample_select::fail(&e),
        Ok(doc) => crate::emit(doc + "\n", &p.out()),
    }
}

#[cfg(test)]
#[path = "lib_manifest_cmd_tests.rs"]
mod tests;
