//! Batch execution and partial-failure reporting for `mzlab-cli quant targets`: keeps good files when another fails with a non-fatal error (exit 1).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use mzlab_core::error::{Error, Result};
use mzlab_feat::quant_targets::{FilePass, Job as Prepared, Outcome as Integrated};

use crate::{extract, partial_read, Outcome};

/// A file that failed with a non-fatal error in a multi-file run, carrying its matched blank/standard roles.
pub(super) struct FailedFile {
    pub(super) name: String,
    pub(super) err: Error,
    pub(super) blank: bool,
    pub(super) standard: bool,
}

type Batch = (Vec<FilePass>, Option<String>, Vec<FailedFile>);
type Joined = (Integrated, Option<String>, Vec<FailedFile>);

/// A file of the run: its dataset, the label that picks its sample (empty: the first or only one) and the name its rows carry.
pub(super) struct Item {
    pub(super) path: PathBuf,
    pub(super) label: String,
    pub(super) name: String,
}

/// The passes in file order, with what each read left out recorded for this thread (exit 3) and, when there is some, the member
/// `"partial":[{"file","declared","read","cause"}]` of the answer. Non-fatal per-file failures are collected (exit 1); fatal codes (2|5|6) and all-failed batches return Err.
pub(super) fn told(
    job: &Prepared,
    passes: Vec<(Result<FilePass>, Vec<partial_read::Partial>)>,
    items: &[Item],
) -> Result<Batch> {
    let (mut whole, mut partial, mut failed) =
        (Vec::with_capacity(passes.len()), Vec::new(), Vec::new());
    for ((made, lost), item) in passes.into_iter().zip(items) {
        match made {
            Ok(p) => {
                whole.push(p);
                partial.extend(lost.first().map(|p| {
                    format!(
                        "{{\"file\":{},{}}}",
                        extract::jstr(&item.name),
                        partial_read::fields(p)
                    )
                }));
                partial_read::give(lost);
            }
            Err(e) if matches!(crate::sample_select::fail(&e).code, 2 | 5 | 6) => return Err(e),
            Err(err) => failed.push(FailedFile {
                blank: job.is_blank(&item.name),
                standard: job.is_standard(&item.name),
                name: item.name.clone(),
                err,
            }),
        }
    }
    if whole.is_empty() && !failed.is_empty() {
        return Err(failed.remove(0).err);
    }
    let member = (!partial.is_empty()).then(|| format!("\"partial\":[{}]", partial.join(",")));
    Ok((whole, member, failed))
}

/// The passes of `job` over the files of `items` on `workers` threads, joined, with the `partial` member of the answer when a read left something out
/// and any non-fatal per-file failures.
pub(super) fn integrate(job: &Prepared, items: &[Item], workers: usize) -> Result<Joined> {
    let n = items.len();
    // the bytes do not depend on the workers, so the count is said on stderr and not in the log
    eprintln!("note: {n} files on {workers} workers");
    let budget =
        mzlab_core::budget_auto::index_budget(mzlab_core::budget_auto::native_auto_mb(), workers);
    extract::with_tmp("quant", |tmp| {
        let stop = AtomicBool::new(false);
        // each file is one pass on its own thread: its index (built here unless given), then every target; the passes are joined in file order
        let pass = |k: usize| {
            let it = &items[k];
            eprintln!("[{}/{n}] {}", k + 1, it.name);
            if super::is_index(&it.path) {
                return job.file(k, crate::flow_base::open(&it.path)?);
            }
            let idx = tmp.join(format!("{k}.mzidx"));
            crate::flow_pace::build_index_of(&it.path, &it.label, &idx, budget)?;
            let pass = job.file(k, crate::flow_base::open(&idx)?);
            let _ = std::fs::remove_file(&idx);
            pass
        };
        let passes = crate::par::par_map_with(workers, n, |k| {
            if stop.load(Ordering::Relaxed) {
                return (
                    Err(Error::new("err.cli.file")
                        .with("path", &items[k].name)
                        .with("detail", "stopped")),
                    Vec::new(),
                );
            }
            // what a read left out is recorded by its thread: taken here with the pass, said in file order by `told`
            let seen = partial_read::count();
            let made = pass(k);
            if let Err(ref e) = made
                && matches!(crate::sample_select::fail(e).code, 2 | 5 | 6)
            {
                stop.store(true, Ordering::Relaxed);
            }
            (made, partial_read::take(seen))
        });
        let (whole, partial, failed) = told(job, passes, items)?;
        Ok((job.finish(whole), partial, failed))
    })
}

/// Emit the table of good files and return exit 1 listing each failed file on stderr (and in `failed` for `--json`).
/// Failed blanks and standards also warn explicitly and carry `"role"` in `failed` so a missing reference is never silent.
pub(super) fn finish_failed(
    mut table: String,
    json: bool,
    out: &Option<PathBuf>,
    mut said: String,
    failed: Vec<FailedFile>,
    total: usize,
) -> Outcome {
    let ok = total - failed.len();
    let mut bad = Vec::with_capacity(failed.len());
    for f in &failed {
        let msg = crate::error_text::human_error(&f.err);
        said += &format!("error: {}: {msg}\n", f.name);
        if f.blank {
            said += &format!(
                "warning: blank {} was not read: in_blank is checked without it\n",
                f.name
            );
        }
        if f.standard {
            said += &format!(
                "warning: standard {} was not read: ion ratios are checked without it\n",
                f.name
            );
        }
        let role = if f.blank {
            ",\"role\":\"blank\""
        } else if f.standard {
            ",\"role\":\"standard\""
        } else {
            ""
        };
        bad.push(format!(
            "{{\"file\":{},\"error_key\":{},\"message\":{}{role}}}",
            extract::jstr(&f.name),
            extract::jstr(f.err.key),
            extract::jstr(&msg)
        ));
    }
    let summary = format!("{} of {total} failed ({ok} integrated)", failed.len());
    said += &format!("error: {summary}\n");
    if json {
        table = super::with_key(table, &format!("\"failed\":[{}]", bad.join(",")));
    }
    let emitted = crate::emit(table, out);
    if emitted.code != 0 {
        return emitted;
    }
    let error = Some(Box::new(crate::Failure {
        key: crate::exit::generic_key(1).to_string(),
        params: vec![
            ("failed".into(), failed.len().to_string()),
            ("total".into(), total.to_string()),
            ("ok".into(), ok.to_string()),
        ],
        hint: "the other files succeeded; check the failed files listed above".into(),
        message: summary,
        ..crate::Failure::default()
    }));
    Outcome {
        code: 1,
        stdout: emitted.stdout,
        stderr: said,
        error,
    }
}
