//! The native executor of `features.mrm@1`: the transitions of the MRM files of a series as one feature table. The bytes are
//! `mzlab_feat::mrm::mrm_table`, shared with the browser; this file only reads and writes the files. Called by `flow.rs`.

use mzlab_core::error::Result;
use mzlab_core::flow::Job;
use mzlab_core::step::DataType;
use mzlab_feat::flow_ms2::{Data, Source};

use crate::flow::{read_all, Exec, FileRunner};
use crate::flow_made::Made;

pub(crate) const EXECUTORS: &[(&str, Exec)] = &[("features.mrm", Exec::Made(mrm_job))];

fn mrm_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let files = read_all(r, job, "source")?;
    let mut srcs: Vec<Source> = files
        .iter()
        .map(|f| (f.0.as_str(), Data::Bytes(&f.1)))
        .collect();
    let made = mzlab_feat::mrm::mrm_table(&job.resolved.params, &mut srcs, r.cap())?;
    let out = r.work.join(format!("{}.mzfeat", job.instance.id));
    crate::flow_out::lock::put(&out, made.table)?;
    let mut m = Made::new("table", r.keep(out, DataType::Table)?);
    m.warnings = made.warnings;
    Ok(m)
}

#[cfg(test)]
#[path = "flow_mrm_tests.rs"]
pub(crate) mod tests;
