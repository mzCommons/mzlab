//! The native executor of `tp.dig_lr@1`: the low-resolution Dig of mzFinder (`legacy::lr::dig`: calibration on the parent, candidates of the rules of
//! `regole_tp_3.json`, criteria, score and labels) on a unit-resolution series made by this plan. Its output is the JSON `api.run` of the page.

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::Job;
use mzlab_core::json::Out;
use mzlab_core::step::{DataType, Facets, Param, Port, RunsIn, Step};
use mzlab_feat::legacy::lr::{self, plan::Settings, summary::summary};
use mzlab_ops::run::feat::run_tp;

use crate::flow::{all_inputs, read_one, write_made, FileRunner};
use crate::flow_base::{rebuild_fixed, Files, Indexes};
use mzlab_core::flow::Artifact;
use mzlab_feat::parent::parent_of;

// `lib.rs` is at its line limit, so the module of `chrom.uv_peaks` hangs here, where the steps of the crate are listed.
#[path = "flow_fragscan.rs"]
pub(crate) mod fragscan;
#[cfg(test)]
#[path = "flow_fragscan_tests.rs"]
mod fragscan_tests;
#[path = "flow_pairnotes.rs"]
pub(crate) mod pairnotes;
#[path = "flow_uv.rs"]
pub(crate) mod uv;

const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

/// The steps of this crate besides `features.table`, in the order of the registry.
pub fn cli_steps() -> Vec<Step> {
    vec![
        crate::flow_ms2::ms2_step(),
        fragscan::fragscan_step(),
        crate::flow_msngraph::msn_graph_step(),
        crate::flow_msnlib::library_step(),
        crate::flow_msnlib::table_step(),
        crate::flow_msnfigure::figure_step(),
        crate::flow_compare::compare_step(),
        mzlab_feat::steps::table_match(),
        crate::flow_lookup::lookup_step(),
        dig_lr_step(),
        uv::uv_step(),
    ]
}

/// `tp.dig_lr@1`: the candidates of the transformation products of a parent in a unit-resolution series.
pub fn dig_lr_step() -> Step {
    let d = Settings::default();
    let lr = Facets {
        resolution: vec!["lr"],
        ..Facets::default()
    };
    Step {
        ins: vec![
            Port::new("table", DataType::Table, "Aligned feature table of the series, made by this plan").requires(lr.clone()).lineage(),
            Port::new("samples", DataType::Samples, "Roles and times of the files"),
            Port::new("parent", DataType::Structure, "Parent compound: formula or SMILES"),
            Port::new("index", DataType::Mzidx, "Scan index of each file of the series, in the order of the table").many().requires(lr),
        ],
        outs: vec![Port::new("dig", DataType::Report, "Candidates with criteria, score and label (the JSON of the Dig)")],
        params: vec![
            Param::number("tol_da", "m/z tolerance").min(0.0).default_num(d.tol_da).unit("Da"),
            Param::number("rt_tol_min", "RT tolerance").min(0.0).default_num(d.rt_tol_min).unit("min"),
            Param::number("max_steps", "Steps of the rules").min(1.0).default_num(d.max_steps),
            Param::number("rt_min", "End of the dead volume").min(0.0).default_num(d.rt_min).unit("min"),
            Param::boolean("discover", "Look for unexpected ions").default_bool(d.discover),
            Param::integer("max_unexpected", "Unexpected ions kept").min(0.0).default_num(d.max_unexpected as f64),
            Param::boolean("auto_offset", "Calibrate on the parent").default_bool(d.auto_offset),
            Param::integer("min_files", "Min. samples").min(0.0).default_num(d.min_files as f64),
            Param::number("frag_min_rel", "Fragments from").min(0.0).max(100.0).default_num(d.frag_min_rel).unit("%"),
            Param::number("min_snr", "Min. S/N of a peak").min(0.0).default_num(d.min_snr),
            Param::number("max_fwhm_s", "Max. FWHM of a peak").min(0.0).default_num(d.max_fwhm_s).unit("s"),
            Param::integer("min_points", "Min. scans of a peak").min(1.0).default_num(d.min_points as f64),
            Param::integer("min_half", "Min. scans over half height").min(0.0).default_num(0.0).advanced()
                .doc("Shape gate, 0 = off: a peak with fewer scans at or over half its height is rejected (forced, shape_checks)"),
            Param::number("max_fwhm", "Max. width (FWHM)").min(0.0).default_num(0.0).unit("s").advanced().doc("Shape gate, 0 = off"),
            Param::number("max_asym", "Max. asymmetry").min(0.0).default_num(0.0).advanced().doc("Shape gate at 10 % height: 0 = off or at least 1"),
            Param::number("dead_factor", "Dead-volume factor").min(0.0).default_num(d.dead_factor),
            Param::boolean("parent_decay", "Parent must fall over time").default_bool(d.parent_decay),
            Param::number("merge_da", "Merge split rows within").min(0.0).default_num(d.merge_da).unit("Da"),
            Param::number("merge_rt_min", "Merge split rows within RT").min(0.0).default_num(d.merge_rt_min).unit("min"),
            Param::number("one_ion", "Cps of one ion (noise floor)").min(0.0).unit("cps").doc("R1, evidence only: empty = auto (the quantum of each XIC), 0 = off"),
            Param::boolean("na_state", "NA apart from absent").default_bool(d.na_state).doc("points[].state says na for a cell the file did not measure; off: absent"),
            Param::number("noise_sd_weight", "SD weight of the noise floor").min(0.0).default_num(d.noise_sd_weight),
        ],
        runs_in: RunsIn {
            wasm: Some("wasip1 (mzlab-cli)"),
            native: true,
            ..RunsIn::default()
        },
        errors: vec!["err.flow.lineage", "err.flow.link.series"],
        ..Step::core(
            "tp.dig_lr",
            "Dig unit-resolution series",
            "Scores the products a parent can form in a series at unit resolution: peaks checked on their XIC, persistence, growth, blanks, chance. It proposes candidates; it does not identify.",
        )
    }
}

/// The settings the page sends: only the keys the plan wrote, so the rest keeps the defaults of the module.
fn settings_json(job: &Job) -> String {
    let mut o = Out::default();
    o.raw("{");
    for (i, (k, v)) in job.resolved.params.iter().enumerate() {
        o.raw(if i == 0 { "" } else { "," }).str(k).raw(":");
        match (v.f64(), v.bool()) {
            (Some(x), _) => o.num(x),
            (_, Some(b)) => o.raw(if b { "true" } else { "false" }),
            _ => o.str("null"),
        };
    }
    o.raw("}");
    o.0
}

pub(crate) fn dig_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    // a shape gate out of range is refused before a file is read (exit 2, the key of `peak auto-lr`)
    if let Err((name, value)) = lr::plan::gates(&settings_json(job)) {
        return Err(Error::new("err.peak.shapeGate")
            .with("name", name)
            .with("value", value));
    }
    let table_in = job
        .inputs
        .iter()
        .find(|(p, _)| p == "table")
        .and_then(|(_, v)| v.first());
    let lin = table_in
        .and_then(|a| r.lineage(a))
        .filter(|l| !l.peaks.is_empty())
        .ok_or_else(|| Error::new("err.flow.lineage").with("step", job.step.id))?;
    let indexes = all_inputs(r, job, "index");
    if lin.peaks.len() != indexes.len() {
        return Err(Error::new("err.flow.link.series")
            .with("peaks", lin.peaks.len())
            .with("index", indexes.len()));
    }
    let names: Vec<String> = job
        .inputs
        .iter()
        .filter(|(p, _)| p == "index")
        .flat_map(|(_, v)| v)
        .map(|a| r.source_name(a))
        .collect();
    let (table, samples, parent) = (
        read_one(r, job, "table")?,
        read_one(r, job, "samples")?,
        read_one(r, job, "parent")?,
    );
    let p = parent_of(&parent.1)?;
    let ixs = Indexes::open(&indexes)?;
    let mut recipe = rebuild_fixed(&lin, &ixs)?;
    let mut ix = (0..indexes.len())
        .map(|k| ixs.get(k))
        .collect::<Result<Vec<_>>>()?;
    let inputs = run_tp::dig::dig_inputs(
        RULES,
        &run_tp::LinkParent {
            formula: &p.formula,
            smiles: &p.smiles,
            structure: &p.structure,
            rt: None,
            profile: &p.profile,
            mass_unc: None,
        },
        &p.adduct,
        &names,
        &String::from_utf8_lossy(&samples.1),
        &mut recipe,
        &mut ix,
        &mut Files(lin.peaks.clone()),
    )?;
    pairnotes::print(&inputs.notes);
    let d = lr::dig(
        &inputs.files,
        &inputs.who,
        &settings_json(job),
        &table.1,
        &inputs.registry,
        &mut |k| ixs.get(k).map_err(|e| e.key.to_string()),
    )
    .map_err(|e| Error::new("err.flow.dig").with("detail", e))?;
    let out = summary(&d, "{}");
    notes(&out);
    write_made(r, job, out + "\n", DataType::Report)
}

/// The log of the one-ion noise floor (`noise_floor.log` of the Dig, R1) on stderr as `note:` lines: the automatic choice, then each row that
/// warns or fails; the data stay on stdout or in the artifact.
fn notes(dig: &str) {
    let Ok(v) = mzlab_core::json::parse(dig.as_bytes()) else {
        return;
    };
    let Some(log) = v.get("noise_floor").and_then(|n| n.get("log")) else {
        return;
    };
    for l in log.arr().iter().filter_map(|x| x.str()) {
        crate::said::say(&format!("note: {l}"));
    }
}
