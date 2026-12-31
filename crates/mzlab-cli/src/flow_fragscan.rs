//! The native executor of `tp.fragscan@1`: the ions of the parent looked for in every MS2 scan of the run, kept or moved by the loss of a product, with the
//! chance level of the same run beside them (`raw ms2 parent`, `mzlab_core::rawms2_parent`). It runs that command, so the document is `raw-ms2/1` and its
//! bytes are the ones of the CLI. Evidence only: it adds no row and no weight to any score.

use std::path::PathBuf;

use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::{DataType, Facets, Param, Port, RunsIn, Step};
use mzlab_feat::parent::parent_of;
use mzlab_feat::parent_formula::smiles_charge;

use crate::flow::{all_inputs, read_one, write_made, FileRunner};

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
        ],
        outs: vec![Port::new("scans", DataType::Report, "Groups of scans with the parent ions and the chance control (raw-ms2/1)")],
        params: vec![
            Param::text("ions", "Parent ions")
                .doc("The m/z of the ions of the parent MS2, separated by commas, three at least"),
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
    // an ion of more than one charge has no m/z here: with the adduct kept it would read as a singly charged one
    let charge = smiles_charge(&p.smiles);
    if charge.abs() > 1 {
        return Err(Error::new("error.hypo.charge").with("charge", format!("{charge:+}")));
    }
    let f = elements::parse_formula(&p.formula)?;
    elements::ion_mz(elements::mass(&f), &p.adduct)
        .ok_or_else(|| Error::new("err.adduct.unknown").with("adduct", p.adduct))
}

/// `tp.fragscan`: `raw-ms2/1` written next to the other outputs of the run.
pub(crate) fn fragscan_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let parent = read_one(r, job, "parent")?;
    let mut args = vec!["parent".to_string()];
    let files: Vec<PathBuf> = all_inputs(r, job, "source");
    args.extend(files.iter().map(|f| f.to_string_lossy().into_owned()));
    let param = |n: &str| job.param(n).and_then(|v| v.f64()).map(|v| v.to_string());
    args.extend([
        "--parent".into(),
        format!("{}", (parent_mz(&parent.1)? * 1e6).round() / 1e6),
        "--ions".into(),
        job.param("ions")
            .and_then(|v| v.str())
            .unwrap_or("")
            .to_string(),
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
        // the command's own error document (`error/1`) is the detail; the key is the one of a refused ask
        return Err(Error::new("err.raw.ms2.param")
            .with("name", "tp.fragscan")
            .with("value", text));
    }
    write_made(r, job, text, DataType::Report)
}
