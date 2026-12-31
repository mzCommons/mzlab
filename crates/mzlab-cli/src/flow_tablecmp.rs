//! The native executors of `table.compare@1`, `table.kinetic_class@1`, `table.trend@1` (`trend/1`), `table.conditions@1` (`conditions/1`), `table.covariate@1` (`covariate/1`) and `tp.pillars@1` (`mzlab_feat::flow_pillars`, `pillars/1`): every feature of a `.mzfeat` against the reference and blank columns (`mzlab_core::statcmp`), written as `compare/1`.
//! The samples file is optional (it gives roles and times; without it the times come from the file names). The text is the one `table compare` prints and the
//! browser writes (`mzlab_feat::flow_compare`); the class of each feature per condition is `mzlab_feat::flow_kinetic_class` (`kinetic-class/1`). Called by `flow.rs`.

use crate::flow::{read_one, write_made, Exec, FileRunner};
use crate::flow_made::Made;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::Value;
use mzlab_core::step::DataType;
use mzlab_feat::flow_kinetic_class::falls::fall_of;
use mzlab_feat::flow_kinetic_class::{falls_needed, kinetic_class_text_from};
use mzlab_feat::presence_noise::Kind;

/// The steps of this file, chained into the list of `flow.rs`.
pub(crate) const EXECUTORS: &[(&str, Exec)] = &[
    ("table.compare", Exec::File("report", compare_job)),
    ("table.kinetic_class", Exec::Made(kinetic_class_job)),
    ("table.trend", Exec::File("report", trend_job)),
    ("table.conditions", Exec::Made(conditions_job)),
    ("table.covariate", Exec::Made(covariate_job)),
    ("table.removal", Exec::Made(removal_job)),
    ("tp.pillars", Exec::File("report", pillars_job)),
    ("tp.scheme", Exec::Made(crate::flow_network::scheme_job)),
    ("tp.chains", Exec::Made(chains_job)),
];

/// The transformation table whose RT directions the pillars read (the one `tp.link` and `tp.network` use).
const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

/// `tp.pillars`: `pillars/1` of the `.mzfeat` of a `tp.link` (port `tp`) with the optional samples file.
fn pillars_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let tp = read_one(r, job, "tp")?;
    let samples = optional_samples(r, job)?;
    let text = mzlab_feat::flow_pillars::pillars_text(
        &job.resolved.params,
        &tp.0,
        &tp.1,
        samples.as_ref().map(|s| s.1.as_slice()),
        RULES,
    )?;
    write_made(r, job, text, DataType::Report)
}

/// `tp.chains`: the registry of a polymer (`hypotheses`), the `union/1` and the areas of `quant.targets`.
fn chains_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let (hypotheses, union) = (read_one(r, job, "hypotheses")?, read_one(r, job, "union")?);
    let areas = read_one(r, job, "areas")?;
    let made =
        mzlab_feat::tp_chains::chains_of(&job.resolved.params, &hypotheses.1, &union.1, &areas.1)?;
    let keep = |end: &str, text: String| {
        let out = r.work.join(format!("{}.{end}", job.instance.id));
        crate::flow_out::lock::put(&out, text)?;
        r.keep(out, DataType::Report)
    };
    let mut m = Made::new("table", keep("csv", made.csv)?);
    m.extra = Some(("chains", keep("json", made.json)?));
    Ok(m)
}

fn compare_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    run_text(
        r,
        job,
        Kind::Compare,
        mzlab_feat::flow_compare::compare_text,
    )
}

/// The parameters of the step with `row_noise` added when the noise of the time-0 files judges presence (`mzlab_feat::presence_noise`): the `index` port holds their `.mzidx`.
fn noisy_params(
    r: &FileRunner,
    job: &Job,
    kind: Kind,
    table: &(String, Vec<u8>),
    samples: Option<&[u8]>,
) -> Result<Vec<(String, Value)>> {
    let mut params = job.resolved.params.clone();
    let arts = job
        .inputs
        .iter()
        .find(|(n, _)| n == "index")
        .map(|(_, v)| v.as_slice())
        .unwrap_or_default();
    let names: Vec<String> = arts.iter().map(|a| r.source_name(a)).collect();
    let paths = crate::flow::all_inputs(r, job, "index");
    let mut open = |k: usize| -> Result<(Box<dyn ReadAt>, u64)> {
        let f = std::fs::File::open(&paths[k])
            .map_err(|e| Error::new("error.io").with("detail", e.to_string()))?;
        let size = f
            .metadata()
            .map_err(|e| Error::new("error.io").with("detail", e.to_string()))?
            .len();
        Ok((Box::new(f), size))
    };
    if let Some(t) = mzlab_feat::presence_noise::row_noise_text(
        kind, &params, &table.0, &table.1, samples, &names, &mut open,
    )? {
        params.push(("row_noise".into(), mzlab_core::jsonb::text(&t)));
    }
    Ok(params)
}

/// The report and, with `columns` on, the table with the class columns (`features`).
fn kinetic_class_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let table = read_one(r, job, "table")?;
    let samples = optional_samples(r, job)?;
    let sm = samples.as_ref().map(|s| s.1.as_slice());
    let params = noisy_params(r, job, Kind::KineticClass, &table, sm)?;
    // the falls take nearly all the time; the bytes do not depend on the threads, every fit has its own random numbers
    let points = falls_needed(&params, &table.0, &table.1, sm)?;
    let workers = std::thread::available_parallelism().map_or(1, |w| w.get());
    let falls = crate::par::par_map_with(workers, points.len(), |k| fall_of(&points[k]));
    let report = kinetic_class_text_from(&params, &table.0, &table.1, sm, falls.clone())?;
    let mut made = Made::new("report", write_made(r, job, report, DataType::Report)?);
    if !mzlab_feat::flow_kinetic_cols::columns_on(&job.resolved.params)? {
        return Ok(made);
    }
    let bytes = mzlab_feat::flow_kinetic_cols::kinetic_class_table(
        &params,
        &table.0,
        &table.1,
        sm,
        Some(falls),
    )?;
    let out = r.work.join(format!("{}.features.mzfeat", job.instance.id));
    crate::flow_out::lock::put(&out, bytes)?;
    made.extra = Some(("features", r.keep(out, DataType::Table)?));
    Ok(made)
}

/// `table.trend`: `trend/1` of the table with the optional samples file and `annot/1` levels.
fn trend_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let table = read_one(r, job, "table")?;
    let samples = optional_samples(r, job)?;
    let wired = job
        .inputs
        .iter()
        .any(|(p, v)| p == "levels" && !v.is_empty());
    let levels = wired.then(|| read_one(r, job, "levels")).transpose()?;
    let text = mzlab_feat::flow_trend::trend_text(
        &job.resolved.params,
        &table.0,
        &table.1,
        samples.as_ref().map(|s| s.1.as_slice()),
        levels.as_ref().map(|s| s.1.as_slice()),
    )?;
    write_made(r, job, text, DataType::Report)
}

/// `table.conditions`: `conditions/1` of the table with the optional samples file, and the same as a sheet.
fn conditions_job(r: &FileRunner, job: &Job) -> Result<Made> {
    use mzlab_feat::flow_conditions::{conditions_csv, conditions_text};
    let table = read_one(r, job, "table")?;
    let samples = optional_samples(r, job)?;
    let text = conditions_text(
        &job.resolved.params,
        &table.0,
        &table.1,
        samples.as_ref().map(|s| s.1.as_slice()),
    )?;
    let sheet = conditions_csv(&text)?;
    let mut made = Made::new("report", write_made(r, job, text, DataType::Report)?);
    let out = r.work.join(format!("{}.csv", job.instance.id));
    crate::flow_out::lock::put(&out, sheet)?;
    made.extra = Some(("sheet", r.keep(out, DataType::Report)?));
    Ok(made)
}

/// `table.covariate`: `covariate/1` of the table with its samples file, and the points as a sheet.
fn covariate_job(r: &FileRunner, job: &Job) -> Result<Made> {
    use mzlab_feat::flow_covariate::{covariate_csv, covariate_text};
    let (table, samples) = (read_one(r, job, "table")?, read_one(r, job, "samples")?);
    let text = covariate_text(&job.resolved.params, &table.0, &table.1, &samples.1)?;
    let sheet = covariate_csv(&text)?;
    let mut made = Made::new("report", write_made(r, job, text, DataType::Report)?);
    let out = r.work.join(format!("{}.csv", job.instance.id));
    crate::flow_out::lock::put(&out, sheet)?;
    made.extra = Some(("sheet", r.keep(out, DataType::Report)?));
    Ok(made)
}

/// `table.removal`: `removal/1` of the table with its samples file, and the percentages as a sheet.
fn removal_job(r: &FileRunner, job: &Job) -> Result<Made> {
    use mzlab_feat::flow_removal::{removal_csv, removal_text};
    let (table, samples) = (read_one(r, job, "table")?, read_one(r, job, "samples")?);
    let quantity = job.resolved.params.iter().find(|(k, _)| k == "quantity");
    let quantity = quantity.and_then(|(_, v)| v.str()).unwrap_or("area");
    let text = removal_text(&table.0, &table.1, &samples.1, quantity)?;
    let sheet = removal_csv(&text)?;
    let mut made = Made::new("report", write_made(r, job, text, DataType::Report)?);
    let out = r.work.join(format!("{}.csv", job.instance.id));
    crate::flow_out::lock::put(&out, sheet)?;
    made.extra = Some(("sheet", r.keep(out, DataType::Report)?));
    Ok(made)
}

fn optional_samples(r: &FileRunner, job: &Job) -> Result<Option<(String, Vec<u8>)>> {
    let wired = job
        .inputs
        .iter()
        .any(|(p, v)| p == "samples" && !v.is_empty());
    wired.then(|| read_one(r, job, "samples")).transpose()
}

type TextFn =
    fn(&[(String, mzlab_core::json::Value)], &str, &[u8], Option<&[u8]>) -> Result<String>;

fn run_text(r: &FileRunner, job: &Job, kind: Kind, engine: TextFn) -> Result<Artifact> {
    let table = read_one(r, job, "table")?;
    let samples = optional_samples(r, job)?;
    let params = noisy_params(
        r,
        job,
        kind,
        &table,
        samples.as_ref().map(|s| s.1.as_slice()),
    )?;
    let text = engine(
        &params,
        &table.0,
        &table.1,
        samples.as_ref().map(|s| s.1.as_slice()),
    )?;
    write_made(r, job, text, DataType::Report)
}

#[cfg(test)]
#[path = "flow_kinclass_tests.rs"]
mod kinclass_tests;

#[cfg(test)]
#[path = "flow_pillars_tests.rs"]
pub(crate) mod pillars_tests;

#[cfg(test)]
#[path = "flow_trend_tests.rs"]
mod trend_tests;

#[cfg(test)]
#[path = "flow_conditions_tests.rs"]
mod conditions_tests;

#[cfg(test)]
#[path = "flow_fileresp_tests.rs"]
mod fileresp_tests;
