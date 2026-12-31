//! `mzlab-cli file mzml INPUT... --out FOLDER`: an mzML written again (`mzlab_lettori::mzml_rewrite`, the writer of the site and of the app). What differs from
//! `file mzpeak`: only mzML files are taken, and an original is never replaced.
use std::fs::File;
use std::path::Path;

use mzlab_core::error::{Error, Result};
use mzlab_lettori::mzml_rewrite::Summary;

use super::{mzml_stem, Args, Counts, Job};
use crate::Outcome;

/// One job for each mzML the inputs name, and the notes on what a folder holds beside them.
pub(super) fn jobs(a: &Args) -> std::result::Result<(Vec<Job>, String), Outcome> {
    let missing = |what: &str| {
        let hint = "pass an mzML or a folder of them; `mzlab-cli file convert` makes the mzML of a vendor file";
        let mut o = Outcome::fail(what).with_hint(hint);
        o.code = crate::exit::INPUT;
        o
    };
    let skip = a.out.canonicalize().unwrap_or_else(|_| a.out.clone());
    let (named, mut files) =
        crate::convert_scan::gather(&a.inputs, &skip, false).map_err(|e| missing(&e))?;
    let mut said = String::new();
    for p in named {
        if mzml_stem(&p).is_some() {
            files.push(p);
        } else if a.inputs.contains(&p) {
            return Err(missing(&format!("{}: not an mzML", p.display())));
        } else {
            said += &format!("note: {}: not an mzML, left aside\n", p.display());
        }
    }
    if files.is_empty() {
        return Err(missing("no mzML in the inputs"));
    }
    files.sort();
    files.dedup();
    let list: Vec<Job> = files
        .iter()
        .filter_map(|p| {
            Some(Job {
                input: p.display().to_string(),
                to: a.out.join(format!("{}.mzML", mzml_stem(p)?)),
                mzml: Ok(p.clone()),
            })
        })
        .collect();
    let real = |p: &Path| p.canonicalize().ok();
    let inputs: Vec<_> = files.iter().filter_map(|p| real(p)).collect();
    if let Some(j) = list
        .iter()
        .find(|j| real(&j.to).is_some_and(|to| inputs.contains(&to)))
    {
        let what = format!("{} would be written over an input", j.to.display());
        return Err(Outcome::fail(&what).with_hint("choose another --out folder"));
    }
    Ok((list, said))
}

pub(super) fn counts(s: &Summary) -> Counts {
    vec![
        ("bytes", s.bytes.to_string()),
        ("spectra", s.spectra.to_string()),
        ("chromatograms", s.chromatograms.to_string()),
        ("lost", s.lost.to_string()),
        ("cut", s.cut.to_string()),
        ("counts", s.counts.to_string()),
        ("ids", s.ids.to_string()),
        ("terms", s.terms.to_string()),
    ]
}

/// What a damaged input could not give, in words.
pub(super) fn partial(s: &Summary) -> Option<String> {
    let lost = format!(
        "{} spectra or chromatograms are broken or missing and are not in the new file",
        s.lost
    );
    match (s.cut, s.lost) {
        (false, 0) => None,
        (false, _) => Some(lost),
        (true, 0) => Some("the file ends before its end; every spectrum was kept".into()),
        (true, _) => Some(format!("the file ends before its end; {lost}")),
    }
}

/// The gzip `src` unpacked in the file `to`, every member, as the readers do.
pub(super) fn unzipped(src: File, to: &Path) -> Result<File> {
    let bad = |e| Error::io("err.file.zlib", e);
    let most = mzlab_core::gunzip::most(src.metadata().map_err(bad)?.len());
    let members = mzlab_core::gunzip::Members::new(std::io::BufReader::new(src));
    let mut out = File::create(to).map_err(|e| crate::emit::output_error(to, e))?;
    let n = std::io::copy(&mut std::io::Read::take(members, most + 1), &mut out).map_err(bad)?;
    if n > most {
        return Err(Error::new("err.file.gzHuge").with("gb", most / 1_000_000_000));
    }
    File::open(to).map_err(bad)
}
