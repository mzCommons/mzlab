//! The native executors of `export.table_csv` and `export.mztab`: the table file (`mzlab_ops::run::table::core::table_file`, the one the page
//! downloads) of a `.mzfeat` with the roles of the samples file, as CSV or as mzTab-M, so the plan and the page write the same bytes. The text goes to
//! disk in the pieces of the `_to` writer (`table_file_to`), hashed on the way: no whole file is held in memory.

use std::path::PathBuf;

use crate::flow::{read_all, read_one, FileRunner};
use crate::flow_base::open;
use crate::flow_hash::Discard;
use mzlab_core::budget::{sha256_hex, Hashing, WriteAt};
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::DataType;
use mzlab_feat::export_mztab_evidence::Files;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core::{table_file_to, view_origin};
use mzlab_ops::run::table::mztab::mztab_file_to;
use mzlab_ops::run::table::pol;

/// A view read by a step that wants a `.mzfeat` (every step but these exports): the table it stands for.
#[path = "flow_view.rs"]
pub(crate) mod view;

/// Polarity of the table: the rule of `mzlab_ops::run::table::pol` (the recipe, else the files of its lineage), the one the browser applies.
pub(crate) fn polarity_of(table: &[u8], files: &[PathBuf]) -> Result<i32> {
    let ix: Vec<_> = files.iter().filter_map(|p| open(p).ok()).collect();
    pol::of_table(&mut Slice(table), table.len() as u64, &ix)
}

/// The `.mzfeat` of this run (made by a step, a plan input, or in the working folder) whose SHA-256 is `sha`: the table a filter view was made from.
pub(crate) fn table_by_sha(r: &FileRunner, sha: &str) -> Option<PathBuf> {
    let made: Vec<PathBuf> = {
        let m = r.made.lock().unwrap_or_else(|e| e.into_inner());
        m.values().cloned().collect()
    };
    let near = std::fs::read_dir(&r.dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path());
    made.into_iter()
        .chain(r.inputs.values().cloned())
        .chain(near)
        .filter(|p| p.extension().is_some_and(|x| x == "mzfeat"))
        .find(|p| {
            std::fs::File::open(p)
                .and_then(mzlab_core::budget::sha256_hex_read)
                .is_ok_and(|h| h == sha)
        })
}

/// The file `kind` of the table under the view `spec` (empty: the whole table), written to `out` in pieces as the writer emits them; answers its size
/// and SHA-256. A failed write stops the output and is `err.cli.out`.
pub(crate) fn export_file(
    table: &[u8],
    samples: &[u8],
    kind: &str,
    files: &[PathBuf],
    spec: &str,
    out: &std::path::Path,
) -> Result<(u64, String)> {
    export_with(table, samples, kind, files, spec, None, out)
}

/// `export_file`; with `evidence` the file is the mzTab-M with the library hits and the levels of the plan.
fn export_with(
    table: &[u8],
    samples: &[u8],
    kind: &str,
    files: &[PathBuf],
    spec: &str,
    evidence: Option<&Files>,
    out: &std::path::Path,
) -> Result<(u64, String)> {
    use std::io::Write;
    let samples = crate::flow_table::samples_text(samples)?;
    let sha = sha256_hex(table);
    let pol = polarity_of(table, files)?;
    let mut f = std::io::BufWriter::new(
        std::fs::File::create(out).map_err(|e| crate::emit::output_error(out, e))?,
    );
    let mut h = Hashing::new(Discard);
    let (mut failed, mut pos) = (None, 0u64);
    let mut emit = |p: &str| {
        if failed.is_none() {
            failed = f.write_all(p.as_bytes()).err();
            // in order by construction: `Hashing` refuses only a write that is not at the end
            let _ = h.write_at(pos, p.as_bytes());
            pos += p.len() as u64;
        }
    };
    let (r, size) = (&mut Slice(table), table.len() as u64);
    match evidence {
        Some(e) => mztab_file_to(r, size, &samples, spec, &sha, pol, kind, e, &mut emit)?,
        None => table_file_to(r, size, &samples, spec, &sha, pol, kind, &mut emit)?,
    }
    if let Some(e) = failed {
        return Err(crate::emit::output_error(out, e));
    }
    f.flush().map_err(|e| crate::emit::output_error(out, e))?;
    let (_, bytes, sha) = h.finish();
    Ok((bytes, sha))
}

/// The files of an optional port (none when it is not wired).
fn port(r: &FileRunner, job: &Job, name: &str) -> Result<Vec<Vec<u8>>> {
    if job.inputs.iter().any(|(p, v)| p == name && !v.is_empty()) {
        Ok(read_all(r, job, name)?.into_iter().map(|f| f.1).collect())
    } else {
        Ok(Vec::new())
    }
}

fn export_job(r: &FileRunner, job: &Job, kind: &str, ext: &str) -> Result<Artifact> {
    let (view, samples) = (read_one(r, job, "table")?, read_one(r, job, "samples")?);
    let mut origin = job
        .inputs
        .iter()
        .find(|(p, _)| p == "table")
        .and_then(|(_, v)| v.first())
        .cloned();
    let (mut table, mut spec) = (view.1, String::new());
    if table.first() == Some(&b'{') {
        // a `table.filter` view: the table it was made from is a file of this run, and the rows kept are the view
        let (sha, rules) = view_origin(&String::from_utf8_lossy(&table))?;
        let a = Artifact {
            sha256: sha,
            bytes: 0,
            ty: DataType::Table,
            label: None,
        };
        let at = table_by_sha(r, &a.sha256).ok_or_else(|| Error::new("err.flow.export.view"))?;
        table = std::fs::read(at).map_err(|_| Error::new("err.flow.export.view"))?;
        (spec, origin) = (rules, Some(a));
    }
    let files = origin
        .and_then(|a| r.lineage(&a))
        .map(|l| l.index)
        .unwrap_or_default();
    let out = r.work.join(format!("{}.{ext}", job.instance.id));
    // under a temporary name until whole, as `lock::put` did: a run that dies leaves the old file or none
    let part = crate::flow_out::lock::part_of(&out);
    let (annot, hits) = (port(r, job, "annot")?, port(r, job, "candidates")?);
    let hits: Vec<&[u8]> = hits.iter().map(Vec::as_slice).collect();
    let evidence = Files {
        annot: annot.first().map(Vec::as_slice),
        candidates: &hits,
    };
    let evidence = (ext == "mzTab").then_some(&evidence);
    let made = export_with(&table, &samples.1, kind, &files, &spec, evidence, &part);
    let (bytes, sha) = crate::flow_out::lock::finish_part(&part, &out, made)?;
    Ok(r.keep_known(out, DataType::Report, bytes, sha))
}

/// `export.table_csv`: the file of the parameter `kind` (`full` when it is left out).
pub(crate) fn csv_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let kind = job
        .resolved
        .params
        .iter()
        .find(|(k, _)| k == "kind")
        .and_then(|(_, v)| v.str());
    let na = job
        .resolved
        .params
        .iter()
        .find(|(k, _)| k == "na_state")
        .is_some_and(|(_, v)| v.bool() == Some(true));
    let fold = job
        .resolved
        .params
        .iter()
        .find(|(k, _)| k == "blank_fold")
        .is_some_and(|(_, v)| v.bool() == Some(true));
    let qc = job
        .resolved
        .params
        .iter()
        .find(|(k, _)| k == "qc_rsd")
        .is_some_and(|(_, v)| v.bool() == Some(true));
    let kind = match (kind.unwrap_or("full"), na) {
        ("full", true) => "full_na",
        ("full_mzmine", true) => "full_mzmine_na",
        (k, _) => k,
    };
    let full = matches!(kind, "full" | "full_mzmine" | "full_na" | "full_mzmine_na");
    if (fold || qc) && full {
        let suffix = format!(
            "{}{}",
            if fold { "_fold" } else { "" },
            if qc { "_qc" } else { "" }
        );
        return export_job(r, job, &format!("{kind}{suffix}"), "csv");
    }
    export_job(r, job, kind, "csv")
}

/// `export.mztab`: the table as mzTab-M 2.0.
pub(crate) fn mztab_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let states = job
        .resolved
        .params
        .iter()
        .find(|(k, _)| k == "cell_state")
        .is_some_and(|(_, v)| v.bool() == Some(true));
    export_job(
        r,
        job,
        if states { "mztab_state" } else { "mztab" },
        "mzTab",
    )
}

#[cfg(test)]
#[path = "flow_mztab_evidence_tests.rs"]
mod evidence_tests;
