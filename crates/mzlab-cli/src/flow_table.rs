//! The native executor of `table.filter@2`: the view (`view_json_origin`, the one the page asks of the table `.wasm`) of a `.mzfeat` under the rules the
//! parameters of the step spell, in the language of the engine (`filter`/`normalize`). The roles come from the samples file, a `samples/1` document.

use crate::flow::{read_one, write_made, FileRunner, Made};
use mzlab_core::error::Result;
use mzlab_core::flow::Job;
use mzlab_core::step::DataType;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core::view_json_origin;
use mzlab_ops::run::table::filterspec;

/// The samples file as text (a `samples/1` document; the table reads it as it is).
pub(crate) fn samples_text(bytes: &[u8]) -> Result<String> {
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

/// The `view` text of the table under the rules of the job.
pub fn filter_text(job: &Job, table: &[u8], samples: &[u8]) -> Result<String> {
    let samples =
        &mzlab_ops::run::table::pol::samples_like(&mut Slice(table), table.len() as u64, samples)?;
    let samples = samples.as_bytes();
    let spec = filterspec::spec_with_samples(&job.resolved.params, samples);
    let samples = samples_text(samples)?;
    view_json_origin(&mut Slice(table), table.len() as u64, &samples, &spec)
}

/// `table.filter`; a file scaled by a standard that is only gap filled leaves the step `ok` with a warning (`norm::filled::warnings`).
pub(crate) fn filter_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let (table, samples) = (read_one(r, job, "table")?, read_one(r, job, "samples")?);
    let text = filter_text(job, &table.1, &samples.1)?;
    let warnings = mzlab_feat::norm::filled::warnings(&text);
    let mut made = Made::new("table", write_made(r, job, text, DataType::Table)?);
    made.warnings = warnings;
    Ok(made)
}
