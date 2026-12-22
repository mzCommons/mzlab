//! The native executor of `table.match@1`: the MS2 spectrum of every row of the aligned table (`ms2_file`, the MGF of the export, so the page and the plan
//! pick the same scan) scored against a library with the engine of `spectra.match`. The query of a hit is the id of the row in the table.

use crate::flow::{read_all, read_one, Exec, FileRunner};
use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::DataType;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::rows_mgf::rows_mgf as query_mgf;

/// The executor of the step, read by the runner after its own list.
pub(crate) const EXECUTORS: &[(&str, Exec)] =
    &[("table.match", Exec::File("hits", table_match_job))];

/// The MGF of the rows with a spectrum, with the id of the row as the accession the matcher names its query by.
fn rows_mgf(r: &FileRunner, job: &Job) -> Result<String> {
    let (table, samples) = (read_one(r, job, "table")?, read_one(r, job, "samples")?);
    if table.1.first() == Some(&b'{') {
        return Err(Error::new("err.flow.export.view"));
    }
    let paths = crate::flow::all_inputs(r, job, "index");
    let open = |k: usize| match paths.get(k) {
        Some(p) => crate::flow_base::open(p),
        None => Err(Error::new("err.flow.tablematch.files")),
    };
    query_mgf(
        &mut Slice(&table.1),
        table.1.len() as u64,
        &samples.1,
        &job.resolved.params,
        &sha256_hex(&table.1),
        open,
    )
}

fn table_match_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let libraries = read_all(r, job, "library")?;
    let mgf = rows_mgf(r, job)?;
    let named: Vec<(&str, &[u8])> = libraries
        .iter()
        .map(|l| (l.0.as_str(), l.1.as_slice()))
        .collect();
    let text = crate::flow_match::match_text_set(job, ("rows.mgf", mgf.as_bytes()), &named)?;
    let out = r.work.join(format!("{}.json", job.instance.id));
    crate::flow_out::lock::put(&out, text)?;
    r.keep(out, DataType::Candidates)
}

#[cfg(test)]
#[path = "flow_tablematch_ions_tests.rs"]
mod ions_tests;
