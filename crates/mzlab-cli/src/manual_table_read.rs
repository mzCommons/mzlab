//! The samples of the files of `peak table`: their `/api/mrm` transitions and what was not read of them. A file that is damaged, or holds nothing to
//! integrate, is never a sample without peaks: it is recorded as a partial read (`partial_read`: a line on stderr and exit 3, as `file info`), and the
//! `read` member of its sample gives the cause to the engine (`manint::auto_text`, key `partial`).

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::fileroutes::mrm_transitions;
use mzlab_core::json::Out;
use mzlab_core::manint::NO_CHANNEL;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers::{Limits, Losses};

use super::ions_cmd::{self, IonAsk};
use crate::partial_read;
use crate::sample_label::wiff_names::wiff_name;

/// One sample read from a file: its name, its `/api/mrm` transitions, its spectra, the cause of what was not read (empty: nothing is missing) and,
/// when the ion scale was asked, the `method/1` of the sample.
pub(super) struct Sample {
    pub name: String,
    pub transitions: String,
    pub ions: Option<ions_cmd::Read>,
    scans: usize,
    cause: String,
}

impl Sample {
    /// The sample as the engine takes it, after its name and its facts.
    pub(super) fn put(&self, o: &mut Out) {
        o.raw(&format!(",\"read\":{{\"scans\":{},\"cause\":", self.scans))
            .str(&self.cause)
            .raw("},\"transitions\":")
            .raw(&self.transitions);
    }

    /// Says a sample with no channel: nothing at all in the file is a file not read, spectra alone are another kind of data.
    fn said(self, warn: &mut String) -> Sample {
        if self.transitions != "[]" || !self.cause.is_empty() {
            return self;
        }
        if self.scans == 0 {
            let text = crate::error_text::human_error(&Error::new(NO_CHANNEL));
            partial_read::record_unread(&self.name, NO_CHANNEL, &text);
        } else {
            *warn += &format!("note: {}: no SIM or MRM channel, {} spectra: this command integrates channels; for the spectra use quant targets (a list of m/z) or features\n", self.name, self.scans);
        }
        self
    }
}

/// The name of a file, without its folder.
fn name_of(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// An mzML, opened as `file info` opens it: the same refusal of a file that is none, the same count of what is damaged.
fn mzml(p: &Path, ions: Option<&IonAsk>, warn: &mut String) -> Result<Sample> {
    let seen = partial_read::count();
    crate::extract::with_tmp("table", |tmp| {
        let mut s = crate::extract::open_sample(p, None, tmp)?;
        let transitions = mrm_transitions(&mut s.mzml, &s.chroms)?;
        let ions = ions.map(|a| ions_cmd::read(a, p, None, &mut s.mzml, &s.chroms, &s.name, warn));
        let lost = partial_read::since(seen).into_iter().next();
        Ok(Sample {
            name: s.name,
            transitions,
            ions,
            scans: s.routes.idx.scans.len(),
            cause: lost.map_or(String::new(), |l| l.cause),
        })
    })
}

/// (name, `/api/mrm` transitions) of every sample of the file `p`; a sample whose records lie past the end of its file (a copy cut short) adds a line
/// to `warn`, the table keeps what was read before the cut.
pub(super) fn samples_of(
    p: &Path,
    taken: &mut Vec<String>,
    warn: &mut String,
    ions: Option<&IonAsk>,
    labels: &[String],
) -> Result<Vec<Sample>> {
    let name = name_of(p);
    if crate::extract::is_mzml(p) {
        let s = mzml(p, ions, warn)?.said(warn);
        taken.push(name);
        return Ok(vec![s]);
    }
    let mut l = crate::lock_mass_opt::open(crate::flow_set::file_set(p)?, &Limits::desktop())?;
    let stem = name.rsplit_once('.').map_or(name.as_str(), |s| s.0);
    let wiff = name.to_lowercase().ends_with(".wiff");
    let list: Vec<(u32, String, usize)> = l
        .samples()
        .iter()
        .map(|c| (c.id, c.name.clone(), c.scansioni))
        .collect();
    let mut out = Vec::new();
    for (c, (id, given, scans)) in list.iter().enumerate() {
        let shell = mzlab_core::readers_mzml::guscio(l.as_mut(), c)?;
        let size = shell.len() as u64;
        let mut m = Mzml::new(shell, size);
        let chroms = m.chromatograms(0)?;
        let n = if wiff {
            wiff_name(stem, given, labels.get(c).map(String::as_str), taken)
        } else {
            format!("{stem}.mzML")
        };
        let missing = l.missing(c);
        if missing > 0 {
            *warn += &format!("warning: {n}: {missing} records past the end of the file (cut short?): only the points before the cut are integrated\n");
        }
        let lost: Losses = l.losses(c)?;
        partial_read::record(&n, &lost, missing > 0);
        taken.push(n.clone());
        let transitions = mrm_transitions(&mut m, &chroms)?;
        let ions = ions.map(|a| ions_cmd::read(a, p, Some(*id), &mut m, &chroms, &n, warn));
        let cause = if lost.partial() { lost.cause } else { "" };
        let s = Sample {
            name: n,
            transitions,
            ions,
            scans: *scans,
            cause: cause.to_string(),
        };
        out.push(s.said(warn));
    }
    Ok(out)
}

/// The place of a file that cannot be read, among others that can (`--auto`): a sample with no channel and the key of the error, so the good files keep
/// their answer and their order. The only file, and any other error (memory, a file that is not there), stops the call.
pub(super) fn unread(p: &Path, files: &[PathBuf], e: Error) -> Result<Vec<Sample>> {
    let of_the_file = e.key.starts_with("err.file.") && e.key != "err.file.index";
    if files.len() < 2 || !of_the_file {
        return Err(e);
    }
    let name = name_of(p);
    partial_read::record_unread(&name, e.key, &crate::error_text::human_error(&e));
    Ok(vec![Sample {
        name,
        transitions: "[]".into(),
        ions: None,
        scans: 0,
        cause: e.key.to_string(),
    }])
}
