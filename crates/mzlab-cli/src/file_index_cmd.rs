//! `mzlab-cli file index FILE... --cache DIR`: builds the `.mzidx` of each file into the index cache ahead of the questions (`index-build/1`), so the
//! `file`, `trace`, `spectrum`, ... commands that follow with the same `--cache` reuse it. A cache that cannot be written is an error here (exit 6).

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};

use crate::extract::{self, jstr};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli file index: build the index of each file into the cache, as JSON (index-build/1: per file `status` built or reused, the cache `key`, `sha256`, `index_bytes`).

usage: mzlab-cli file index FILE... [--sample ID] [--threads N] [--out PATH]

  FILE        an mzML, or any file the app reads; the index is kept under the SHA-256 of the file, the sample, the index format and the program version
  --sample ID one sample of a file with several (.wiff); default the first; an id the file does not have: exit 5
  --threads N threads one index takes (a Thermo .raw decodes its scans on N - 2 of them from 4 up; fewer: one); default the cores; the bytes do not change
  --out PATH  write there instead of the standard output
the cache is the global flag `--cache DIR` or the variable MZLAB_CACHE (one of them is required); the other file commands reuse the entries with it,
and say `index reused` or `index built` on the standard error
exit 3: a file was read only in part (cut, or scans left out); the index is kept and the answer is whole, stderr says how many spectra were read
exit 1: with several files, one or more failed (the rest are indexed and written, `failed` lists each with its reason); a single unreadable file keeps exit 4";

/// The `files[]` member of one file.
fn one(dir: &std::path::Path, file: &std::path::Path, sample: Option<u32>) -> Result<String> {
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let label = sample.map_or(String::new(), |id| format!("{name}@{id}"));
    crate::idx_wait::sweep();
    let e = extract::with_tmp("index", |tmp| {
        let idx = tmp.join("0.mzidx");
        crate::idx_cache::make(dir, file, &label, &idx, true, || {
            crate::flow_pace::build_index_with(
                file,
                &label,
                &idx,
                mzlab_core::budget_auto::native_index_budget(),
                &mut crate::idx_wait::on_stderr(&name),
                &None,
            )
            .map(|_| ())
        })
    })?;
    let bytes = std::fs::metadata(dir.join(&e.key))
        .map_err(|x| Error::new("err.run.output").with("detail", x))?
        .len();
    Ok(format!(
        "{{\"file\":{},\"sample\":{},\"status\":\"{}\",\"key\":{},\"sha256\":\"{}\",\"index_bytes\":{bytes}}}",
        jstr(&file.display().to_string()),
        sample.map_or("null".into(), |s| s.to_string()),
        if e.reused { "reused" } else { "built" },
        jstr(&e.key),
        e.sha256
    ))
}

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--sample", "--threads", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match p.get("--threads").map(str::parse::<usize>) {
        None => mzlab_core::mzidx_par::set_threads(0),
        Some(Ok(n)) if n > 0 => mzlab_core::mzidx_par::set_threads(n),
        Some(_) => return Outcome::fail_error(&Error::new("err.cli.indexThreads")),
    }
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    if files.is_empty() {
        return Outcome::fail("file index needs a file");
    }
    let Some(dir) = crate::idx_cache::dir() else {
        return Outcome::fail("file index needs --cache DIR or MZLAB_CACHE");
    };
    let count = mzlab_core::mzidx_par::decoders().max(1);
    eprintln!(
        "{}",
        crate::error_text::notice_text(
            "note.cli.indexDecoders",
            vec![("count".into(), count.to_string())]
        )
    );
    let (mut docs, mut failed) = (Vec::new(), Vec::new());
    for f in &files {
        let res = p
            .sample(f)
            .map_err(|m| Error::new("err.cli.usage").with("message", m))
            .and_then(|sample| one(&dir, f, sample));
        match res {
            Ok(d) => docs.push(d),
            Err(e) => {
                if let Some(fatal) = crate::file_info_cmd::fatal_in_batch(&e) {
                    return fatal;
                }
                failed.push((f.display().to_string(), e));
            }
        }
    }
    if failed.is_empty() {
        let text = format!(
            "{{\"schema\":\"index-build/1\",\"cache\":{},\"files\":[{}]}}\n",
            jstr(&dir.display().to_string()),
            docs.join(",")
        );
        return crate::emit(text, &p.out());
    }
    if files.len() == 1 {
        return crate::sample_select::fail(&failed[0].1);
    }
    let body = format!(
        "{{\"schema\":\"index-build/1\",\"cache\":{},\"files\":[{}]",
        jstr(&dir.display().to_string()),
        docs.join(",")
    );
    crate::file_info_cmd::batch_failed(
        body,
        String::new(),
        &failed,
        docs.len(),
        files.len(),
        "indexed",
        &p.out(),
    )
}

#[cfg(test)]
#[path = "file_index_cmd_tests.rs"]
mod tests;
