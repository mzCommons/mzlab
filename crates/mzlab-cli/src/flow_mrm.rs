//! The native executor of `features.mrm@1`: the transitions of the MRM files of a series as one feature table. The bytes are
//! `mzlab_feat::mrm::mrm_table_of`, shared with the browser; this file only reads and writes the files. Of a vendor file (or any dataset only the readers
//! open) it takes the chromatograms as `file convert` would write them, with no temporary file. Called by `flow.rs`.

use std::path::Path;

use mzlab_core::error::Result;
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::readers::{Limits, Losses};
use mzlab_core::readers_mzml::guscio;
use mzlab_core::step::DataType;
use mzlab_feat::flow_ms2::{Data, Source};
use mzlab_feat::mrm::Shell;

use crate::flow::{Exec, FileRunner};
use crate::flow_made::Made;
use crate::flow_read::load;

pub(crate) const EXECUTORS: &[(&str, Exec)] = &[("features.mrm", Exec::Made(mrm_job))];

fn mrm_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let inputs = job.inputs.iter().filter(|(p, _)| p == "source");
    let (mut files, mut shells, mut lost) = (Vec::new(), Vec::new(), Vec::new());
    for a in inputs.flat_map(|(_, v)| v) {
        let path = r.path(a);
        if crate::flow_pace::reads_as_mzml(&path) {
            files.push(load(path)?);
            shells.push(None);
            continue;
        }
        let name = r.source_name(a);
        let (bytes, losses) = chromatograms(&path, a)
            .map_err(|e| e.with("file", a.label.as_deref().unwrap_or(&name)))?;
        shells.push(Some(Shell {
            sha256: a.sha256.clone(),
            cut: losses.partial(),
        }));
        if losses.partial() && !lost.contains(&losses.cause) {
            lost.push(losses.cause);
        }
        files.push((name, bytes));
    }
    let mut srcs: Vec<Source> = files
        .iter()
        .map(|f| (f.0.as_str(), Data::Bytes(&f.1)))
        .collect();
    let made = mzlab_feat::mrm::mrm_table_of(&job.resolved.params, &mut srcs, &shells, r.cap())?;
    let out = r.work.join(format!("{}.mzfeat", job.instance.id));
    crate::flow_out::lock::put(&out, made.table)?;
    let mut m = Made::new("table", r.keep(out, DataType::Table)?);
    m.warnings = made.warnings;
    m.warnings.extend(lost.into_iter().map(String::from));
    Ok(m)
}

/// The mzML of the chromatograms of the sample `a` names in the dataset at `path`, without its spectra, and what the reader could not read.
fn chromatograms(path: &Path, a: &Artifact) -> Result<(Vec<u8>, Losses)> {
    let label = a.label.as_deref().unwrap_or("");
    let id = crate::flow_set::split_sample(label).1;
    let mut l = crate::lock_mass_opt::open_sample(
        crate::flow_set::file_set(path)?,
        &Limits::desktop(),
        id,
    )?;
    let ids: Vec<u32> = l.samples().iter().map(|s| s.id).collect();
    let k = crate::flow_set::sample_index(label, &ids)?;
    let shell = guscio(&mut *l, k)?;
    let losses = l.losses(k)?;
    if let Some(t) = losses.report(path) {
        crate::said::say(&t);
    }
    Ok((shell, losses))
}

#[cfg(test)]
#[path = "flow_mrm_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "flow_mrm_vendor_tests.rs"]
pub(crate) mod vendor_tests;
