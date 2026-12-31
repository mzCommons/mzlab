//! The one guard of the output flags for every command (the CLI's own flags: the site and the app have none): an output that is an input, or a
//! member of an input dataset, is a usage refusal before the command runs, and `--out -` is refused (it would be a file named `-`, not stdout).

#[path = "out_guard_flags.rs"]
mod flags;

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;

use crate::Outcome;

/// Commands that decide `--out` themselves: `sample import` has its own key for it; the `--out` of `file convert`, `file mzpeak`, `file mgf` and `file mzml` is a folder that may be its input's folder.
const OWN: &[&str] = &[
    "sample import",
    "file convert",
    "file mzpeak",
    "file mgf",
    "file mzml",
];

/// `p` with symlinks and `..` resolved; a path that is not there yet is its folder plus its name.
pub(crate) fn resolve(p: &Path) -> Option<PathBuf> {
    p.canonicalize().ok().or_else(|| {
        let dir = p
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        Some(dir.canonicalize().ok()?.join(p.file_name()?))
    })
}

/// Every flag that names a file the command writes: the flag, the one command that has it (`None`: all), and the file it writes in a folder
/// given as its value. `--out` keeps its own refusal key (agents read it); the others share `err.cli.out.flagInput`.
const OUTPUTS: &[(&str, Option<&str>, Option<&str>)] = &[
    ("--out", None, None),
    ("--report", Some("features"), Some("features-report.json")),
    ("--notes", Some("features"), None),
    ("--full", Some("raw scan"), Some("raw-scan.csv")),
    ("--figure", Some("raw isotopes"), None),
    ("--figure", Some("raw profile"), None),
    ("--figure", Some("trace cascade"), None),
    ("--log", Some("quant targets"), None),
    ("--mzid", Some("quant proteins"), None),
    ("--mztab", Some("quant proteins"), None),
    ("--report", Some("file convert"), None),
];

/// One output the line asks for: its flag, its value, and the file it writes inside a folder.
struct Wanted<'a> {
    flag: &'static str,
    value: &'a str,
    member: Option<&'static str>,
}

/// The output flags of `command` the line gives (`--flag V` and `--flag=V`) and every other word of the line, which may be an input.
fn split<'a>(command: &str, args: &'a [String]) -> (Vec<Wanted<'a>>, Vec<&'a str>) {
    let flags: Vec<_> = OUTPUTS
        .iter()
        .filter(|(_, c, _)| c.is_none_or(|c| c == command))
        .collect();
    let (mut outs, mut rest) = (Vec::new(), Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let hit = flags.iter().find_map(|&&(flag, _, member)| {
            let want = |value| {
                Some(Wanted {
                    flag,
                    value,
                    member,
                })
            };
            if a == flag {
                Some(it.next().and_then(|v| want(v.as_str())))
            } else {
                a.strip_prefix(flag)?.strip_prefix('=').map(want)
            }
        });
        match hit {
            Some(w) => outs.extend(w),
            None if !a.starts_with('-') => rest.push(a.as_str()),
            None => {}
        }
    }
    (outs, rest)
}

/// A folder that holds one acquisition: its members are not places for an answer.
fn is_dataset_dir(p: &Path) -> bool {
    mzlab_lettori::folder::is_run(p)
}

/// The input `out` collides with: the input itself, its `.wiff`/`.wiff.scan` companion, or a path inside a `.D`/`.d`/`.raw` folder.
fn collides(out: &Path, input: &Path) -> bool {
    let Some(real) = resolve(input) else {
        return false;
    };
    if is_dataset_dir(&real) {
        return out.starts_with(&real);
    }
    // a folder given as `--out` holds the answer; only a file is overwritten
    let overwrites = !out.is_dir();
    let mut others = mzlab_lettori::pair::others_in_dir(&real).into_iter();
    overwrites && (out == real || others.any(|p| resolve(&p).is_some_and(|p| p == out)))
}

/// The command, unless the line asks for an output that the guard refuses or gives a one-value flag twice (then that refusal, and nothing ran).
pub(crate) fn run(command: &str, run: fn(Vec<String>) -> Outcome, args: Vec<String>) -> Outcome {
    if let Some(refused) = check(command, &args) {
        return refused;
    }
    let Some(e) = crate::cmd::entries().find(|e| e.name == command) else {
        return run(args);
    };
    if let Err(twice) = flags::check(e, &args) {
        return twice;
    }
    let equals: Vec<String> = args.iter().filter(|a| a.contains('=')).cloned().collect();
    flags::equals_hint(e, &equals, run(args))
}

/// `Some(refusal)` when the command line asks for an `--out` that is `-`, or an output (`OUTPUTS`) that would overwrite one of its inputs; nothing
/// was written.
pub(crate) fn check(command: &str, args: &[String]) -> Option<Outcome> {
    let (mut wanted, inputs) = split(command, args);
    if OWN.contains(&command) {
        wanted.retain(|w| w.flag != "--out");
    }
    if wanted.iter().any(|w| w.flag == "--out" && w.value == "-") {
        return Some(Outcome::fail_error(&Error::new("err.cli.out.dash")));
    }
    for w in wanted {
        let Some(out) = resolve(Path::new(w.value)) else {
            continue;
        };
        // a folder value is checked as itself and as the file the command writes in it
        let member = w.member.filter(|_| out.is_dir()).map(|m| out.join(m));
        let hit = inputs.iter().find(|i| {
            let i = Path::new(i);
            i.exists()
                && [Some(&out), member.as_ref()]
                    .into_iter()
                    .flatten()
                    .any(|o| collides(o, i))
        });
        if let Some(i) = hit {
            let e = match w.flag {
                "--out" => Error::new("err.cli.out.input")
                    .with("path", w.value)
                    .with("input", i),
                f => Error::new("err.cli.out.flagInput")
                    .with("flag", f)
                    .with("path", w.value)
                    .with("input", i),
            };
            return Some(Outcome::fail_error(&e));
        }
    }
    None
}

#[cfg(test)]
#[path = "out_guard_tests.rs"]
mod tests;
