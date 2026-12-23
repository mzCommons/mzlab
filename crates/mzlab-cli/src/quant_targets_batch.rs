//! Batch execution and partial-failure reporting for `mzlab-cli quant targets`: keeps good files when another fails with a non-fatal error (exit 1).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use mzlab_core::error::{Error, Result};
use mzlab_feat::quant_targets::{FilePass, Job as Prepared, Outcome as Integrated};

use crate::{extract, partial_read, Outcome};

type Failed = Vec<(String, Error)>;
type Batch = (Vec<FilePass>, Option<String>, Failed);
type Joined = (Integrated, Option<String>, Failed);

/// A file of the run: its dataset, the label that picks its sample (empty: the first or only one) and the name its rows carry.
pub(super) struct Item {
    pub(super) path: PathBuf,
    pub(super) label: String,
    pub(super) name: String,
}

/// Passes in file order, keeping partial reads (exit 3) and non-fatal per-file failures (exit 1); fatal codes (2|5|6) and all-failed batches return Err.
pub(super) fn told(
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
            Err(e) => failed.push((item.name.clone(), e)),
        }
    }
    if whole.is_empty() && !failed.is_empty() {
        return Err(failed.remove(0).1);
    }
    let member = (!partial.is_empty()).then(|| format!("\"partial\":[{}]", partial.join(",")));
    Ok((whole, member, failed))
}

/// The passes of `job` over `items` on `workers` threads, joined, with `partial` and non-fatal per-file failures.
pub(super) fn integrate(job: &Prepared, items: &[Item], workers: usize) -> Result<Joined> {
    let n = items.len();
    eprintln!("note: {n} files on {workers} workers");
    let budget =
        mzlab_core::budget_auto::index_budget(mzlab_core::budget_auto::native_auto_mb(), workers);
    extract::with_tmp("quant", |tmp| {
        let stop = AtomicBool::new(false);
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
            let seen = partial_read::count();
            let made = pass(k);
            if let Err(ref e) = made
                && matches!(crate::sample_select::fail(e).code, 2 | 5 | 6)
            {
                stop.store(true, Ordering::Relaxed);
            }
            (made, partial_read::take(seen))
        });
        let (whole, partial, failed) = told(passes, items)?;
        Ok((job.finish(whole), partial, failed))
    })
}

/// Emit the table of good files and return exit 1 listing each failed file on stderr (and in `failed` for `--json`).
pub(super) fn finish_failed(
    mut table: String,
    json: bool,
    out: &Option<PathBuf>,
    mut said: String,
    failed: Vec<(String, Error)>,
    total: usize,
) -> Outcome {
    let ok = total - failed.len();
    let mut bad = Vec::with_capacity(failed.len());
    for (name, err) in &failed {
        let msg = crate::error_text::human_error(err);
        said += &format!("error: {name}: {msg}\n");
        bad.push(format!(
            "{{\"file\":{},\"error_key\":{},\"message\":{}}}",
            extract::jstr(name),
            extract::jstr(err.key),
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
