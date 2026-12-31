//! The native executor of `tp.fragscan@1`: the ions of the parent looked for in every MS2 scan of the run, kept or moved by the loss of a product, with the
//! chance level of the same run beside them (`raw ms2 parent`, `mzlab_core::rawms2_parent`). It runs that command, so the document is `raw-ms2/1` and its
//! bytes are the ones of the CLI. Evidence only: it adds no row and no weight to any score.

use std::path::PathBuf;

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::{DataType, Facets, Param, Port, RunsIn, Step};
use mzlab_feat::parent::parent_of;
use mzlab_feat::parent_formula::parent_ion_mz;

use crate::flow::{all_inputs, read_all, read_one, write_made, FileRunner};

/// `tp.fragscan@1`: the scans that hold the ions of the parent, in groups, with the chance control.
pub fn fragscan_step() -> Step {
    Step {
        ins: vec![
            Port::new("source", DataType::Mzml, "Runs with product-ion scans, high resolution").many().requires(Facets {
                resolution: vec!["hr"],
                ..Facets::default()
            }),
            Port::new("parent", DataType::Structure, "Parent compound: formula and adduct"),
            Port {
                optional: true,
                ..Port::new("reference", DataType::Mzml, "Run before the treatment: its scans are taken out")
            },
            Port {
                optional: true,
                ..Port::new("table", DataType::Table, "Table with the infusion of the parent: its MS2 gives the ions when none are written")
            },
        ],
        outs: vec![Port::new("scans", DataType::Report, "Groups of scans with the parent ions and the chance control (raw-ms2/1)")],
        params: vec![
            Param::text("ions", "Parent ions")
                .doc("The m/z of the ions of the parent MS2, separated by commas, three at least; empty: the strongest peaks of the infusion MS2 of the table"),
            Param::number("alpha", "Chance of a scan")
                .min(0.0)
                .max(1.0)
                .default_num(1e-6)
                .doc("A scan counts when the chance that its peaks hold its ions by chance is at most this"),
            Param::number("min_rel", "Smallest peak")
                .min(0.0)
                .max(100.0)
                .default_num(2.0)
                .unit("%")
                .doc("Peaks under this share of the base peak of the scan are not read"),
        ],
        runs_in: RunsIn {
            wasm: Some("raw"),
            native: true,
            ..RunsIn::default()
        },
        ..Step::core(
            "tp.fragscan",
            "Parent ions in all MS2",
            "Looks for the ions of the parent in every product-ion scan of the run, at the same m/z or moved by the same loss, and lists the groups of scans that hold at least three. The same rule with the ions moved by fixed offsets gives the number of groups that chance alone finds in the run. A data-dependent run holds only the precursors it chose.",
        )
    }
}

/// The m/z of the parent ion: its neutral formula with the adduct of the file.
fn parent_mz(bytes: &[u8]) -> Result<f64> {
    let p = parent_of(bytes)?;
    parent_ion_mz(&p.smiles, &p.formula, &p.adduct)
}

/// The ions to look for: the ones the plan writes, else the strongest peaks of the MS2 of the parent in the infusion of the table (`parentmsn/1`).
fn ions_of(r: &FileRunner, job: &Job, mz: f64) -> Result<String> {
    let written = job.param("ions").and_then(|v| v.str()).unwrap_or("").trim();
    if !written.is_empty() {
        return Ok(written.to_string());
    }
    match read_all(r, job, "table")?.first() {
        Some(table) => mzlab_feat::parent_ions::ions_text_of_table(&table.1, mz),
        None => Ok(String::new()),
    }
}

/// `tp.fragscan`: `raw-ms2/1` written next to the other outputs of the run.
pub(crate) fn fragscan_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let parent = read_one(r, job, "parent")?;
    let mz = parent_mz(&parent.1)?;
    let mut args = vec!["parent".to_string()];
    let files: Vec<PathBuf> = all_inputs(r, job, "source");
    args.extend(files.iter().map(|f| f.to_string_lossy().into_owned()));
    let param = |n: &str| job.param(n).and_then(|v| v.f64()).map(|v| v.to_string());
    args.extend([
        "--parent".into(),
        format!("{mz}"),
        "--ions".into(),
        ions_of(r, job, mz)?,
    ]);
    for (flag, name) in [("--alpha", "alpha"), ("--min-rel", "min_rel")] {
        if let Some(v) = param(name) {
            args.extend([flag.to_string(), v]);
        }
    }
    if let Some(reference) = all_inputs(r, job, "reference").first() {
        args.extend([
            "--reference".into(),
            reference.to_string_lossy().into_owned(),
        ]);
    }
    let out = crate::raw_cmd::ms2::ms2_run(args);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.code != 0 {
        // the refusal of the command names the parameter and its value: the plan shows those, and «none» for a value that is empty
        let said = |n: &str| {
            out.error
                .as_ref()
                .filter(|f| f.key == "err.raw.ms2.param")
                .and_then(|f| f.params.iter().find(|(k, _)| k == n))
                .map(|(_, v)| v.clone())
        };
        let value = said("value").unwrap_or_else(|| out.stderr.trim().to_string());
        return Err(Error::new("err.raw.ms2.param")
            .with("name", said("name").unwrap_or_else(|| "tp.fragscan".into()))
            .with(
                "value",
                if value.trim().is_empty() {
                    "none".to_string()
                } else {
                    value
                },
            ));
    }
    write_made(r, job, text, DataType::Report)
}
