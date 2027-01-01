//! The native executor of `spectra.centroid@1`: an mzML with profile scans becomes an mzML with one point per peak (`mzlab_core::centroids`, the
//! conversion of the archive), the step before `index.mzidx` for a profile file. An mzML with no profile scan goes through byte for byte.
//! The profile scans of a vendor file are reduced while they are read (`Centroidato`, the centroid index of the site and the app). Any other dataset of the
//! readers (a `.mzML.gz`, a vendor file of centroids) is first written as mzML with the spectrum type its reader gives.

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use mzlab_core::centroids::{mzml_to_centroids_read, Estimate, Note, Over};
use mzlab_core::error::Result;
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::json::Value;
use mzlab_core::mzmlwrite::Options;
use mzlab_core::pace::Pace;
use mzlab_core::readers::{Format, Losses};
use mzlab_core::readers_centroids::Centroidato;
use mzlab_core::readers_mzml::Peaks;
use mzlab_core::spectrum_type::{Basis, SpectrumType, TypeChoice};
use mzlab_core::step::{lock_mass, DataType, Param, Port, RunsIn, Step};

use crate::flow::{io, FileRunner, Lineage, Made};
use crate::flow_pace::{Stop, Stopping};

/// `spectra.centroid@1`: a width left out is measured on at most 64 profile scans spread over the file (reported as an estimate only when measured).
pub fn centroid_step() -> Step {
    Step {
        cv: Some("MS:1000035"),
        ins: vec![Port::new("source", DataType::Mzml, "mzML, profile or centroids")
            .many()
            .accepts(&[DataType::Raw])],
        outs: vec![Port::new("mzml", DataType::Mzml, "mzML with one point per peak").many()],
        params: vec![
            Param::number("fwhm", "Peak width")
                .min(0.0)
                .unit("Da")
                .doc("FWHM of a peak; left out, it is measured on the isolated peaks of the file")
                .estimate(),
            Param::number("threshold", "Threshold")
                .min(0.0)
                .unit("sigma")
                .default_num(3.0)
                .doc("A peak is kept when it stands this many sigma over the background (Poisson Z for counts); left out, the value of the mode of the file"),
            lock_mass(),
        ],
        runs_in: RunsIn {
            wasm: Some("wasip1 (mzlab-cli)"),
            native: true,
            ..RunsIn::default()
        },
        errors: vec!["err.file.xml", "err.file.numpress", "error.memoryBudget"],
        per_item: true,
        cost: Some(1.0),
        ..Step::core(
            "spectra.centroid",
            "Centroid the spectra",
            "Reduces every profile scan of an mzML to one point per peak with the centroider of the archive; centroid scans, chromatograms and a file with no profile scan are left as they are.",
        )
    }
}

fn number(job: &Job, name: &str) -> Option<f64> {
    job.param(name).and_then(|v| v.f64())
}

/// `spectra.centroid`: the centroid mzML of one file, named after the file for the steps that follow.
pub(crate) fn job(r: &FileRunner, job: &Job) -> Result<Made> {
    let gate = r.gate(job);
    let mut pace = gate.pace();
    job_with(r, job, &mut pace, &gate.stop)
}

/// `job` telling `step(done, total)` how many scans it has written, at most once per 1 %; the file made is the same with any `step`. With the flag `stop`
/// up it ends at the next piece it reads or writes with `err.flow.cancelled` and leaves no file.
pub(crate) fn job_with(
    r: &FileRunner,
    job: &Job,
    step: &mut dyn FnMut(usize, usize),
    stop: &Stop,
) -> Result<Made> {
    let input = &job.inputs[0].1[0];
    let name = r.source_name(input);
    let out = r.work.join(crate::flow_base::convert_file(
        &job.instance.id,
        job.item_root.as_deref().unwrap_or("0"),
    ));
    let over = Over {
        fwhm: number(job, "fwhm"),
        threshold: number(job, "threshold"),
    };
    let target = out;
    if let Some((used, lost)) = vendor(
        &r.path(input),
        input.label.as_deref(),
        &target,
        over,
        step,
        stop,
    )? {
        return made(r, job, target, name, used, Some(lost));
    }
    let read = as_mzml(&r.path(input), input.label.as_deref(), &target, step, stop)?;
    let src = read.path;
    let mut pace = Pace::new(step);
    let out = crate::flow_out::lock::part_of(&target);
    let _held = mzlab_core::partial::track(&out);
    let written = File::create(&out)
        .map_err(|e| crate::emit::output_error(&target, e))
        .and_then(|f| {
            let mut w = BufWriter::new(Stopping::new(f, stop.clone()));
            let used = mzml_to_centroids_read(
                || {
                    let f = File::open(&src).map_err(io)?;
                    Ok(BufReader::new(Stopping::new(f, stop.clone())))
                },
                &mut w,
                &name,
                over,
                &mut |d, t| pace.at(d, t),
            )?;
            w.flush()
                .map_err(|e| crate::emit::output_error(&target, e))?;
            Ok(used)
        });
    // a file of centroids that is the input itself, not one made here from it
    let same = read.lost.is_none() && r.hands_on(job);
    let written = written.and_then(|(used, cut)| {
        if used.is_none() && !same {
            std::fs::copy(&src, &out).map_err(io)?;
        }
        Ok((used, cut))
    });
    if read.lost.is_some() {
        let _ = std::fs::remove_file(&src);
    }
    let (used, cut) = match written {
        Ok(u) => u,
        Err(e) => {
            let _ = std::fs::remove_file(&out);
            return Err(e);
        }
    };
    if used.is_none() && same {
        let _ = std::fs::remove_file(&out);
        let a = pass_on(r, job, &src, &target)?;
        return recorded(r, job, a, name, used, None);
    }
    crate::flow_out::lock::finish_part(&out, &target, Ok(()))?;
    // the centroids of a cut mzML are a whole file: the step after it finds nothing to say, so the loss is said and recorded here
    if let Some(t) = cut.partial().then(|| cut.report(Path::new(&name))).flatten() {
        crate::said::say(&t);
    }
    let lost = read.lost.or(Some(cut));
    let mut made = made(r, job, target, name, used, lost)?;
    if let (Some((from, to)), Some(Value::Obj(file))) = (read.joined, &mut made.file) {
        let n = |x: usize| Value::Num(x as f64);
        let counts = vec![("spectra".into(), n(from)), ("joined_to".into(), n(to))];
        file.push(("moving_windows".into(), Value::Obj(counts)));
    }
    Ok(made)
}

/// The input `src` as the output of `job`, with nothing at `target`: what an earlier run left under that name is not the output of this one.
fn pass_on(r: &FileRunner, job: &Job, src: &Path, target: &Path) -> Result<Artifact> {
    if target.canonicalize().ok() != src.canonicalize().ok() {
        let _ = std::fs::remove_file(target);
    }
    let file = target.file_name().unwrap_or_default().to_string_lossy();
    r.keep_input(job, &file, DataType::Mzml)
}

/// The record of the centroid mzML `out` of the file `name`.
fn made(
    r: &FileRunner,
    job: &Job,
    out: PathBuf,
    name: String,
    used: Option<Estimate>,
    lost: Option<Losses>,
) -> Result<Made> {
    let a = r.keep(out, DataType::Mzml)?;
    recorded(r, job, a, name, used, lost)
}

/// `made` of the file `a`, already kept.
fn recorded(
    r: &FileRunner,
    job: &Job,
    a: Artifact,
    name: String,
    used: Option<Estimate>,
    lost: Option<Losses>,
) -> Result<Made> {
    let input = &job.inputs[0].1[0];
    r.trace(
        &a,
        Lineage {
            name,
            // the first file of a chain of copies; a file of centroids goes on with the same bytes, so it is no copy
            original: r.original_of(input).unwrap_or_else(|| input.sha256.clone()),
            instance: job.instance.id.clone(),
            item: job.item,
            ..Lineage::default()
        },
    );
    let mut made = made_of(job, a, used);
    // the counts stay beside what the step says of the centroids: the note of the losses alone would replace it
    if let Some(lost) = lost.filter(|l| l.partial()) {
        made.warnings.push(lost.cause.into());
        if let Some(Value::Obj(file)) = &mut made.file {
            file.push(("lost".into(), lost.note()));
        }
    }
    Ok(made)
}

/// How `convert.mzml` writes the points of a reader with the spectrum type the reader gives. The automatic type is not for this step: it may call noisy
/// profile scans of a triple quad centroids, and the step would then leave every point as a peak.
fn as_the_reader() -> ((Peaks, Options, SpectrumType), Option<TypeChoice>) {
    let keep = TypeChoice::keep(SpectrumType::Auto, Basis::Reader);
    (
        (Peaks::File, Options::default(), SpectrumType::Auto),
        Some(keep),
    )
}

/// The centroid mzML of a vendor file with profile scans, reduced while they are read, at `target`; `None` for any other file (nothing is written).
fn vendor(
    path: &Path,
    label: Option<&str>,
    target: &Path,
    over: Over,
    step: &mut dyn FnMut(usize, usize),
    stop: &Stop,
) -> Result<Option<(Option<Estimate>, Losses)>> {
    if crate::flow_pace::reads_as_mzml(path) {
        return Ok(None);
    }
    let (reader, sample, source) = crate::flow_base::open_label(path, label)?;
    if matches!(
        reader.format(),
        Format::Mzml | Format::Altro("mzml-numpress" | "mzxml" | "mzdata")
    ) {
        return Ok(None);
    }
    let mut reader = Centroidato::with(reader, over);
    if !reader.has_profile(sample)? {
        return Ok(None);
    }
    let how = as_the_reader();
    let written =
        crate::flow_base::write_reader(&mut reader, sample, source, target, how, step, stop)?;
    Ok(Some((reader.used(sample).cloned(), written.3)))
}

/// The mzML text the centroider reads: the file itself, or a temporary copy written from another dataset (`lost`: what that read left out).
struct Source {
    path: PathBuf,
    lost: Option<Losses>,
    /// The spectra before and after `Reader::join_moving_windows`, when the isolation window of the file moves at every mobility scan.
    joined: Option<(usize, usize)>,
}

/// `path` as mzML text. A dataset only the readers open (vendor file or folder, `.mzML.gz`, numpress) is written beside `target` with the points the file
/// holds, so the plan of `flow auto` takes the files the user selected; the caller removes the copy.
fn as_mzml(
    path: &Path,
    label: Option<&str>,
    target: &Path,
    step: &mut dyn FnMut(usize, usize),
    stop: &Stop,
) -> Result<Source> {
    if crate::flow_pace::reads_as_mzml(path) {
        return Ok(Source {
            path: path.to_path_buf(),
            lost: None,
            joined: None,
        });
    }
    let copy = target.with_extension("source.mzML");
    let (mut reader, sample, source) = crate::flow_base::open_label(path, label)?;
    let joined = reader.join_moving_windows(sample)?;
    let how = as_the_reader();
    let written =
        crate::flow_base::write_reader(&mut *reader, sample, source, &copy, how, step, stop)?;
    Ok(Source {
        path: copy,
        lost: Some(written.3),
        joined,
    })
}

/// The file made and what the record says of it: the note of its centroids (`centroids::Note`), or `passthrough` when the file had no profile scan.
fn made_of(job: &Job, a: Artifact, used: Option<Estimate>) -> Made {
    let mut made = Made::new("mzml", a);
    let Some(e) = used else {
        made.file = Some(Value::Obj(vec![(
            "via".into(),
            Value::Str("passthrough".into()),
        )]));
        return made;
    };
    let note = Note::of(&e, number(job, "fwhm").is_some());
    made.estimates = note.estimates;
    made.warnings
        .extend(note.warnings.into_iter().map(String::from));
    made.file = Some(note.file);
    made
}
