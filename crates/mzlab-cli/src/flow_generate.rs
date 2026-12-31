//! The native executor of `tp.generate@1`: the registry of the hypotheses (`hypotheses/3`) of a parent, `mzlab_feat::hypo::generate` on the rules of
//! the campaign, the call the page makes for the hypotheses of a series (`run_hypotheses`: no suspect index, no families; the optional `imported` input holds
//! a BioTransformer output or an `imported/1` list, `hypo::biot`).
//! The parent file is a formula, a SMILES (its groups and cleavage products select the rules) or a JSON `{"name","formula","smiles","profile"}`. A bare line is a
//! formula only when it is written as `elements::fmt` writes it. `"profile"` names the set of reactions of the rule file (`metabolism_I_II` for metabolites).

use mzlab_core::error::Result;
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::DataType;
use mzlab_feat::chem::graph::analyse_json;
use mzlab_feat::hypo::{biot, HypoParams};
use mzlab_ops::run::feat::run_tp;

use crate::flow::{all_inputs, read_all, read_one, write_made, FileRunner, Made};
use crate::flow_nature::{estimates, of_files, written, Nature};

const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

/// The parameters of the step over `HypoParams::default()`; `nature` (the series connected to `index`) fills the polarity and the unit resolution the plan leaves out.
pub fn hypo_params(job: &Job, nature: &Nature) -> HypoParams {
    let mut p = run_tp::hypo_params(&|n| job.param(n).cloned());
    if !written(job, "polarity") {
        p.polarity = nature.polarity.unwrap_or(p.polarity);
    }
    if !written(job, "nominal") {
        p.nominal = p.nominal || nature.unit;
    }
    p
}

/// `hypotheses/3` text of the parent file under the parameters of the job.
pub fn generate_text(
    job: &Job,
    parent: &[u8],
    rules: Option<&[u8]>,
    nature: &Nature,
    imported: &[biot::Parsed],
    isotopes: &[&[u8]],
) -> Result<String> {
    let p = run_tp::read_parent(parent)?;
    if let Some(polymer) = &p.polymer {
        let profile = Some(p.profile.as_str()).filter(|x| !x.is_empty());
        let rules = rules.unwrap_or(RULES);
        return run_tp::generate_polymer_text(rules, polymer, profile, &hypo_params(job, nature));
    }
    let structure = if p.smiles.is_empty() {
        String::new()
    } else {
        analyse_json(&p.smiles)?
    };
    let formula = run_tp::parent_formula(&p, &structure)?;
    run_tp::generate_text(
        rules.unwrap_or(RULES),
        &formula,
        &structure,
        Some(p.profile.as_str()).filter(|x| !x.is_empty()),
        &hypo_params(job, nature),
        imported,
        isotopes,
    )
}

pub(crate) fn generate_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let parent = read_one(r, job, "parent")?;
    let nature = of_files(&all_inputs(r, job, "index"));
    // a rule file on the `rules` port replaces the bundled one
    let rules = read_all(r, job, "rules")?;
    // the lists of `imported` (a BioTransformer CSV or `imported/1`), in the order of the plan
    let mut lists = Vec::new();
    for list in read_all(r, job, "imported")? {
        lists.push(biot::read_list(&list.1)?);
    }
    // the optional `isotopes` input: a `raw-isotopes/1` record whose M+2/M is the filter's `m2_ref`
    let iso = read_all(r, job, "isotopes")?;
    let iso: Vec<&[u8]> = iso.iter().map(|l| l.1.as_slice()).collect();
    let text = generate_text(
        job,
        &parent.1,
        rules.first().map(|l| l.1.as_slice()),
        &nature,
        &lists,
        &iso,
    )?;
    Ok(Made {
        estimates: estimates(job, &nature),
        ..Made::new("hypotheses", write_made(r, job, text, DataType::Transform)?)
    })
}

/// `tp.suspects` (listed with `features.union` in `flow_union.rs`): the registry of `tp.generate` written as a feature table (`mzlab_feat::flow_suspects`, the function the `interp` `.wasm` runs).
pub(crate) fn suspects_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let registry = read_one(r, job, "hypotheses")?;
    let table = mzlab_feat::flow_suspects::suspects_table(&job.resolved.params, &registry.1)?;
    let out = r.work.join(format!("{}.mzfeat", job.instance.id));
    crate::flow_out::lock::put(&out, table)?;
    r.keep(out, DataType::Table)
}
