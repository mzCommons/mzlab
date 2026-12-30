//! The native executor of `table.background@1`: the rows of a feature table that match a known background ion (`mzlab_feat::background`, `background/1`). The lists are
//! the file the site serves (`contaminanti.json`), embedded here; `samples` is optional (blank files give the blank fold). Called by `flow.rs`.

use crate::flow::{read_one, write_made, Exec, FileRunner};
use mzlab_core::error::Result;
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::DataType;
use mzlab_feat::background::Ms2;

/// The lab list of background ions (one file for the page and the program).
const LISTS: &[u8] = include_bytes!("../../../mzlab/web/contaminanti.json");

pub(crate) const EXECUTORS: &[(&str, Exec)] =
    &[("table.background", Exec::File("report", background_job))];

/// The `background/1` text of `table` under the parameters of the job; `samples` empty = no blank rule.
pub fn background_text(
    job: &Job,
    table: &[u8],
    samples: &[u8],
    ms2: Option<Ms2>,
    levels: &[u8],
    spectra: &[u8],
) -> Result<String> {
    let p = &job.resolved.params;
    mzlab_feat::background::background_text_full(p, table, samples, LISTS, ms2, levels, spectra)
}

fn background_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let table = read_one(r, job, "table")?;
    let has = |port: &str| job.inputs.iter().any(|(n, v)| n == port && !v.is_empty());
    let samples = if has("samples") {
        read_one(r, job, "samples")?.1
    } else {
        Vec::new()
    };
    let file = |port: &str| -> Result<Vec<u8>> {
        if has(port) {
            Ok(read_one(r, job, port)?.1)
        } else {
            Ok(Vec::new())
        }
    };
    let (hits, keys) = (file("hits")?, file("keys")?);
    let ms2 = Ms2::of(&hits, &keys)?;
    write_made(
        r,
        job,
        background_text(
            job,
            &table.1,
            &samples,
            ms2,
            &file("levels")?,
            &file("spectra")?,
        )?,
        DataType::Report,
    )
}

#[cfg(test)]
#[path = "flow_background_tests.rs"]
mod tests;
