//! The feature steps run on files: `convert.mzml`, `features.table` and the base chain of the Flow canvas (`index.mzidx`, `features.detect`,
//! `features.align`, `features.gapfill`). The recipe of the engine is
//! the one the Pipeline panel takes with no setting (`run::recipe_for`: the profile of the first file of the series) with the values the plan writes on
//! top (`steps::recipe_map`); a value the plan leaves out that differs from the canonical one is reported as an estimate. Called by `flow.rs`.

use std::fs::File;
use std::path::{Path, PathBuf};

use mzlab_core::budget::MemBudget;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job, Mem};
use mzlab_core::idxread::Index;
use mzlab_core::mzidx::DEFAULT_BUDGET;
use mzlab_core::mzmlwrite::{Options, ZLIB_LEVEL};
use mzlab_core::readers_mzml::Peaks;
use mzlab_core::spectrum_type::SpectrumType;
use mzlab_core::step::DataType;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::slabs::{self, Stored};
use mzlab_ops::run::feat::run;
use mzlab_ops::run::feat::run::meta::{recipe_adjusted, written};

#[cfg(test)]
#[path = "flow_record_tests.rs"]
pub(crate) mod flow_record_tests;

#[cfg(test)]
#[path = "flow_prov_estimates_tests.rs"]
mod flow_prov_estimates_tests;

#[path = "flow_indexes.rs"]
pub(crate) mod flow_indexes;

#[cfg(test)]
#[path = "flow_indexes_tests.rs"]
pub(crate) mod flow_indexes_tests;

use crate::flow::{io, FileRunner, Lineage, Made};
use crate::flow_made::named_preset;
use crate::flow_pace::{Gate, Gated};
pub(crate) use flow_indexes::Indexes;

#[path = "flow_recipe.rs"]
mod recipe_of;
use recipe_of::align_recipe;
pub(crate) use recipe_of::{rebuild, rebuild_fixed};

pub(crate) fn open(path: &PathBuf) -> Result<Index<File>> {
    #[cfg(test)]
    flow_indexes_tests::opened(path);
    let f = File::open(path).map_err(io)?;
    let size = f.metadata().map_err(io)?.len();
    Index::open(f, size)
}

fn item_path(r: &FileRunner, job: &Job) -> PathBuf {
    r.path(&job.inputs[0].1[0])
}

pub(crate) fn out_path(r: &FileRunner, job: &Job, ext: &str) -> PathBuf {
    match &job.item_root {
        Some(k) => r.work.join(format!("{}-{k}.{ext}", job.instance.id)),
        None => r.work.join(format!("{}.{ext}", job.instance.id)),
    }
}

/// `index.mzidx`: the index of one file (mzML or any single file a reader takes).
pub(crate) fn index_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let source = item_path(r, job);
    let budget = job.resolved.params.iter().find(|p| p.0 == "budget");
    let budget = budget
        .and_then(|p| p.1.f64())
        .map_or(DEFAULT_BUDGET, |b| b as usize);
    let out = out_path(r, job, "mzidx");
    let label = job.inputs[0].1[0].label.clone().unwrap_or_default();
    let gate = r.gate(job);
    let mut pace = gate.pace();
    let part = crate::flow_out::lock::part_of(&out);
    let _held = mzlab_core::partial::track(&part);
    let name = r.source_name(&job.inputs[0].1[0]);
    // a cut file of centroids is handed on as it is: its read is the one the run has said, under its column
    let built = crate::partial_read::in_job(&name, &r.told, || {
        crate::flow_pace::build_index_with(&source, &label, &part, budget, &mut pace, &gate.stop)
    });
    let built = crate::flow_out::lock::finish_part(&part, &out, built);
    // what the read lost (a vendor file), the counts the index keeps as `source.lost`: the site reads that key of the index it keeps
    let built = built.and_then(|lost| {
        read_as_planned(r, job, &out)?;
        Ok(lost)
    });
    let lost = match built {
        Ok(lost) => lost,
        Err(e) => {
            let _ = std::fs::remove_file(&out);
            return Err(e);
        }
    };
    let a = r.keep(out, DataType::Mzidx)?;
    r.trace(
        &a,
        Lineage {
            name,
            original: r.original_of(&job.inputs[0].1[0]).unwrap_or_default(),
            instance: job.instance.id.clone(),
            item: job.item,
            ..Lineage::default()
        },
    );
    let mut made = Made::new("index", a);
    crate::flow_convert_notes::note_losses(&mut made, &lost);
    Ok(made)
}

/// The choice of the plan (`lock_mass` of a step that reads the files of the makers) for this item.
pub(crate) fn lock_mass_off(r: &FileRunner, job: &Job) -> Result<bool> {
    let Some(text) = job.param("lock_mass").and_then(|v| v.str()) else {
        return Ok(false);
    };
    mzlab_core::lock_mass::off_for(text, &r.source_name(&job.inputs[0].1[0]))
}

/// The corrections of the plan (`functions` of the step) written in the index of this item.
fn read_as_planned(r: &FileRunner, job: &Job, index: &Path) -> Result<()> {
    let text = job.resolved.params.iter().find(|p| p.0 == "functions");
    let list = mzlab_core::functions::parse(text.and_then(|p| p.1.str()).unwrap_or(""))?;
    let want = mzlab_core::functions::for_file(&list, &r.source_name(&job.inputs[0].1[0]));
    if want.is_empty() {
        return Ok(());
    }
    crate::functions_opt::write(index, &want)
}

/// `features.detect`: the features of one indexed file (`.mzfeatf`), named after the file the index was made from.
pub(crate) fn detect_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let input = &job.inputs[0].1[0];
    let path = r.path(input);
    let first = r.first_of_series(input).unwrap_or_else(|| path.clone());
    // Each file takes its own base recipe, as the page does (`detect_file`): on the unit axis the mass defect and the floor come from the file.
    // one open of the index serves the recipe and the detection
    let gate = r.gate(job);
    let source = Source::open(&path)?;
    let mut index = open_gated(&path, &gate)?;
    let base = run::recipe_for_detection(&written(job), &mut index)?;
    // unit resolution: a profile file is centroided first, so its defect and floors come from the centroids (`lrscreen`); the record names the values after
    // that adjustment, the ones the detection used
    let (recipe, estimates) =
        recipe_adjusted(job, base, |r| mzlab_feat::lrscreen::adjusted(&mut index, r))?;
    let name = r.source_name(input);
    // refused with its numbers before it grows past the working memory of this job, as the page refuses it (`estimate::detect_fits`)
    mzlab_ops::run::feat::estimate::detect_fits(
        &mut index,
        &recipe,
        MemBudget::mb(r.budget.job_mb()).cap(),
    )?;
    let original = r.original_of(input).unwrap_or_default();
    let named = run::Source {
        name: &name,
        original: &original,
    };
    let bytes = run::detect(&mut index, named, &recipe)?;
    let out = out_path(r, job, "mzfeatf");
    // The weak candidates are made here, with the other files of the level at the same time, so the alignment and the gap filling do not detect again.
    let weak = run::detect_weak(&mut index, &recipe)?;
    source.check()?;
    crate::flow_out::lock::put(&weak_path(&out), weak)?;
    crate::flow_out::lock::put(&out, bytes)?;
    let a = r.keep(out, DataType::Peaks)?;
    let layers = vec![(job.step.id.to_string(), written(job))];
    r.trace(
        &a,
        Lineage {
            first: Some(first),
            layers,
            index: vec![path],
            ..Lineage::default()
        },
    );
    Ok(Made {
        estimates,
        preset: named_preset(job, recipe.detect.axis.is_da().then_some("lr")),
        ..Made::new("peaks", a)
    })
}

/// The index at `path` as a detection reads it: it reports its progress and stops once the flag of `gate` is up.
fn open_gated(path: &PathBuf, gate: &Gate) -> Result<Index<Gated<File>>> {
    let f = File::open(path).map_err(io)?;
    let size = f.metadata().map_err(io)?.len();
    Index::open(Gated::new(f, gate, size), size)
}

/// The `.mzfeatf` of a series on disk, one file at a time (the slabs of the alignment read them again).
pub(crate) struct Files(pub(crate) Vec<PathBuf>);

impl Stored for Files {
    fn count(&self) -> usize {
        self.0.len()
    }
    fn bytes(&mut self, k: usize) -> Result<Vec<u8>> {
        std::fs::read(&self.0[k]).map_err(io)
    }
    fn part(
        &mut self,
        k: usize,
    ) -> Result<Option<(Box<dyn mzlab_core::idxread::ReadAt + '_>, u64)>> {
        let f = File::open(&self.0[k]).map_err(io)?;
        let size = f.metadata().map_err(io)?.len();
        Ok(Some((Box::new(f), size)))
    }
    fn weak(&mut self, k: usize) -> Result<Option<Vec<u8>>> {
        Ok(std::fs::read(weak_path(&self.0[k])).ok())
    }
}

/// The file beside a `.mzfeatf` that holds the weak candidates of its file (`mzlab_feat::weakfile`).
fn weak_path(peaks: &Path) -> PathBuf {
    let mut p = peaks.as_os_str().to_owned();
    p.push(".weak");
    PathBuf::from(p)
}

/// Aligns the peaks of `lin` with `recipe` under the memory budget of the runner and writes the table of `job`; the table hands on `lin` with the
/// parameters of `job`. `indexes` are those of `lin`, already opened.
fn table(
    r: &FileRunner,
    job: &Job,
    recipe: &Recipe,
    mut lin: Lineage,
    indexes: &Indexes,
) -> Result<Made> {
    let budget = MemBudget::mb(r.budget.job_mb());
    let mut bytes = Vec::new();
    let mut src = Files(lin.peaks.clone());
    let gate = r.gate(job);
    let mut pace = gate.pace();
    run::align_to_par_progress(
        &mut src,
        &budget,
        recipe,
        &|k| indexes.get(k),
        &mut bytes,
        &mut pace,
    )?;
    let out = out_path(r, job, "mzfeat");
    crate::flow_out::lock::put(&out, bytes)?;
    let a = r.keep(out, DataType::Table)?;
    lin.layers.push((job.step.id.to_string(), written(job)));
    r.trace(&a, lin);
    Ok(Made::new("table", a))
}

/// The lineage a step of the alignment runs on: `features.align` reads the peaks it is given, `features.gapfill` the ones that made its table.
fn align_lineage(r: &FileRunner, job: &Job) -> Result<Lineage> {
    let mut lin = Lineage::default();
    if job.step.id == "features.gapfill" {
        let input = job
            .inputs
            .iter()
            .find(|(p, _)| p == "table")
            .and_then(|(_, v)| v.first());
        return input
            .and_then(|a| r.lineage(a))
            .filter(|l| l.first.is_some() && !l.peaks.is_empty())
            .ok_or_else(|| Error::new("err.flow.lineage").with("step", job.step.id));
    }
    for p in job.inputs.iter().flat_map(|(_, v)| v) {
        let l = r
            .lineage(p)
            .ok_or_else(|| Error::new("err.flow.lineage").with("step", job.step.id))?;
        if lin.first.is_none() {
            (lin.first, lin.layers) = (l.first, l.layers);
        }
        lin.index.extend(l.index);
        lin.peaks.push(r.path(p));
    }
    Ok(lin)
}

/// `features.align` (the table of the series without gap filling) and `features.gapfill` (the table of `features.align` with its gaps filled and its drifted
/// rows joined, so the two can differ in rows: the stored table is not filled after the fact, alignment and filling run again on the peaks of that table,
/// which gives the bytes of the page's single call). Each index is opened once: the check of the kind, the recipe, the facts of the files and the filling
/// read copies of it (`flow_indexes`).
pub(crate) fn align_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let lin = align_lineage(r, job)?;
    let mut indexes = Indexes::open(&lin.index)?;
    let first = lin
        .first
        .as_ref()
        .ok_or_else(|| Error::new("err.flow.lineage").with("step", job.step.id))?;
    let mut first = match indexes.position(first) {
        Some(k) => indexes.get(k),
        None => open(first),
    }
    .map_err(|e| e.with("step", job.step.id))?;
    let (recipe, estimates) = align_recipe(job, &lin, &mut first, Some(&indexes))?;
    drop(first);
    // one table holds one polarity and one resolution, as in the browser (`align_series_to`)
    mzlab_feat::nature::one_kind_of(indexes.all(), recipe.detect.polarity)?;
    indexes.keep(flow_indexes::KEEP_BYTES);
    let peaks = lin.peaks.clone();
    let mut made = table(r, job, &recipe, lin, &indexes)?;
    made.estimates = estimates;
    recipe_of::noted(r, &recipe, peaks, made)
}

/// The memory the alignment of `job` asks for under the budget of the runner and the way it takes (`slabs::stima`); none for another step or when the
/// inputs cannot be read yet (the step itself reports why); `known` is the figure the step worked out while it ran, kept as it is. Only the first index of
/// the series is opened, for the recipe.
pub(crate) fn align_mem(r: &FileRunner, job: &Job, known: Option<Mem>) -> Option<Mem> {
    if known.is_some() {
        return known;
    }
    if !matches!(job.step.id, "features.align" | "features.gapfill") {
        return None;
    }
    let lin = align_lineage(r, job).ok()?;
    let mut first = open(lin.first.as_ref()?).ok()?;
    let (recipe, _) = align_recipe(job, &lin, &mut first, None).ok()?;
    mem_of(r, &recipe, lin.peaks)
}

/// The memory the alignment of the `.mzfeatf` files `peaks` asks for under the budget of the runner.
fn mem_of(r: &FileRunner, recipe: &Recipe, peaks: Vec<PathBuf>) -> Option<Mem> {
    let rows = slabs::rows_of(&mut Files(peaks)).ok()?;
    let way = slabs::stima(&rows, recipe, (r.budget.job_mb() * 1048576.0) as usize);
    Some(Mem {
        mb: way.bytes as f64 / 1048576.0,
        via: way.via.name(),
    })
}

/// The file `convert.mzml` writes in the work folder for the input whose file-name root is `root` (`Job::item_root`) of the instance `instance`.
pub(crate) fn convert_file(instance: &str, root: &str) -> String {
    format!("{instance}-{root}.mzML")
}

/// A parameter of the job as a number, `default` when the plan does not carry it.
fn number(job: &Job, name: &str, default: f64) -> f64 {
    job.param(name).and_then(|v| v.f64()).unwrap_or(default)
}

/// `convert.mzml`: one sample of a dataset of the registry (a file, a `.wiff` with its `.wiff.scan`, a `.D`/`.d`/`.raw` folder) written as indexed mzML;
/// the input `NAME@ID` names the sample `ID`, else the first one is written.
pub(crate) fn convert_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let input = &job.inputs[0].1[0];
    let opz = Options {
        livello: number(job, "zlib_level", f64::from(ZLIB_LEVEL)) as u32,
        numpress: job
            .resolved
            .params
            .iter()
            .any(|(k, v)| k == "numpress" && v.bool() == Some(true)),
        dad: job
            .resolved
            .params
            .iter()
            .any(|(k, v)| k == "dad" && v.bool() == Some(true)),
        dad_delay: crate::convert::delay::of_params(&job.resolved.params)?,
        scrub_origin: !job
            .resolved
            .params
            .iter()
            .any(|(k, v)| k == "keep_origin" && v.bool() == Some(true)),
        ..Options::default()
    };
    let out = r.work.join(convert_file(
        &job.instance.id,
        job.item_root.as_deref().unwrap_or("0"),
    ));
    let peaks = match job
        .resolved
        .params
        .iter()
        .find(|p| p.0 == "peaks")
        .and_then(|p| p.1.str())
    {
        Some("profile") => Peaks::Profilo,
        Some("mzlab") => Peaks::Mzlab,
        _ => Peaks::File,
    };
    let spectrum = job
        .resolved
        .params
        .iter()
        .find(|p| p.0 == "spectrum")
        .and_then(|p| p.1.str())
        .and_then(SpectrumType::parse)
        .unwrap_or_default();
    let gate = r.gate(job);
    let (path, label) = (r.path(input), input.label.as_deref());
    let mut pace = gate.pace();
    let (profile, bytes, sha256, lost, flagged, decided) = write_mzml_with(
        &path,
        label,
        &out,
        (peaks, opz, spectrum),
        &mut pace,
        &gate.stop,
    )?;
    crate::flow_set::remember_sha(&out, bytes, &sha256);
    let mut made = Made::new("mzml", r.keep_known(out, DataType::Mzml, bytes, sha256));
    if profile {
        made.warnings.push("warn.flow.profile".into());
    }
    crate::flow_convert_notes::note_losses(&mut made, &lost);
    if peaks == Peaks::Mzlab {
        crate::flow_convert_notes::note_flagged(&mut made, flagged);
    }
    crate::flow_convert_notes::note_spectrum(&mut made, decided);
    Ok(made)
}

#[path = "flow_source_guard.rs"]
mod guard;
pub(crate) use guard::Source;

#[path = "flow_write.rs"]
mod write;
pub(crate) use write::{open_label, write_mzml, write_mzml_with, write_reader};
/// `features.table`: the chain of `mzlab-cli features` on the files of the series, as CSV.
pub(crate) fn table_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let files: Vec<PathBuf> = job
        .inputs
        .iter()
        .flat_map(|(_, v)| v)
        .map(|a| r.path(a))
        .collect();
    let tmp = r.work.join(format!("{}.tmp", job.instance.id));
    std::fs::create_dir_all(&tmp).map_err(io)?;
    let csv = crate::features(&files, &job.resolved.text(), &tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    let out = r.work.join(format!("{}.csv", job.instance.id));
    crate::flow_out::lock::put(&out, csv?)?;
    r.keep(out, DataType::Report)
}

#[cfg(test)]
#[path = "flow_partial_tests.rs"]
mod partial_tests;

#[cfg(test)]
#[path = "flow_partial_idx_tests.rs"]
mod partial_idx_tests;
