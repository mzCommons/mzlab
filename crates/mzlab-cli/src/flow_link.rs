//! The native executor of `tp.link@2`: the chain the page runs for a parent in a series, on files. The hypotheses are searched in the series
//! (`run::hypotheses_stored`), the proofs and the view of the products (`tp/2`) are built on the table (`run::evidence_sources_to`) and each row is
//! interpreted (`interp::run::run_to_with`: modification, linked MS2, comparison with the parent). The `.mzfeat` that comes out holds the blocks
//! `tp/2` and `interp/1` that `tp.network` reads. The table has to be one this plan made: its lineage gives the `.mzfeatf` of the files and the recipe.

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mzlab_core::budget::MemBudget;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::Job;
use mzlab_core::idxread::Index;
use mzlab_core::pace::Pace;
use mzlab_feat::interp::ms2link::LinkParams;
use mzlab_feat::interp::run::run_observed;
use mzlab_feat::interp::Apart;
use mzlab_feat::parent::parent_of;
use mzlab_feat::store::Slice;
use mzlab_feat::tp::TpRoles;
use mzlab_ops::run::feat::link_pace::{self, Part, Told};
use mzlab_ops::run::feat::run_tp::{link_evidence, pairing_of, LinkParent, Series as LinkSeries};

use crate::flow::{all_inputs, read_all, read_one, FileRunner, Lineage, Made};
use crate::flow_base::{rebuild, rebuild_fixed, Files, Indexes};
use mzlab_core::step::DataType;
use mzlab_feat::nature::{of_indexes, open_polarity, polarity_estimate};

const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");
/// The reference ions of the calibration check that gives the mass uncertainty of the parent when the step sets none.
const CONTAMINANTS: &[u8] = include_bytes!("../../../mzlab/web/contaminanti.json");

/// The thresholds of the step over `LinkParams::default()`.
pub fn link_params(job: &Job) -> LinkParams {
    mzlab_ops::run::feat::interp::link_params(&|n| job.param(n).and_then(|v| v.f64()))
}

/// The plan sets the polarity of the link only when the instance writes it; else the detection's polarity decides.
fn given_polarity(job: &Job) -> Option<f64> {
    let given = job.instance.params.iter().any(|(k, _)| k == "polarity");
    job.param("polarity")
        .and_then(|v| v.f64())
        .filter(|_| given)
}

/// What `link` needs of the job, read from the files: every index is opened once, here, for the whole step.
struct Series {
    lineage: Lineage,
    indexes: Indexes,
}

fn series_of(lineage: Lineage, indexes: &[PathBuf]) -> Result<Series> {
    if lineage.peaks.is_empty() || lineage.peaks.len() != indexes.len() {
        return Err(Error::new("err.flow.link.series")
            .with("peaks", lineage.peaks.len())
            .with("index", indexes.len()));
    }
    let indexes = Indexes::open(indexes)?;
    Ok(Series { lineage, indexes })
}

/// The indexes at the positions `at` of the series, each as `Indexes::get` gives it (the infusion files).
fn open_all(ixs: &Indexes, at: &[usize]) -> Result<Vec<Index<File>>> {
    at.iter().map(|&k| ixs.get(k)).collect()
}

/// Seconds of each phase of `link_bytes` on stderr when `MZLAB_PHASES` is set (for profiling real runs).
fn report_phases(hypo: Duration, evidence: Duration, total: Duration) {
    if std::env::var_os("MZLAB_PHASES").is_some() {
        eprintln!(
            "tp.link phases: hypotheses {:.1} s, evidence {:.1} s, interpretation {:.1} s",
            hypo.as_secs_f64(),
            (evidence - hypo).as_secs_f64(),
            (total - evidence).as_secs_f64()
        );
    }
}

/// The `.mzfeat` with `tp/2` and `interp/1` of the table `table` of the series `series` (the files of `lin`), for the parent file `parent` and the
/// `samples/1` `samples`; `hypotheses` is the `hypotheses/3` of `tp.generate`, which has to be the one of this parent. `rules` is the rule file the
/// registry was made with (the `rules` port), else the bundled one.
/// The parent of the link: the file, with the time (`parent_rt`) and the mass calibration uncertainty (`mass_unc`, ppm) the step sets.
fn link_parent<'a>(job: &Job, p: &'a mzlab_feat::parent::Parent) -> LinkParent<'a> {
    let number = |name: &str| job.param(name).and_then(|v| v.f64());
    LinkParent {
        formula: &p.formula,
        smiles: &p.smiles,
        structure: &p.structure,
        rt: number("parent_rt").or(p.rt),
        profile: &p.profile,
        mass_unc: number("mass_unc"),
    }
}

fn link_bytes(
    r: &FileRunner,
    job: &Job,
    series: &Series,
    files: [&[u8]; 4],
    rules: Option<&[u8]>,
) -> Result<(Vec<u8>, Option<String>, Option<String>)> {
    let [table, samples, parent, hypotheses] = files;
    let (lin, ixs) = (&series.lineage, &series.indexes);
    let mut recipe = rebuild_fixed(lin, ixs)?;
    let p = parent_of(parent)?;
    let roles = TpRoles::for_table(&String::from_utf8_lossy(samples), table)?;
    let mut ix = (0..ixs.all().len())
        .map(|k| ixs.get(k))
        .collect::<Result<Vec<_>>>()?;
    let polarity = given_polarity(job);
    let clock = Instant::now();
    let (mut stored, mut again) = (Files(lin.peaks.clone()), Files(lin.peaks.clone()));
    let gate = r.gate(job);
    let mut tell = gate.pace();
    let pace = RefCell::new(Pace::new(&mut tell));
    let part = Cell::new(Part::Rows);
    let said = |p: Part, k: usize| {
        let done = link_pace::at(p, k, ixs.all().len());
        pace.borrow_mut().at(done, link_pace::WHOLE);
    };
    let mut reopen = |k: usize| {
        said(part.get(), k);
        ixs.get(k)
    };
    let hypotheses_at = |k: usize| said(Part::Hypotheses, k);
    let mut stored = Told {
        peaks: &mut stored,
        tell: &hypotheses_at,
    };
    let mut laps = Vec::new();
    let made = link_evidence(
        rules.unwrap_or(RULES),
        &link_parent(job, &p),
        &String::from_utf8_lossy(hypotheses),
        table,
        &roles,
        &mut recipe,
        (polarity, job.param("min_score").and_then(|v| v.f64())),
        LinkSeries {
            indexes: &mut ix,
            peaks: &mut stored,
            peaks_again: &mut again,
            open: &mut reopen,
            lists: CONTAMINANTS,
        },
        &MemBudget::mb(r.budget.job_mb()),
        &mut |_| laps.push(clock.elapsed()),
    )?;
    part.set(Part::Interpretation);
    let mut infusions = open_all(ixs, &made.infusion)?;
    let mut out = Vec::new();
    let mut document = None;
    run_observed(
        &mut Slice(&made.with_tp),
        made.with_tp.len() as u64,
        (&made.parent, &made.registry, made.polarity),
        &link_params(job),
        &mut reopen,
        &mut infusions,
        apart(&made),
        &mut out,
        |input, output| {
            document = places(input, output, &mut ix)?;
            Ok(())
        },
    )?;
    if let [hypo, evidence] = laps[..] {
        report_phases(hypo, evidence, clock.elapsed());
    }
    Ok((out, document, made.choice))
}

/// The files the series pass leaves out: the infusions and the `qc` and `pool` files.
fn apart(made: &mzlab_ops::run::feat::run_tp::LinkRun) -> Apart<'_> {
    Apart {
        infusion: &made.infusion,
        qc: &made.qc,
    }
}

/// The `tp-hypotheses/1` of the interpreted rows: the same input and the same builder as the page.
fn places<R: mzlab_core::idxread::ReadAt>(
    input: &mzlab_feat::interp::Inputs<'_>,
    output: &mzlab_feat::interp::Output,
    indexes: &mut [mzlab_core::idxread::Index<R>],
) -> mzlab_core::error::Result<Option<String>> {
    match mzlab_feat::row::hypotheses::request(input, output, indexes)? {
        Some(text) => mzlab_feat::chem::tp_structures::sidecar(&text),
        None => Ok(None),
    }
}

/// `tp.link`: the `.mzfeat` with `tp/2` and `interp/1` of the series and the `tp-pairing/1` of its samples; no t0 among the samples adds `warn.flow.link.noT0` to the run.
pub(crate) fn link_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let table_in = job
        .inputs
        .iter()
        .find(|(p, _)| p == "table")
        .and_then(|(_, v)| v.first());
    let lineage = table_in
        .and_then(|a| r.lineage(a))
        .filter(|l| !l.peaks.is_empty())
        .ok_or_else(|| Error::new("err.flow.lineage").with("step", job.step.id))?;
    let (table, samples) = (read_one(r, job, "table")?, read_one(r, job, "samples")?);
    let (parent, hypotheses) = (read_one(r, job, "parent")?, read_one(r, job, "hypotheses")?);
    let rules = read_all(r, job, "rules")?;
    let series = series_of(lineage, &all_inputs(r, job, "index"))?;
    let files = [
        &table.1[..],
        &samples.1[..],
        &parent.1[..],
        &hypotheses.1[..],
    ];
    let roles = TpRoles::for_table(&String::from_utf8_lossy(files[1]), files[0])?;
    crate::flow_digl::pairnotes::print(&roles.notes);
    let (bytes, document, choice) = link_bytes(
        r,
        job,
        &series,
        files,
        rules.first().map(|l| l.1.as_slice()),
    )?;
    let out = r.work.join(format!("{}.mzfeat", job.instance.id));
    crate::flow_out::lock::put(&out, bytes)?;
    let path = r.work.join(hypothesis_name(&job.instance.id));
    if let Some(text) = document {
        crate::flow_out::lock::put(&path, text)?;
    } else {
        clear_document(&path).map_err(|e| crate::emit::output_error(&path, e))?;
    }
    let mut made = Made::new("tp", r.keep(out, DataType::Tp)?);
    // the `.mzfeat` cannot carry the notes without changing its bytes: they are a document of their own, the same one the page writes
    let notes = r.work.join(format!("{}.pairing.json", job.instance.id));
    crate::flow_out::lock::put(&notes, pairing_of(&roles.notes, choice.as_deref()))?;
    made.extra = Some(("pairing", r.keep(notes, DataType::Report)?));
    if given_polarity(job).is_none() {
        let detect = rebuild(&series.lineage, &series.indexes)?.detect.polarity;
        let nature = of_indexes(series.indexes.all());
        made.estimates
            .extend(open_polarity(detect, &nature).map(polarity_estimate));
    }
    if no_t0(&roles) {
        made.warnings.push(WARN_NO_T0.into());
    }
    if roles.untimed {
        made.warnings.push(WARN_NO_TIMES.into());
    }
    if let Some(c) = &choice {
        made.warnings
            .extend(choice_warnings(c).into_iter().map(Into::into));
    }
    Ok(made)
}

/// The key the run records when the treated files have no t0 to compare with.
pub(crate) const WARN_NO_T0: &str = "warn.flow.link.noT0";

/// The keys the run records when the parent was one of several comparable rows: the strongest was taken; the second says the products change with another.
pub(crate) const WARN_PARENT_CHOSEN: &str = "warn.flow.link.parentChosen";
pub(crate) const WARN_PARENT_CHOSEN_DIFFERS: &str = "warn.flow.link.parentChosenDiffers";

pub(crate) const WARN_PARENT_RAW: &str = "warn.flow.link.parentRaw";

/// The keys for the `parent_choice` member `choice`: the time read as the one of a file before the alignment (`raw_rt`), then the other candidates.
fn choice_warnings(choice: &str) -> Vec<&'static str> {
    let mut keys = Vec::new();
    if choice.contains("\"raw_rt\":") {
        keys.push(WARN_PARENT_RAW);
    }
    if !choice.contains("\"alternatives\":[]") {
        keys.push(if choice.contains("\"differs\":true") {
            WARN_PARENT_CHOSEN_DIFFERS
        } else {
            WARN_PARENT_CHOSEN
        });
    }
    keys
}

/// The key the run records when no treated file has a time: the products come from gate 1 alone, without kinetics.
pub(crate) const WARN_NO_TIMES: &str = "warn.flow.link.noTimes";

/// Treated files and no t0: the gate of the formation then runs on blank and dark only.
pub(crate) fn no_t0(roles: &TpRoles) -> bool {
    !roles.treated.is_empty() && roles.t0.is_empty()
}

/// The optional hypothesis document is a companion of the link table, not another plan port.
fn hypothesis_name(id: &str) -> String {
    if id == "tpl" {
        "tp-hypotheses.json".to_owned()
    } else {
        format!("{id}.tp-hypotheses.json")
    }
}

/// Only a missing file means absence. Never accept a link or unreadable document as a cache hit.
fn hypotheses_digest(work: &Path, id: &str) -> Option<String> {
    let path = work.join(hypothesis_name(id));
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => crate::flow_hash::file_sha256(&path)
            .ok()
            .map(|(_, sha)| sha),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        _ => None,
    }
}

/// Record the companion only for the link step, identified by its table and pairing ports.
pub(crate) fn record_document(work: &Path, made: &Made, file: &str) -> Option<String> {
    if made.port != "tp" || !matches!(&made.extra, Some(("pairing", _))) {
        return None;
    }
    hypotheses_digest(work, file.strip_suffix(".mzfeat")?)
}

/// A legacy link entry cannot tell whether a missing document was expected.
pub(crate) fn verify_document(work: &Path, job: &Job, expected: Option<&str>) -> Option<()> {
    if job.step.id == "tp.link" && expected? != hypotheses_digest(work, &job.instance.id)? {
        return None;
    }
    Some(())
}

/// A formula-only rerun must not inherit the previous structure's rows. Only retire
/// the native writer's output, refusing unrelated files and symbolic links.
fn clear_document(path: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind, Read};
    let meta = match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    const HEADER: &[u8] = br#"{"schema":"tp-hypotheses/1","rows":{"#;
    let mut prefix = [0; HEADER.len()];
    if meta.is_file() {
        std::fs::File::open(path)?.read_exact(&mut prefix)?;
        if prefix == HEADER {
            return std::fs::remove_file(path);
        }
    }
    Err(Error::new(
        ErrorKind::AlreadyExists,
        "unexpected hypothesis output",
    ))
}
