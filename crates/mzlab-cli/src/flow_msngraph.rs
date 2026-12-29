//! The native executor of `spectra.msn_graph@2`: the fragmentation graph `msn-graph/1` of an MSn infusion (mzML or a vendor file such as a Thermo `.raw`),
//! the same bytes as `mzlab-cli msn graph FILE`. The step takes the options of `msngraph::Opzioni` that the command has, plus the name of the molecule
//! looked up in a molecules list the user gives; its output is read by the page and by `msn lib`.

use std::path::Path;

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::molecules::{from_csv, search};
use mzlab_core::msngraph::{with_adduct, Options, RuleParams};
use mzlab_core::step::{DataType, Param, Port, RunsIn, Step};

use crate::flow::{one_input, write_made, FileRunner};

/// `spectra.msn_graph@2`: one graph per infusion file.
pub fn msn_graph_step() -> Step {
    Step {
        ins: vec![
            Port::new("source", DataType::Raw, "Vendor file or mzML of an MSn infusion").accepts(&[DataType::Mzml]),
            Port {
                optional: true,
                ..Port::new("molecules", DataType::Structure, "Molecules list (CSV) for the name of the molecule")
                    .accepts(&[DataType::Table, DataType::Report])
                    .formats(&["csv"])
            },
        ],
        outs: vec![Port::new("graph", DataType::Report, "Fragmentation graph (msn-graph/1)").format("msngrafo")],
        params: params(),
        runs_in: RunsIn {
            wasm: Some("wasip1 (mzlab-cli)"),
            native: true,
            ..RunsIn::default()
        },
        errors: vec!["err.file.numpress"],
        version: 2,
        ..Step::core(
            "spectra.msn_graph",
            "MSn fragmentation graph",
            "Merges the MSn spectra of an infusion into one graph of ions and neutral losses, with the sub-formulas of the fragments when the ion of the root is given. It proposes candidates; it does not identify.",
        )
    }
}

/// The parameters of the step: one per option of the command.
/// The parameters of the bond breaks (`breaks`).
fn cleavage_params() -> Vec<Param> {
    vec![
            Param::boolean("breaks", "Break the bonds of the structure")
                .label("Break the bonds")
                .tip("Add the atom sets of the structure, with bonds cut, that give the m/z of each node.")
                .default_bool(false)
                .doc("Adds the key `breaks`: the sets of atoms of the structure (one or two bonds cut, a few hydrogens moved) that give the m/z of each node, the arcs they explain and the share of each spectrum's intensity explained (needs the structure; window `struct_ppm`)"),
            Param::integer("h_max", "Hydrogens moved")
                .label("Hydrogens moved")
                .tip("Maximum number of hydrogens moved beyond the plain cleavage.")
                .min(0.0)
                .max(4.0)
                .default_num(2.0)
                .doc("Hydrogens moved at most beyond the plain cleavage, for the bond breaks"),
            Param::integer("max_bonds", "Bonds cut")
                .label("Bonds cut")
                .tip("Maximum number of bonds cut for one piece, 1 or 2.")
                .min(1.0)
                .max(2.0)
                .default_num(2.0)
                .doc("Bonds cut at most for one piece, 1 or 2"),
    ]
}

/// The parameters of the root ion and of the sub-formula windows.
fn root_params(d: &Options) -> Vec<Param> {
    vec![
            Param::text("formula", "Ion of the root")
                .label("Root ion")
                .tip("Neutral formula, completed by the adduct, or the ion itself, e.g. C13H25N4O3S+; leave empty for masses only.")
                .default_str("")
                .doc("A neutral formula (C13H24N4O3S) takes `adduct`; an ion (C13H25N4O3S+, C13H24N4O3S+H or \"C13H24N4O3S [M+H]+\") is used as written; empty = masses only, no sub-formulas"),
            Param::text("molecule", "Name of the molecule")
                .label("Molecule")
                .tip("Name, synonym, id or formula to look up in the molecules list.")
                .default_str("")
                .doc("Name, synonym, id or formula looked up in the molecules list of the port `molecules`; it gives the formula (and the SMILES) of the root with `adduct`. `formula` wins when both are given"),
            Param::text("adduct", "Adduct of the root")
                .label("Adduct")
                .tip("Adduct added to a neutral formula, e.g. [M+H]+ or [M-H]-; an ion keeps its own.")
                .default_str("[M+H]+")
                .doc("Adduct written after a neutral `formula` or the formula of `molecule`, e.g. [M+H]+ or [M-H]-; an ion keeps its own; empty = `formula` is the ion as written. One the graph cannot read gives the warning `warn.msngrafo.badFormula`"),
            Param::text("smiles", "Structure (SMILES)")
                .label("Structure (SMILES)")
                .tip("SMILES of the molecule, stored in the graph for the drawings.")
                .default_str("")
                .doc("Written back in the graph; it does not change the numbers"),
            Param::text("molfile", "Structure (molfile)")
                .label("Structure (molfile)")
                .tip("2D structure as a molfile, stored in the graph for the drawings.")
                .default_str("")
                .doc("The 2D structure as a molfile, written back in the graph for the drawings; it does not change the numbers"),
            Param::number("ppm_formula", "Sub-formula window")
                .label("Sub-formula window")
                .tip("Maximum distance in ppm between a fragment m/z and a candidate sub-formula.")
                .min(0.0)
                .default_num(d.ppm_formula)
                .unit("ppm")
                .doc("A sub-formula is a candidate of a fragment within this distance of its m/z"),
            Param::number("low_mz", "Low m/z limit")
                .label("Low m/z limit")
                .tip("Below this m/z the wider low-mass window may apply.")
                .min(0.0)
                .default_num(d.mz_low)
                .unit("m/z")
                .doc("Below this m/z the window may widen to the low-mass window"),
            Param::number("wide_ppm", "Low-mass window")
                .label("Low-mass window")
                .tip("Wider ppm window used below the low m/z limit when enough evidences support the candidate.")
                .min(0.0)
                .default_num(d.ppm_low)
                .unit("ppm")
                .doc("The wider window, for a candidate with enough evidences"),
            Param::integer("min_evidence", "Evidences for the wider window")
                .label("Evidences for the wider window")
                .tip("Number of evidences a candidate needs to use the wider window.")
                .min(0.0)
                .default_num(d.evidence_min as f64),
    ]
}

fn params() -> Vec<Param> {
    let d = Options::default();
    let mut v = root_params(&d);
    v.extend(vec![
            Param::text("activation", "Activation")
                .label("Activation")
                .tip("Keep only spectra of this activation (cid, hcd, ...); empty keeps all.")
                .default_str("")
                .doc("Only the spectra of this activation (cid, hcd, ...); empty = all"),
            Param::boolean("isotopes", "Keep M+1 peaks")
                .label("Keep M+1 peaks")
                .tip("Turn the M+1 peaks of fragments into nodes linked to their monoisotopic peak.")
                .default_bool(d.isotopi)
                .doc("The M+1 peaks of the fragments become nodes with their monoisotopic peak"),
            Param::text("structures", "Node for the structure cleavages")
                .label("Node to cleave")
                .tip("Node (nK) whose m/z is explained by structure cleavages; all for all nodes of level 2 or more.")
                .default_str("")
                .doc("Node nK of the graph: adds the key `structures`, the bonds of the structure whose cleavage gives its m/z (needs the structure); `all` = the key `structures_all` for every node of level 2 or more; empty = none"),
            Param::number("struct_ppm", "Cleavage window")
                .label("Cleavage window")
                .tip("Maximum distance in ppm between a cleaved piece and the m/z of the node.")
                .min(0.0)
                .default_num(crate::msn_graph::PPM_STRUCTURE)
                .unit("ppm")
                .doc("Distance of a cleaved piece from the m/z of the node"),
            Param::boolean("interpret", "Interpret the losses")
                .label("Interpret losses")
                .tip("Add to each arc the neutral loss, its mass error and the activations that saw it.")
                .default_bool(false)
                .doc("Adds the key `interpretation`: for each arc the neutral loss (name, formula, exact mass, ppm, reason, confidence) and the activations that saw it"),
            Param::number("loss_ppm", "Loss window")
                .label("Loss window")
                .tip("Maximum distance in ppm, relative to the precursor m/z, for matching a loss by mass.")
                .min(0.0)
                .default_num(mzlab_core::msngraph::PPM_PERDITA)
                .unit("ppm")
                .doc("Window of the loss match by mass, ppm of the precursor m/z"),
            Param::boolean("loss_groups", "Show the groups behind each loss")
                .label("Groups behind losses")
                .tip("Add, for each loss measured from the root, the functional groups that cited rules link to it and the other ions that point to them.")
                .default_bool(false)
                .doc("Adds the key `loss_groups`: for each arc measured in an MS2 scan of the root (and its MS3 continuation) the competing functional groups and cited rules of its loss, as gas-loss/1, from formulas the loss did not choose, and the other ions of the scan that point to each group; needs an adduct in `formula` or `adduct`"),
            Param::boolean("rules", "Apply the fragmentation rules")
                .label("Apply fragmentation rules")
                .tip("Add the rule that explains each loss, the even-electron check and the trap cut-off.")
                .default_bool(false)
                .doc("Adds the key `rules`: the rules of the table `fragrules/1` that the formulas alone decide (which rule explains the loss of an arc, even-electron check, trap cut-off, composite and stepped losses)"),
            Param::number("cutoff_q", "Trap cut-off q")
                .label("Trap cut-off q")
                .tip("Fragments below q/0.908 of the precursor m/z are treated as not observable.")
                .min(0.0)
                .default_num(RuleParams::default().cutoff_q)
                .doc("Fragments below q/0.908 of the precursor m/z are not observable in a trap CID"),
            Param::number("loss_tol_mda", "Rule tolerance")
                .label("Rule tolerance")
                .tip("Maximum distance in mDa between a loss and the mass of a rule.")
                .min(0.0)
                .default_num(RuleParams::default().toll_mda)
                .unit("mDa")
                .doc("Tolerance of a loss against the mass of a rule"),
            Param::text("pick", "Chosen formulas")
                .label("Chosen formulas")
                .tip("Pairs MZ=ION separated by commas, fixing the formula of the node at that m/z.")
                .default_str("")
                .doc("MZ=ION pairs separated by commas: the formula chosen for the node at that m/z"),
        ]);
    v.extend(cleavage_params());
    v
}

fn text(job: &Job, name: &str) -> Option<String> {
    job.param(name)
        .and_then(|v| v.str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn number(job: &Job, name: &str, fallback: f64) -> f64 {
    job.param(name).and_then(|v| v.f64()).unwrap_or(fallback)
}

/// The molecule `name` of the CSV `list`: the one whose name, synonym or formula is the best match; two best matches are ambiguous and a name the list does
/// not hold is an error. Returns its ion text (`C8H9NO2 [M+H]+`) and SMILES.
fn molecule(
    name: &str,
    adduct: &str,
    list: &str,
    instance: &str,
) -> Result<(String, Option<String>)> {
    let bad = |detail: String| {
        Error::new("err.flow.param.type")
            .with("instance", instance)
            .with("param", "molecule")
            .with("detail", detail)
    };
    let ms = from_csv(list, "imported", None).map_err(|e| {
        bad(format!(
            "molecules list: row {}: {}",
            e[0].line, e[0].detail
        ))
    })?;
    let by_id = ms.iter().position(|m| m.id == name).map(|k| (k, 0.0));
    let hits = by_id.map_or_else(|| search(&ms, name, 8, 5.0), |h| vec![h]);
    let Some(&(k, best)) = hits.first() else {
        return Err(bad(format!("{name} is not in the molecules list")));
    };
    // 0 = the same name or formula; a worse match shared by several molecules is a guess, not a choice
    if best > 0.0 && hits.iter().filter(|h| h.1 == best).count() > 1 {
        return Err(bad(format!(
            "{name} matches several molecules of the list: give the exact name or its id"
        )));
    }
    let m = &ms[k];
    Ok((with_adduct(&m.formula, adduct), m.smiles.clone()))
}

/// The options of the command from the resolved parameters; `molecules` is the text of the list the port gives, if any.
fn options(job: &Job, molecules: Option<&str>) -> Result<Options> {
    let adduct = text(job, "adduct");
    let mut o = Options {
        formula: text(job, "formula")
            .map(|f| with_adduct(&f, adduct.as_deref().unwrap_or("")))
            .filter(|f| !f.is_empty()),
        smiles: text(job, "smiles"),
        molfile: text(job, "molfile"),
        activation: text(job, "activation"),
        ..Options::default()
    };
    if let (Some(name), None) = (text(job, "molecule"), &o.formula) {
        let list = molecules
            .ok_or_else(|| Error::new("err.flow.port.missing").with("port", "molecules"))?;
        let adduct = adduct.unwrap_or_else(|| "[M+H]+".into());
        let (ion, smiles) = molecule(&name, &adduct, list, &job.instance.id)?;
        o.formula = Some(ion);
        o.smiles = o.smiles.or(smiles);
    }
    o.ppm_formula = number(job, "ppm_formula", o.ppm_formula);
    o.mz_low = number(job, "low_mz", o.mz_low);
    o.ppm_low = number(job, "wide_ppm", o.ppm_low);
    o.evidence_min = number(job, "min_evidence", o.evidence_min as f64) as usize;
    o.retain_source = job
        .resolved
        .params
        .iter()
        .any(|(k, v)| k == "loss_groups" && v.bool() == Some(true));
    o.isotopi = job
        .resolved
        .params
        .iter()
        .any(|(k, v)| k == "isotopes" && v.bool() == Some(true));
    if job
        .resolved
        .params
        .iter()
        .any(|(k, v)| k == "rules" && v.bool() == Some(true))
    {
        let d = RuleParams::default();
        o.regole = Some(RuleParams {
            cutoff_q: number(job, "cutoff_q", d.cutoff_q),
            toll_mda: number(job, "loss_tol_mda", d.toll_mda),
        });
    }
    for par in text(job, "pick").iter().flat_map(|s| s.split(',')) {
        let bad = || {
            Error::new("err.flow.param.type")
                .with("instance", &job.instance.id)
                .with("param", "pick")
                .with("detail", par)
        };
        let (m, f) = par.split_once('=').ok_or_else(bad)?;
        o.choices
            .push((m.trim().parse().map_err(|_| bad())?, f.trim().to_string()));
    }
    Ok(o)
}

/// The text of the graph of the dataset at `file`, its index built in `tmp`: what the command prints.
pub fn msn_graph_text(
    job: &Job,
    file: &Path,
    molecules: Option<&str>,
    tmp: &Path,
) -> Result<String> {
    let o = options(job, molecules)?;
    let (g, mut json) = crate::msn_graph::graph(file, &o, tmp)?;
    if job
        .resolved
        .params
        .iter()
        .any(|(k, v)| k == "interpret" && v.bool() == Some(true))
    {
        let ppm = number(job, "loss_ppm", mzlab_core::msngraph::PPM_PERDITA);
        json = mzlab_core::msngraph::with_interpretation(&json, &g, ppm);
    }
    if job
        .resolved
        .params
        .iter()
        .any(|(k, v)| k == "breaks" && v.bool() == Some(true))
    {
        let p = mzlab_feat::chem::breaks::Params {
            ppm: number(job, "struct_ppm", crate::msn_graph::PPM_STRUCTURE),
            h_max: number(job, "h_max", 2.0) as u8,
            max_bonds: number(job, "max_bonds", 2.0) as u8,
        };
        json = mzlab_feat::chem::breaks::breaks_text(&g, &json, o.smiles.as_deref(), p)?;
    }
    if o.retain_source {
        json = mzlab_feat::chem::loss_report::groups_text(&json, &g, &o)?;
    }
    match text(job, "structures") {
        Some(node) => {
            let ppm = number(job, "struct_ppm", crate::msn_graph::PPM_STRUCTURE);
            Ok(crate::msn_graph::structures_text(&g, &json, &o, (&node, ppm))? + "\n")
        }
        None => Ok(json + "\n"),
    }
}

/// The executor of the step: one graph per infusion file.
pub(crate) fn job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let file = one_input(r, job, "source")?;
    let list = match one_input(r, job, "molecules") {
        Ok(p) => Some(std::fs::read_to_string(p).map_err(crate::flow::io)?),
        Err(_) => None,
    };
    let tmp = r.work.join(format!("{}-msn", job.instance.id));
    std::fs::create_dir_all(&tmp).map_err(crate::flow::io)?;
    let text = msn_graph_text(job, &file, list.as_deref(), &tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    write_made(r, job, text?, DataType::Report)
}
