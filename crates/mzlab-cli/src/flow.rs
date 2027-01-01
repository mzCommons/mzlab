//! A workflow file run on real files: the `features.table@1` step (the whole chain of `features` as one step), the registry that holds it, the one table
//! of the steps that run natively (`EXECUTORS`) and the `FileRunner` that gives `mzlab_core::flow::execute` its files and its clock. Used by
//! `mzlab-cli flow run`, the route `flow/run` of the desktop app, `examples/flow.rs` and the tests; native and WASI.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use self::screen_suspects::{regulatory_job, screen_job};
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job, Outcome, Runner};
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

pub use crate::cmd::flow::flow_batch::page as batch_page;
use crate::flow_base::table_job;
use crate::flow_digl::uv::uv_job;
pub(crate) use crate::flow_made::Made;
use crate::flow_msngraph::job as msn_graph_job;
use crate::flow_out::limit::Limit;
pub use crate::flow_out::{probe_plan, run_plan_cached, run_plan_notify};
use crate::flow_read::{load, named, Loaded};
pub use crate::flow_run::{fill_inputs, prov_text, run_plan};
use crate::{flow_cache::Cache, flow_pace::Watch};
use crate::{flow_estimate::estimate_job, flow_formula::formula_job, flow_match::match_job};
use crate::{flow_insilico::insilico_job, flow_level::level_job};
use crate::{flow_reactivity::reactivity_job, flow_stats::stats_job};

#[path = "flow_live.rs"]
pub mod live;
#[path = "flow_plausible.rs"]
mod plausible;
#[path = "flow_rtpredict.rs"]
mod rtpredict;
#[path = "flow_screen_suspects.rs"]
mod screen_suspects;
#[path = "flow_trace.rs"]
mod trace;
pub(crate) use trace::Lineage;

pub(crate) fn io(e: std::io::Error) -> Error {
    Error::io("err.flow.io", e)
}

/// `features.table@1`: the feature chain of `features` (index, detect, align, CSV "full") as one step; a parameter left out keeps the value the engine
/// takes from the profile of the first file.
pub fn table_step() -> Step {
    let number = |name, title| Param::number(name, title).min(0.0);
    Step {
        ins: vec![Port::new("source", DataType::Raw, "Vendor files or mzML, one series").many().accepts(&[DataType::Mzml])],
        outs: vec![Port::new("report", DataType::Report, "Feature table as CSV").format("csv")],
        params: vec![
            Param::choice_num("polarity", "Polarity", &[-1.0, 1.0]),
            Param::choice("mode", "Grouping", &["family", "ion"]),
            number("floor", "Noise floor").unit("counts"),
            number("min_height", "Minimum height").unit("counts"),
            Param::integer("min_points", "Minimum points").min(1.0),
            number("ppm", "m/z tolerance").unit("ppm"),
            number("rt_tol", "RT tolerance").unit("min"),
        ],
        // the module is the WASI build of this crate, not a `.wasm` of the site
        runs_in: RunsIn {
            wasm: Some("wasip1 (mzlab-cli)"),
            native: true,
            ..RunsIn::default()
        },
        errors: vec!["err.file.index", "error.badRecipe", "error.memoryBudget"],
        ..Step::core(
            "features.table",
            "Feature table",
            "Indexes the files, detects the features of each, aligns them and writes the table as CSV: the chain of `mzlab-cli features` as one step.",
        )
    }
}

// The two steps of `docs/agenti/flow-web.md` (qc.run_order, report.methods) live in files of their own, declared here so that lib.rs stays within its limit.
#[path = "flow_export_annot.rs"]
mod flow_export_annot;
#[path = "flow_fbmn.rs"]
mod flow_fbmn;
#[path = "flow_methods.rs"]
mod flow_methods;
#[path = "flow_moiety.rs"]
mod flow_moiety;
#[cfg(test)]
#[path = "flow_moiety_tests.rs"]
mod flow_moiety_tests;
#[cfg(test)]
#[path = "flow_qcreport_tests.rs"]
mod flow_qcreport_tests;
#[path = "flow_runorder.rs"]
mod flow_runorder;
#[path = "flow_semi.rs"]
mod flow_semi;

/// The steps a plan can use here, every family of descriptors: the registry of the flagship chain, `features.table`, Attributio, the whole Tabui
/// family, `spectra.ms2` and `meta.compare`. Whether a step also runs here is `executable`.
pub fn steps() -> Vec<Step> {
    let mut all = mzlab_feat::steps::registry();
    all.push(table_step());
    all.extend(mzlab_feat::steps::attributio());
    all.extend(mzlab_chem::step::tabui());
    all.push(crate::flow_centroid::centroid_step());
    all.extend(crate::flow_digl::cli_steps());
    all.extend([
        crate::flow_quant::quant_step(),
        crate::flow_curve::curve_step(),
        crate::flow_curve::kinetics::kinetics_step(),
        crate::flow_curve::competition::competition_step(),
        crate::flow_massacc::massacc_step(),
        crate::flow_quant_targets::quant_targets_step(),
    ]);
    all.extend([mzlab_feat::steps::run_order(), mzlab_feat::steps::methods()]);
    all.push(mzlab_feat::steps::export_annotations());
    all.push(mzlab_feat::steps::export_fbmn_bundle());
    all.push(mzlab_feat::steps::quant_semi_estimate());
    all.push(mzlab_feat::steps::transitions());
    all.push(mzlab_feat::steps::mrm());
    all.push(mzlab_feat::steps::moiety());
    all
}

/// The runners of `flow run` and of `run_plan_cached`, which keep a cache.
impl FileRunner {
    /// The runner of `flow run`: inputs found by name in `inputs`, one progress line per job for the instances in `order`, the cache of `work` unless `fresh`.
    pub(crate) fn located(
        work: &Path,
        inputs: HashMap<String, PathBuf>,
        order: Vec<String>,
        meter: Option<Meter>,
        fresh: bool,
    ) -> FileRunner {
        FileRunner {
            inputs,
            progress: Some(order),
            cache: Some(crate::flow_cache::Cache::open(work, fresh)),
            ..FileRunner::new(work, work, meter)
        }
    }

    /// The runner of `run_plan_cached`: `new` with the cache of `work` (`Some(fresh)`).
    pub(crate) fn cached(
        dir: &Path,
        work: &Path,
        meter: Option<Meter>,
        fresh: Option<bool>,
    ) -> FileRunner {
        FileRunner {
            cache: fresh.map(|f| Cache::open(work, f)),
            ..FileRunner::new(dir, work, meter)
        }
    }

    /// The runner that calls `done` after each job.
    pub(crate) fn with_done(mut self, done: Option<DoneFn>) -> FileRunner {
        self.done = done;
        self
    }

    /// Writes the index of the cache, when the runner keeps one.
    pub(crate) fn save_cache(&self) -> Result<()> {
        self.cache
            .as_ref()
            .map_or(Ok(()), crate::flow_cache::Cache::save)
    }
}

/// Hooks of the caller to measure the heap (the library has no allocator of its own): reset the peak, read it.
#[derive(Clone, Copy)]
pub struct Meter {
    pub reset: fn(),
    pub peak: fn() -> u64,
}

/// Told after each job of a run: instance id, item of a per-file step, milliseconds, taken from the cache, and the error text when it failed.
pub type DoneFn = Arc<dyn Fn(&str, Option<usize>, f64, bool, Option<String>) + Send + Sync>;

/// Runs the steps of this crate on files: inputs are found by name in `inputs`, else in `dir`; what steps make is written to `work`.
pub struct FileRunner {
    pub(crate) dir: PathBuf,
    pub(crate) work: PathBuf,
    pub(crate) inputs: HashMap<String, PathBuf>,
    /// The column label of each `NAME@ID` input of a file with several samples (`sample_label`), made once at the first use.
    pub(crate) columns: std::sync::OnceLock<HashMap<String, String>>,
    meter: Option<Meter>,
    pub(crate) made: Mutex<HashMap<String, PathBuf>>,
    pub(crate) lineage: Mutex<trace::Traced>,
    /// The instances another step of the plan reads (`read_by`).
    pub(crate) read_on: Mutex<HashSet<String>>,
    /// Instance ids in the order of the run: one line per job on stderr when set.
    pub(crate) progress: Option<Vec<String>>,
    /// Called after each job (the desktop app shows the steps as they finish).
    done: Option<DoneFn>,
    /// The cache of `work` (`flow_cache.rs`); none: every job runs and nothing is kept.
    cache: Option<crate::flow_cache::Cache>,
    /// Only look in the cache: a job whose key is not there fails with `err.flow.probe.miss` instead of running (`flow_probe.rs`).
    pub(crate) probe: bool,
    /// Working memory of the alignment (`--budget-mb`; else the automatic one of this computer, shared by the workers: `flow_out::Budget`).
    pub(crate) budget: crate::flow_out::Budget,
    /// A live run: the cancel flag and the progress of each job it runs (`flow_live.rs`).
    watch: Option<Arc<dyn Watch>>,
    /// `--max-runtime` (`flow_limit.rs`): a job not yet started when the time is up ends with `err.cli.timeout`.
    pub(crate) limit: Option<Limit>,
    /// Who listens to the command (`said.rs`), for the threads its jobs run on.
    ear: Option<crate::said::Heard>,
    /// The caller has said each file read in part (`Style::cut_said`): no job says it again.
    pub(crate) cut_said: bool,
}

impl FileRunner {
    pub fn new(dir: &Path, work: &Path, meter: Option<Meter>) -> FileRunner {
        FileRunner {
            dir: dir.to_path_buf(),
            work: work.to_path_buf(),
            inputs: HashMap::new(),
            columns: std::sync::OnceLock::new(),
            meter,
            made: Mutex::new(HashMap::new()),
            lineage: Mutex::default(),
            read_on: Mutex::default(),
            progress: None,
            done: None,
            cache: None,
            probe: false,
            budget: crate::flow_out::Budget::auto(),
            watch: None,
            limit: None,
            ear: crate::said::ear(),
            cut_said: false,
        }
    }

    /// The runner whose caller has (`told`) or has not said the files read in part.
    pub(crate) fn cut_said(mut self, told: bool) -> FileRunner {
        self.cut_said = told;
        self
    }

    /// The runner with the working memory of the alignment set to `mb` (None: the automatic budget) and the time limit of the run.
    pub(crate) fn armed(mut self, mb: Option<f64>, limit: Option<Limit>) -> FileRunner {
        if let Some(mb) = mb {
            self.budget = crate::flow_out::Budget::given(mb);
        }
        self.limit = limit;
        self
    }

    /// The runner that also takes the results of the run folders `from`.
    pub(crate) fn borrowing(mut self, from: &[PathBuf]) -> FileRunner {
        if let Some(c) = &mut self.cache {
            c.borrow_from(from);
        }
        self
    }

    /// The working memory of one job in bytes, for the steps that check their own estimate (`mzml_estimate`).
    pub(crate) fn cap(&self) -> usize {
        mzlab_core::budget::MemBudget::mb(self.budget.job_mb()).cap()
    }

    pub(crate) fn path(&self, a: &Artifact) -> PathBuf {
        let made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        let label = a.label.clone().unwrap_or_default();
        made.get(&a.sha256)
            .or_else(|| self.inputs.get(&label))
            .cloned()
            .unwrap_or_else(|| self.dir.join(crate::flow_set::dataset_name(&label)))
    }
}

pub(crate) fn one_input(r: &FileRunner, job: &Job, port: &str) -> Result<PathBuf> {
    let a = job
        .inputs
        .iter()
        .find(|(p, _)| p == port)
        .and_then(|(_, v)| v.first());
    a.map(|a| r.path(a))
        .ok_or_else(|| Error::new("err.flow.port.missing").with("port", port))
}

pub(crate) fn read_one(r: &FileRunner, job: &Job, port: &str) -> Result<Loaded> {
    load(one_input(r, job, port)?)
}

pub(crate) fn read_all(r: &FileRunner, job: &Job, port: &str) -> Result<Vec<Loaded>> {
    all_inputs(r, job, port).into_iter().map(load).collect()
}

pub(crate) fn write_made(
    r: &FileRunner,
    job: &Job,
    text: String,
    ty: DataType,
) -> Result<Artifact> {
    let out = r.work.join(format!("{}.json", job.instance.id));
    crate::flow_out::lock::put(&out, text)?;
    r.keep(out, ty)
}

pub(crate) fn all_inputs(r: &FileRunner, job: &Job, port: &str) -> Vec<PathBuf> {
    let list = job
        .inputs
        .iter()
        .filter(|(p, _)| p == port)
        .flat_map(|(_, v)| v);
    list.map(|a| r.path(a)).collect()
}

fn ms2_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let mut files = read_all(r, job, "source")?;
    // a file a step before this one wrote (`cen-NAME.mzML`) keeps the name of its source, which the table of features has too
    let sources = job.inputs.iter().filter(|(p, _)| p == "source");
    for (f, a) in files.iter_mut().zip(sources.flat_map(|(_, v)| v)) {
        f.0 = r.source_name(a);
    }
    let has_table = job.inputs.iter().any(|(p, _)| p == "features");
    let table = if has_table {
        Some(read_one(r, job, "features")?)
    } else {
        None
    };
    let text = crate::flow_ms2::ms2_text(
        job,
        &named(&files),
        table.as_ref().map(|t| t.1.as_slice()),
        r.cap(),
    )?;
    let empty = text.is_empty();
    let out = r.work.join(format!("{}.mgf", job.instance.id));
    crate::flow_out::lock::put(&out, text)?;
    let mut made = Made::new("spectra", r.keep(out, DataType::Spectra)?);
    if empty {
        made.warnings.push(WARN_NO_MS2.into());
    }
    Ok(made)
}

/// The key the run records when no scan became a spectrum: the files have no MS2, or their MS2 names no precursor (MSe).
const WARN_NO_MS2: &str = "warn.flow.ms2.none";

/// How a step runs natively: an executor that makes one file for `port`, or one that says itself what it made.
pub(crate) enum Exec {
    File(&'static str, fn(&FileRunner, &Job) -> Result<Artifact>),
    Made(fn(&FileRunner, &Job) -> Result<Made>),
}

/// The steps that run natively, the one list: `executable` and the runner read it.
const EXECUTORS: &[(&str, Exec)] = &[
    ("import.raw", Exec::Made(crate::flow_import::import_job)),
    ("convert.mzml", Exec::Made(crate::flow_base::convert_job)),
    ("spectra.centroid", Exec::Made(crate::flow_centroid::job)),
    ("index.mzidx", Exec::Made(crate::flow_base::index_job)),
    ("features.detect", Exec::Made(crate::flow_base::detect_job)),
    ("features.align", Exec::Made(crate::flow_base::align_job)),
    ("features.gapfill", Exec::Made(crate::flow_base::align_job)),
    ("features.table", Exec::File("report", table_job)),
    ("features.estimate", Exec::Made(estimate_job)),
    ("table.stats", Exec::Made(stats_job)),
    ("table.pca", Exec::File("report", crate::flow_pca::pca_job)),
    ("spectra.match", Exec::File("hits", match_job)),
    ("spectra.insilico", Exec::File("candidates", insilico_job)),
    ("formula.ms1", Exec::Made(crate::flow_formula::ms1_job)),
    ("formula.ms2", Exec::File("formulas", formula_job)),
    ("spectra.ms2", Exec::Made(ms2_job)),
    (
        "tp.fragscan",
        Exec::File("scans", crate::flow_digl::fragscan::fragscan_job),
    ),
    ("spectra.msn_graph", Exec::File("graph", msn_graph_job)),
    ("tp.dig_lr", Exec::File("dig", crate::flow_digl::dig_job)),
    ("chrom.uv_peaks", Exec::File("peaks", uv_job)),
    ("annot.level", Exec::File("annot", level_job)),
    ("screen.suspects", Exec::File("screen", screen_job)),
    ("annot.regulatory", Exec::File("annot", regulatory_job)),
    (
        "tp.network",
        Exec::File("network", crate::flow_network::network_job),
    ),
    ("tp.link", Exec::Made(crate::flow_link::link_job)),
    ("table.filter", Exec::Made(crate::flow_table::filter_job)),
    (
        "tp.generate",
        Exec::Made(crate::flow_generate::generate_job),
    ),
    (
        "tp.filter",
        Exec::File("table", crate::flow_refilter::refilter_job),
    ),
    (
        "tp.position",
        Exec::File("sites", crate::flow_position::position_job),
    ),
    (
        "structure.render",
        Exec::File("drawing", crate::flow_render::render_job),
    ),
    (
        "structure.reactivity",
        Exec::File("reactivity", reactivity_job),
    ),
    (
        "meta.compare",
        Exec::File("comparison", crate::flow_compare::compare_job),
    ),
    ("quant.calibrate", Exec::Made(crate::flow_quant::quant_job)),
    ("quant.curve", Exec::Made(crate::flow_curve::curve_job)),
    (
        "export.inclusion",
        Exec::File("report", crate::flow_inclusion::inclusion_job),
    ),
    (
        "export.table_csv",
        Exec::File("report", crate::flow_export::csv_job),
    ),
    (
        "export.mztab",
        Exec::File("report", crate::flow_export::mztab_job),
    ),
];

/// `EXECUTORS` and the steps that keep their own list (`flow_msnlib::EXECUTORS`, `flow_tablematch::EXECUTORS`, `flow_chimeric::EXECUTORS`, so that this file stays short).
fn all_executors() -> impl Iterator<Item = &'static (&'static str, Exec)> {
    EXECUTORS
        .iter()
        .chain(crate::flow_msnlib::EXECUTORS)
        .chain(crate::flow_refilter::review::EXECUTORS)
        .chain(crate::flow_msnfigure::EXECUTORS)
        .chain(crate::flow_tablematch::EXECUTORS)
        .chain(crate::flow_chimeric::EXECUTORS)
        .chain(crate::flow_lookup::EXECUTORS)
        .chain(crate::flow_tablecmp::EXECUTORS)
        .chain(rtpredict::EXECUTORS)
        .chain(plausible::EXECUTORS)
        .chain(crate::flow_massacc::EXECUTORS)
        .chain(crate::flow_quant_targets::EXECUTORS)
        .chain(flow_runorder::EXECUTORS)
        .chain(flow_moiety::EXECUTORS)
        .chain(flow_methods::EXECUTORS)
        .chain(flow_export_annot::EXECUTORS)
        .chain(flow_fbmn::EXECUTORS)
        .chain(flow_semi::EXECUTORS)
        .chain(crate::flow_transitions::EXECUTORS)
        .chain(crate::flow_mrm::EXECUTORS)
        .chain(crate::flow_drift::EXECUTORS)
        .chain(crate::flow_group::EXECUTORS)
        .chain(crate::flow_kmd::EXECUTORS)
        .chain(crate::flow_background::EXECUTORS)
        .chain(crate::flow_companions::EXECUTORS)
        .chain(crate::flow_union::EXECUTORS)
        .chain(crate::flow_curve::kinetics::EXECUTORS)
        .chain(crate::flow_curve::competition::EXECUTORS)
}

/// Does the native runner execute the step `id`?
pub fn executable(id: &str) -> bool {
    all_executors().any(|(k, _)| *k == id)
}

fn dispatch(r: &FileRunner, job: &Job) -> Result<Made> {
    let views = crate::flow_export::view::resolve(r, job)?;
    let job = views.as_ref().unwrap_or(job);
    let exec = all_executors().find(|(k, _)| *k == job.step.id);
    let off = crate::flow_base::lock_mass_off(r, job)?.then(Arc::default);
    crate::lock_mass_opt::with(off, || match exec.map(|e| &e.1) {
        Some(Exec::File(port, f)) => Ok(Made::new(port, f(r, job)?)),
        Some(Exec::Made(f)) => f(r, job),
        None => Err(Error::new("err.flow.unknownStep").with("step", job.step.id)),
    })
}

impl Runner for FileRunner {
    fn run(&self, job: &Job) -> Result<Outcome> {
        crate::said::set(self.ear.clone());
        if let Some(m) = self.meter {
            (m.reset)();
        }
        let start = Instant::now();
        let key = self.cache.as_ref().map(|_| Cache::key(self, job));
        let hit = self
            .cache
            .as_ref()
            .zip(key.as_deref())
            .and_then(|(c, k)| c.take(self, job, k));
        let cached = hit.is_some();
        let made = hit.map_or_else(
            || {
                if self.probe {
                    Err(Error::new("err.flow.probe.miss"))
                } else if let Some(e) = self.limit.as_ref().and_then(|l| l.expired()) {
                    Err(e)
                } else {
                    dispatch(self, job)
                }
            },
            Ok,
        );
        let made = made.map_err(|e| self.cancelled_or(job, e));
        if let (Ok(m), Some(c), Some(k), false) = (&made, &self.cache, key, cached) {
            c.put(k, m, self.lineage(&m.artifact));
        }
        let ms = start.elapsed().as_secs_f64() * 1e3;
        if let Some(order) = &self.progress {
            let file = made.as_ref().ok().map(|m| self.path(&m.artifact));
            let of = (order.as_slice(), file.as_deref());
            let line = crate::flow_run::progress_line(of, job, ms, cached, made.as_ref());
            eprintln!("{line}");
        }
        if let Some(done) = &self.done {
            done(
                &job.instance.id,
                job.item,
                ms,
                cached,
                made.as_ref().err().map(|e| e.to_string()),
            );
        }
        let mut made = made?;
        let mut outputs = vec![(made.port.to_string(), made.artifact)];
        outputs.extend(made.extra.take().map(|(p, a)| (p.to_string(), a)));
        outputs.extend(made.more.drain(..).map(|(p, a)| (p.to_string(), a)));
        Ok(Outcome {
            outputs,
            estimates: made.estimates,
            ms,
            heap_peak_bytes: self.meter.map(|m| (m.peak)()),
            mem: crate::flow_base::align_mem(self, job, made.mem.take()),
            warnings: made.warnings,
            preset: made.preset.map(str::to_string),
            file: made.file,
            cached,
        })
    }
}
