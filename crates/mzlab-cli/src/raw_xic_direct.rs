//! `raw xic` of a vendor file when no cache keeps its index (`docs/agenti/xic-before-index.md`): the scans are read on every core
//! (`mzlab_core::rawxic::reader`) while a second thread takes the fingerprints, and no index is built. The members and rows are those of the
//! index route byte for byte; a question that needs the index (`--ions`, `--mz-offset auto:`), an mzML and any run with a cache go the old way.

use std::path::Path;

use mzlab_core::error::Result;
use mzlab_core::mzcal::Spec;
use mzlab_core::rawxic::{reader, XicOut};
use mzlab_core::readers::{Limits, Reader};
use mzlab_core::readerxic_par::Warm;

use super::{Opened, XicAsk};
use crate::{extract, flow_set};

/// The fingerprints of the set of `f`: those already known, else one read of every member.
fn sha_of(f: &Path, sample: u32) -> Result<String> {
    let prints = match flow_set::known_prints(f)? {
        Some(p) => p,
        None => mzlab_core::upload::impronte(&mut flow_set::file_set(f)?)?,
    };
    Ok(mzlab_core::upload::set_sha256(&prints, sample))
}

/// What sample `sample` of `f` answers to `a` from its scans, or `None` when the index must answer.
pub(super) fn read(f: &Path, sample: Option<u32>, a: &XicAsk) -> Result<Option<(Opened, XicOut)>> {
    let plain = matches!(a.ask.offset, None | Some(Spec::Zero | Spec::Fixed(_)));
    if extract::is_mzml(f)
        || crate::idx_cache::dir().is_some()
        || crate::functions_opt::current().is_some()
        || a.ask.ions.is_some()
        || !plain
    {
        return Ok(None);
    }
    let name = f
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let label = sample.map_or(String::new(), |id| format!("{name}@{id}"));
    // the SHA-1 of the members (the header of an mzML) is not wanted here: left unset, every reader would read the whole file for it
    let open = || -> Result<Box<dyn Reader>> {
        let mut fs = flow_set::file_set(f)?;
        mzlab_core::upload::without_sha1(&mut fs);
        mzlab_lettori::open_sample(fs, &Limits::desktop(), sample)
    };
    let l = open()?;
    let ids: Vec<u32> = l.samples().iter().map(|s| s.id).collect();
    if let Some(id) = sample {
        mzlab_core::readers::selection::resolve(&ids, &[id])?;
    }
    let k = flow_set::sample_index(&label, &ids)?;
    let id = ids.get(k).copied().unwrap_or(0);
    let sname = l.samples().get(k).map_or(name.clone(), |s| s.name.clone());
    let container = l.format().id().to_string();
    drop(l);
    let warm = Warm {
        paths: flow_set::members(f)?.into_iter().map(|m| m.1).collect(),
    };
    let threads = std::thread::available_parallelism().map_or(1, |w| w.get());
    let (sha, out) = std::thread::scope(|s| {
        let sha = s.spawn(|| sha_of(f, id));
        let out = reader::direct(&open, k, &a.ask, a.pol, threads, Some(&warm));
        (
            sha.join().unwrap_or_else(|_| {
                Err(mzlab_core::error::Error::new("error.workStopped").with("detail", "hash"))
            }),
            out,
        )
    });
    let Some(out) = out? else { return Ok(None) };
    let note = if sample.is_none() {
        extract::several_note(&name, &ids, k)
    } else {
        String::new()
    };
    Ok(Some((
        Opened {
            name,
            container,
            sha: sha?,
            sample: Some(id),
            sname,
            note,
        },
        out,
    )))
}

#[cfg(test)]
#[path = "raw_xic_direct_tests.rs"]
mod tests;
