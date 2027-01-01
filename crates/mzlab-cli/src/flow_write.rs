//! The indexed-mzML write of `convert.mzml`: one sample of a dataset to a file, the losses and the decisions it reports.

use super::Source;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use mzlab_core::error::Result;
use mzlab_core::hashio::HashWrite;
use mzlab_core::mzmlwrite::Options;
use mzlab_core::readers::{Limits, Losses, Reader};
use mzlab_core::readers_mzml::{Conversion, Peaks};
use mzlab_core::spectrum_type::{SpectrumType, TypeChoice};

use crate::convert::delay::Decided;
use crate::flow::io;
use crate::flow_pace::{Stop, Stopping};

/// Writes the sample `label` (`ID` of a `NAME@ID` input; the first when empty) of the dataset at `path` to `out` as indexed mzML; true when the file keeps
/// its profile points. A failed write leaves no file.
pub(crate) fn write_mzml(
    path: &Path,
    label: Option<&str>,
    out: &Path,
    peaks: Peaks,
    opz: Options,
) -> Result<bool> {
    let how = (peaks, opz, SpectrumType::Auto);
    write_mzml_with(path, label, out, how, &mut |_, _| {}, &None).map(|w| w.0)
}

/// What `write_mzml_with` gives: profile kept, size, SHA-256, losses of the read, centroids flagged (merged, saturated), the decisions (`Decided`).
pub(super) type Written = (bool, u64, String, Losses, (usize, usize), Decided);

/// `write_mzml` telling `step(done, total)` how many scans it has written, at most once per 1 %; the file is the same with any `step`. With the flag
/// `stop` up the write ends at the next piece with `err.flow.cancelled`. Gives whether the file keeps its profile points, the size and SHA-256 of the file
/// written, hashed while it was written, what the read of the sample lost and the centroids of our own peak picking flagged (merged, saturated).
pub(crate) fn write_mzml_with(
    path: &Path,
    label: Option<&str>,
    target: &Path,
    how: (Peaks, Options, SpectrumType),
    step: &mut dyn FnMut(usize, usize),
    stop: &Stop,
) -> Result<Written> {
    let (mut reader, sample, source) = open_label(path, label)?;
    write_reader(
        &mut *reader,
        sample,
        source,
        target,
        (how, None),
        step,
        stop,
    )
}

/// The reader of the dataset at `path` and the place of the sample `label` names (`ID` of a `NAME@ID` input; the first when empty).
pub(crate) fn open_label<'a>(
    path: &'a Path,
    label: Option<&str>,
) -> Result<(Box<dyn Reader>, usize, Source<'a>)> {
    let source = Source::open(path)?;
    let label = label.unwrap_or("");
    let reader = crate::lock_mass_opt::open_sample(
        crate::flow_set::file_set(path)?,
        &Limits::desktop(),
        crate::flow_set::split_sample(label).1,
    )?;
    let ids: Vec<u32> = reader.samples().iter().map(|s| s.id).collect();
    let sample = crate::flow_set::sample_index(label, &ids)?;
    Ok((reader, sample, source))
}

/// The output of `write_reader`, opened empty: written twice when a scan is found damaged only while it is decoded (`write_whole`).
fn created(
    out: &Path,
    target: &Path,
    stop: &Stop,
) -> mzlab_core::Result<BufWriter<HashWrite<Stopping<File>>>> {
    let f = File::create(out).map_err(|e| crate::emit::output_error(target, e))?;
    Ok(BufWriter::new(HashWrite::new(Stopping::new(
        f,
        stop.clone(),
    ))))
}

/// `write_mzml_with` of a sample of an open reader of `path`. `fixed`: the spectrum-type term already decided, the points are then not looked at.
pub(crate) fn write_reader(
    reader: &mut dyn Reader,
    sample: usize,
    source: Source<'_>,
    target: &Path,
    ((peaks, opz, spectrum), fixed): ((Peaks, Options, SpectrumType), Option<TypeChoice>),
    step: &mut dyn FnMut(usize, usize),
    stop: &Stop,
) -> Result<Written> {
    let path = source.path;
    // written under a temporary name and renamed when whole, so a dead run leaves no half file under the real one
    let out_buf = crate::flow_out::lock::part_of(target);
    let out = out_buf.as_path();
    let _held = mzlab_core::partial::track(out);
    let mut pace = mzlab_core::pace::Pace::new(step);
    let lost = reader.losses(sample)?;
    if let Some(t) = lost.report(path) {
        crate::said::say(&t);
    }
    let mut conv = Conversion {
        peaks,
        opz,
        steps: Some(&[]),
        spectrum,
        ..Conversion::default()
    };
    let choice = match fixed {
        Some(c) => c,
        None => conv.type_choice(&mut *reader, sample)?,
    };
    conv.decided = Some(choice);
    crate::convert::delay::decide(&mut conv, path, &mut *reader, sample)?;
    // the flag of the first scan as the reader gives it (a scan that does not read counts as centroid: the writer reports it)
    let first = if peaks == Peaks::File && !reader.index(sample)?.is_empty() {
        reader.scan(sample, 0).ok().map(|s| (s.profile, s.level))
    } else {
        None
    };
    // The note of the file always carries the decision (`--report`, stderr of `convert`, prov.json); the mzML itself only when it is the user's or it
    // changed what the reader says, so the other files keep their bytes.
    let note = Decided(choice.text(), conv.delay.map(|a| a.json()));
    // The file keeps its profile points: the index of the next step picks the peaks, and the run says so.
    let profile = first.is_some_and(|(p, l)| p && choice.keeps(p, l));
    let mut open = |_| created(out, target, stop);
    let written = conv
        .write_whole(&mut *reader, sample, &mut open, &mut |d, t| pace.at(d, t))
        .and_then(|(mut w, flagged)| {
            w.flush()
                .map_err(|e| crate::emit::output_error(target, e))?;
            let (_, bytes, sha256) = w
                .into_inner()
                .map_err(|e| crate::emit::output_error(target, e.into_error()))?
                .finish();
            // the file is read again by the validator: a conversion its own `validate` would call INVALID fails here (a `.wasm` build of the CLI, the
            // workflow study's harness, has no validator: the site checks through its `valida` module)
            #[cfg(not(target_family = "wasm"))]
            mzlab_core::mzml_validate::check_written(std::io::BufReader::new(
                File::open(out).map_err(io)?,
            ))?;
            Ok((bytes, sha256, flagged))
        });
    match source.check().and(written) {
        // asked again once the scans are decoded: a Thermo scan that does not decode is counted only then (`warn.raw.damaged`)
        Ok((bytes, sha256, flagged)) => {
            crate::flow_out::lock::finish_part(out, target, Ok(()))?;
            let after = reader.losses(sample)?;
            match after.report(path) {
                Some(t) if after != lost => crate::said::say(&t),
                _ => {}
            }
            Ok((profile, bytes, sha256, after, flagged, note))
        }
        Err(e) => {
            let _ = std::fs::remove_file(out);
            Err(e)
        }
    }
}
