//! The native executor of `features.union@1`: the `.mzfeat` tables of the series joined into one target list and its `union/1` document
//! (`mzlab_feat::union::union_text`, the function the `flowtab` `.wasm` calls in the browser). This file only reads and writes the files.
//! Called by `flow.rs`.

use mzlab_core::error::Result;
use mzlab_core::flow::Job;
use mzlab_core::step::DataType;

use crate::flow::{all_inputs, io, read_one, Exec, FileRunner};
use crate::flow_made::Made;

/// The steps of this file (and `features.pair`, whose code is `flow_pair.rs`), chained by `flow::all_executors`.
pub(crate) const EXECUTORS: &[(&str, Exec)] = &[
    ("features.union", Exec::Made(union_job)),
    ("features.pair", Exec::Made(pair::pair_job)),
    (
        "tp.suspects",
        Exec::File("table", crate::flow_generate::suspects_job),
    ),
];

fn union_job(r: &FileRunner, job: &Job) -> Result<Made> {
    // a series is named by the file of its table (`<id>.mzfeat`), the name the page gives it too
    let tables = all_inputs(r, job, "table")
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            Ok((name, std::fs::read(&p).map_err(io)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let u = mzlab_feat::union::union_text(&job.resolved.params, &tables)?;
    // The contaminant columns need the blanks and their samples together: one without the other is a missing port, never a silent plain list.
    let has = |port: &str| job.inputs.iter().any(|(n, v)| n == port && !v.is_empty());
    let list = if has("blanks") || has("samples") {
        let (t, s) = (read_one(r, job, "blanks")?, read_one(r, job, "samples")?);
        let num = |k: &str, d: f64| job.param(k).and_then(|v| v.f64()).unwrap_or(d);
        let fold = num("blank_fold", mzlab_feat::contaminant::DEFAULT_FOLD);
        mzlab_feat::contaminant::flag_list(&u.csv, &t.1, &s.1, fold, num("blank_tol", 0.0))?
    } else {
        u.csv
    };
    let csv = r.work.join(format!("{}.csv", job.instance.id));
    crate::flow_out::lock::put(&csv, &list)?;
    let doc = r.work.join(format!("{}.union.json", job.instance.id));
    crate::flow_out::lock::put(&doc, &u.doc)?;
    let mut made = Made::new("targets", r.keep(csv, DataType::Report)?);
    made.extra = Some(("union", r.keep(doc, DataType::Report)?));
    Ok(made)
}

#[path = "flow_pair.rs"]
pub(crate) mod pair;
