//! `mzlab-cli msn graph FILE --formula ION [...]`: the fragmentation graph `msn-graph/1` of an MSn infusion, from the engine of the app.
//! With `--summary` it prints only numbers (`msn-summary/1`, a few hundred bytes instead of the whole graph); with `--truth FILE` also how many paths
//! of a truth file (`{nodes: [{path: [nominal m/z...], formula}]}`) the graph finds and with which sub-formulas, so a check on private data leaves no data behind.

use std::path::{Path, PathBuf};

use crate::Outcome;

use mzlab_core::budget::{sha256_hex_read, MemBudget};
use mzlab_core::elements::{fmt, parse_formula};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out};
use mzlab_core::msngraph::{
    esporta, graph_json, with_interpretation, Format, Graph, Options, RuleParams, PPM_PERDITA,
};
use mzlab_core::msntree_build::Grouping;
use mzlab_core::mzmlwrite::Options as MzmlOpzioni;
use mzlab_core::readers_mzml::Peaks;

pub const HELP: &str = "mzlab-cli msn graph: the fragmentation graph (msn-graph/1) of an MSn infusion (mzML or a vendor file such as a Thermo .raw).

usage: mzlab-cli msn graph FILE.mzML [--formula ION] [options] [--out PATH]
       mzlab-cli msn graph FILE.mzML [--formula ION] --summary [--truth TRUTH.json]
       mzlab-cli msn compare A.json B.json [--out PATH]
       mzlab-cli msn complete IN.json [--out PATH]
       mzlab-cli msn figure IN.json [--figure svg,html,png] [--view tree|radial] [--out STEM]

  --formula ION        the ion of the root: C13H25N4O3S+, C13H24N4O3S+H or \"C13H24N4O3S [M+H]+\"; without it, masses only
  --smiles TEXT        written back in the JSON; with --structures, the structure that is cleaved
  --molfile FILE       the 2D structure of the molecule (a molfile), written back in the JSON for the drawings of the root and of the fragments
  --structures NODE    add to the JSON the key `structures`: the bonds of --smiles whose cleavage gives the m/z of the node nK of the graph (candidates, with the
                       ppm and the peaks of its spectrum that the same piece explains); `all` = the key `structures_all`, those of every node of level 2
                       or more that has a cleavage
  --interpret          add to the JSON the key `interpretation`: for each arc the neutral loss (name, formula, exact mass, ppm, reason, confidence) and the
                       activations that observed it (param interpret)
  --loss-ppm N         window of the loss match by mass, ppm of the precursor m/z (10) (param loss_ppm)
  --rules              add to the JSON the key `rules`: the fragmentation rules of the table `fragrules/1` that the formulas alone decide (which rule explains the loss
                       of an arc, even-electron check, trap cut-off, composite and stepped losses) and the evidence `regola` of the candidates (param rules)
  --cutoff-q N         q of the trap cut-off, fragments below q/0.908 of the precursor m/z are not observable in a trap CID (0.25) (param cutoff_q)
  --loss-tol-mda N     tolerance of a loss against a rule, mDa (3) (param loss_tol_mda)
  --breaks             add to the JSON the key `breaks`: the sets of atoms of --smiles (one or two bonds cut, a few hydrogens moved) that give the m/z of each
                       node, the arcs they explain and the share of each spectrum's intensity explained (hypotheses, never an assignment) (param breaks)
  --h-max N            hydrogens moved at most beyond the plain cleavage, for --breaks (2) (param h_max)
  --max-bonds N        bonds cut at most, 1 or 2, for --breaks (2) (param max_bonds)
  --struct-ppm N       window of those cleavages and of --breaks, ppm (10) (param struct_ppm)
  --ppm-formula N      window of the sub-formulas, ppm (10) (param ppm_formula)
  --low-mz N           below this m/z the window may widen (150) (param low_mz)
  --wide-ppm N         the wider window, ppm (20), for a candidate with --min-evidence evidences (1) (params wide_ppm, min_evidence)
  --activation A       only the spectra of this activation (cid, hcd, ...) (param activation)
  --isotopes           keep the M+1 peaks as nodes (param isotopes)
  --pick MZ=ION        the formula chosen for the node at MZ (repeatable) (param pick)
  --truth FILE         with --summary: paths and formulas expected ({nodes: [{path, formula}]}), counted in the summary
  --summary            msn-summary/1, only numbers (nodes, arcs, per level, discarded, warnings), instead of the graph
  --export FORMAT      the spectra of the tree as csv, mgf or msp text instead of the graph
  --clean              with --export: only the peaks a node of the graph explains
  --node ID            with --export: nK = the spectra of which node nK of the graph is the precursor; msn:<id> or <id> = those of that node of
                       the tree; all = all
  --figure LIST        with --out: also write the figures of the graph next to it (g.json → g.svg, g.html, g.png): svg, html (one file, no external
                       resource, two views, data table) and png (only in a build with the cargo feature `png`)
  --view V             the view the figures open on: tree (default) or radial
  --budget-mb N        memory the spectra of one consensus may take, MB (default: the budget of this machine); over it the calm error.memoryBudget
  --out PATH           write there instead of the standard output

  figure               the figures of a graph already made (after `complete` if it has no `view`): STEM.svg and STEM.html, STEM.png with --figure
  complete             adds the key `view` (levels, best path, tree and radial layout) to an msn-graph/1 that has not got it, with the bytes the engine writes
  compare              validates a tree measured twice: two msn-graph/1 files in, a JSON (msn-compare/1) out with the numbers of the five criteria
                       (isolated nodes, arcs of rel >= 10 %, formulas, MS2 entropy >= 0.8 per energy, m/z shift <= 3 ppm) and `validated`";

/// Default window of the cleavages of `--structures`, ppm.
pub const PPM_STRUCTURE: f64 = 10.0;

use mzlab_feat::chem::breaks::Params;

/// The flags of the bond breaks and the window shared with `--structures`.
struct Rot {
    on: bool,
    p: Params,
}

impl Default for Rot {
    fn default() -> Self {
        Rot {
            on: false,
            p: Params {
                ppm: PPM_STRUCTURE,
                ..Params::default()
            },
        }
    }
}

impl Rot {
    /// Takes the flag `x` if it is one of `--breaks`, `--h-max`, `--max-bonds`, `--struct-ppm`.
    fn flag(
        &mut self,
        x: &str,
        a: &mut impl Iterator<Item = String>,
    ) -> std::result::Result<bool, String> {
        match x {
            "--breaks" => self.on = true,
            "--h-max" => self.p.h_max = number(a.next(), x)?.clamp(0.0, 4.0) as u8,
            "--max-bonds" => self.p.max_bonds = number(a.next(), x)?.clamp(1.0, 2.0) as u8,
            "--struct-ppm" => self.p.ppm = number(a.next(), x)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

pub struct Args {
    pub(crate) file: PathBuf,
    pub(crate) o: Options,
    truth: Option<PathBuf>,
    summary: bool,
    export: Option<(Format, bool, Option<String>)>,
    structures: Option<(String, f64)>,
    interpret: Option<f64>,
    cleavages: Option<Params>,
    figure: Vec<crate::msn_outputs::Format>,
    view: mzlab_feat::msnfigure::View,
    pub out: Option<PathBuf>,
}

/// The number after the option `k`. Every one of them is a window, a mass or a count: `nan`, `inf` or a negative value would match nothing and give an empty
/// graph that looks like an answer.
fn number(v: Option<String>, k: &str) -> std::result::Result<f64, String> {
    v.and_then(|x| x.parse().ok())
        .filter(|x: &f64| x.is_finite() && *x >= 0.0)
        .ok_or(format!("{k} needs a number from 0 up"))
}

/// The word after the option `k`: an option without its value is an error, never an option that was not given.
pub(crate) fn value(v: Option<String>, k: &str) -> std::result::Result<String, String> {
    v.filter(|x| !x.starts_with("--"))
        .ok_or(format!("{k} needs a value"))
}

/// The text of the file named after `--molfile`.
fn molfile(p: Option<String>) -> std::result::Result<String, String> {
    let p = p.ok_or("--molfile needs a file")?;
    std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"))
}

/// The view named after `--view`.
fn view_of(n: Option<String>) -> std::result::Result<mzlab_feat::msnfigure::View, String> {
    mzlab_feat::msnfigure::View::from_name(&n.unwrap_or_default())
        .ok_or_else(|| "--view needs tree or radial".into())
}

/// The refusal of `--figure` without `--out` or together with an output that is not the graph.
const FIGURE_USAGE: &str =
    "--figure needs --out and the graph itself (not --summary, --export or --structures)";

/// The arguments after `msn graph`; `Ok(None)` = `--help`.
pub fn parse_args(
    mut a: impl Iterator<Item = String>,
) -> std::result::Result<Option<Args>, String> {
    let (mut file, mut o) = (None, Options::default());
    let (mut truth, mut summary, mut out) = (None, false, None);
    let (mut export, mut clean, mut node) = (None, false, None);
    let (mut structures, mut rot) = (None, Rot::default());
    let (mut interpret, mut loss_ppm) = (false, PPM_PERDITA);
    let (mut rules, mut rules_p) = (false, RuleParams::default());
    let (mut figure, mut view) = (Vec::new(), mzlab_feat::msnfigure::View::Tree);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--help" | "-h" => return Ok(None),
            "--formula" => o.formula = Some(value(a.next(), &x)?),
            "--smiles" => o.smiles = Some(value(a.next(), &x)?),
            "--molfile" => o.molfile = Some(molfile(a.next())?),
            "--ppm-formula" => o.ppm_formula = number(a.next(), &x)?,
            "--low-mz" => o.mz_low = number(a.next(), &x)?,
            "--wide-ppm" => o.ppm_low = number(a.next(), &x)?,
            "--min-evidence" => o.evidence_min = number(a.next(), &x)? as usize,
            "--activation" => o.activation = Some(value(a.next(), &x)?),
            "--isotopes" => o.isotopi = true,
            "--pick" => {
                let v = a.next().unwrap_or_default();
                let (m, f) = v.split_once('=').ok_or("--pick needs MZ=ION")?;
                o.choices.push((number(Some(m.into()), &x)?, f.into()));
            }
            "--truth" => truth = Some(PathBuf::from(value(a.next(), &x)?)),
            "--summary" => summary = true,
            "--export" => {
                export = Some(
                    Format::from_name(&a.next().unwrap_or_default())
                        .map_err(|_| "--export needs csv, mgf or msp")?,
                )
            }
            "--clean" => clean = true,
            "--node" => node = Some(value(a.next(), &x)?),
            "--structures" => structures = Some(value(a.next(), &x)?),
            "--interpret" => interpret = true,
            "--loss-ppm" => loss_ppm = number(a.next(), &x)?,
            "--rules" => rules = true,
            "--cutoff-q" => rules_p.cutoff_q = number(a.next(), &x)?,
            "--loss-tol-mda" => rules_p.toll_mda = number(a.next(), &x)?,
            x if rot.flag(x, &mut a)? => {}
            "--figure" => figure = crate::msn_outputs::formats(&a.next().unwrap_or_default())?,
            "--view" => view = view_of(a.next())?,
            "--budget-mb" => o.budget = MemBudget::mb(number(a.next(), &x)?).cap(),
            "--out" => out = Some(PathBuf::from(value(a.next(), &x)?)),
            f if !f.starts_with("--") && file.is_none() => file = Some(PathBuf::from(f)),
            f => return Err(format!("unknown argument {f}")),
        }
    }
    let file = file.ok_or("an infusion file is needed")?;
    if !figure.is_empty() && (out.is_none() || summary || export.is_some() || structures.is_some())
    {
        return Err(FIGURE_USAGE.into());
    }
    if truth.is_some() && !summary {
        return Err("--truth needs --summary".into());
    }
    o.regole = rules.then_some(rules_p);
    let export = export.map(|f| (f, clean, node));
    let structures = structures.map(|n| (n, rot.p.ppm));
    let interpret = interpret.then_some(loss_ppm);
    Ok(Some(Args {
        file,
        o,
        truth,
        summary,
        export,
        structures,
        interpret,
        cleavages: rot.on.then_some(rot.p),
        figure,
        view,
        out,
    }))
}

fn io(e: std::io::Error) -> Error {
    Error::new("err.file.index").with("detail", e)
}

/// The graph of `file`, its index built in `tmp`: an mzML is read as it is, any other dataset a reader takes (a Thermo `.raw`, ...) is first written to
/// `tmp` as mzML with the peaks of the file.
pub fn graph(file: &Path, o: &Options, tmp: &Path) -> Result<(Graph, String)> {
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let converted = tmp.join("0.mzML");
    let is_mzml = name.to_lowercase().ends_with(".mzml");
    if !is_mzml {
        let (peaks, opz) = (Peaks::File, MzmlOpzioni::default());
        crate::flow_base::write_mzml(file, None, &converted, peaks, opz)?;
    }
    let source = if is_mzml { file } else { &converted };
    let idx = tmp.join("0.mzidx");
    crate::build_index(source, &idx, mzlab_core::budget_auto::native_index_budget())?;
    let sha = sha256_hex_read(std::fs::File::open(&idx).map_err(io)?).map_err(io)?;
    let scans = crate::open(&idx)?.scans;
    let mut m = std::fs::File::open(source).map_err(io)?;
    let mut o = mzlab_feat::chem::rules::with_expected(o);
    if o.budget == usize::MAX {
        o.budget = MemBudget::mb(mzlab_core::budget_auto::native_auto_mb()).cap();
    }
    let o = &o;
    graph_json(&scans, &mut m, (&name, &sha), (o, &Grouping::default()))
}

/// `graph`, refused when the file has no MSn scan with its path: the graph and the library entry of nothing would look like an answer.
pub fn graph_of_tree(file: &Path, o: &Options, tmp: &Path) -> Result<(Graph, String)> {
    let (g, json) = graph(file, o, tmp)?;
    if g.nodes.is_empty() && g.spettri.is_empty() {
        return Err(Error::new("err.tree.noPath"));
    }
    Ok((g, json))
}

/// The nominal path of a node of the tree (`317@cid35>261@cid35` → [317, 261]).
fn file_path(id: &str) -> Vec<i64> {
    id.split('>')
        .filter_map(|p| p.split('@').next()?.parse::<f64>().ok())
        .map(|m| m.round() as i64)
        .collect()
}

fn hill(f: &str) -> String {
    parse_formula(f.trim_end_matches(['+', '-'])).map_or(f.to_string(), |x| fmt(&x))
}

/// Nodes of each MS level, and the peaks of the spectra of each level: kept (with a node) and discarded (unexplained).
fn per_level(o: &mut Out, g: &Graph) {
    o.raw("\"per_level\":{");
    let max = g.nodes.iter().map(|n| n.level).max().unwrap_or(0);
    for l in 1..=max {
        let k = g.nodes.iter().filter(|n| n.level == l).count();
        o.raw(if l > 1 { "," } else { "" })
            .str(&l.to_string())
            .raw(":")
            .int(k as i64);
    }
    // peaks of the spectra of each MS level: kept (with a node) and discarded (unexplained)
    o.raw("},\"peaks_per_level\":{");
    let lv = g.spettri.iter().map(|s| s.level).max().unwrap_or(0);
    let mut first_one = true;
    for l in 2..=lv {
        let pk = g
            .spettri
            .iter()
            .filter(|s| s.level == l)
            .flat_map(|s| &s.picchi);
        let (t, d) = pk.fold((0, 0), |(t, d), p| {
            if p.2.is_some() {
                (t + 1, d)
            } else {
                (t, d + 1)
            }
        });
        if t + d > 0 {
            o.raw(if first_one { "" } else { "," }).str(&l.to_string());
            o.raw(":[").int(t).raw(",").int(d).raw("]");
            first_one = false;
        }
    }
    o.raw("}");
}

/// The `msn-summary/1` document: numbers only (no formula, no file name), so a check on private data leaves no data behind. With a truth file it
/// also says how many of its paths the graph finds and with which sub-formulas.
pub fn summary(g: &Graph, truth: Option<&str>) -> Result<String> {
    let mut o = Out::default();
    o.raw("{\"schema\":\"msn-summary/1\",\"nodes\":")
        .int(g.nodes.len() as i64);
    o.raw(",\"arcs\":").int(g.edges.len() as i64);
    o.raw(",\"roots\":").int(g.radici.len() as i64);
    o.raw(",\"polarity\":").int(i64::from(g.polarita));
    if let Some(t) = truth {
        truth_keys(&mut o, g, &parse(t.as_bytes())?);
    }
    let annotated = g.nodes.iter().filter(|n| n.formula.is_some()).count();
    o.raw(",\"annotated_fragments\":")
        .int(annotated.saturating_sub(1) as i64);
    o.raw(",\"discarded_heavy\":")
        .int(g.scartati.pesanti as i64);
    o.raw(",\"discarded_isotope\":")
        .int(g.scartati.isotopi as i64);
    o.raw(",\"discarded_weak\":").int(g.scartati.deboli as i64);
    o.raw(",\"discarded_formula\":")
        .int(g.scartati.formula as i64);
    o.raw(",\"warnings\":").int(g.avvisi.len() as i64).raw(",");
    per_level(&mut o, g);
    o.raw("}\n");
    Ok(o.0)
}

/// The keys that compare the graph with the paths of a truth file.
fn truth_keys(o: &mut Out, g: &Graph, v: &mzlab_core::json::Value) {
    let expected: Vec<(Vec<i64>, String)> = v
        .get("nodes")
        .map_or(&[][..], |n| n.arr())
        .iter()
        .filter_map(|n| {
            let p = n
                .get("path")?
                .arr()
                .iter()
                .filter_map(|x| x.f64())
                .map(|m| m.round() as i64)
                .collect();
            Some((p, hill(n.get("formula")?.str()?)))
        })
        .collect();
    let (mut found, mut between, mut single, mut ppm_max) = (0, 0, 0, 0.0f64);
    for (p, f) in &expected {
        let Some(n) = g
            .nodes
            .iter()
            .find(|n| n.tree.iter().any(|t| file_path(t) == *p))
        else {
            continue;
        };
        found += 1;
        let Some(x) = &n.formula else { continue };
        if let Some(c) = x.candidates.iter().find(|c| c.formula == *f) {
            between += 1;
            ppm_max = ppm_max.max(c.ppm.abs());
        }
        if x.choice.as_deref() == Some(f) {
            single += 1;
        }
    }
    o.raw(",\"truth_paths\":").int(expected.len() as i64);
    o.raw(",\"paths_found\":").int(found);
    o.raw(",\"correct_formula_among_candidates\":").int(between);
    o.raw(",\"unique_and_correct\":").int(single);
    o.raw(",\"ppm_max_correct\":")
        .num(mzlab_core::json::round(ppm_max, 2));
}

/// The graph text `j` of `g` with the key `structures` of node `node` (`nK` or `K`): the cleavages of `o.smiles` that give its m/z within `ppm`.
pub fn structures_text(
    g: &Graph,
    j: &str,
    o: &Options,
    (node, ppm): (&str, f64),
) -> Result<String> {
    mzlab_feat::chem::structures::strutture_testo(g, j, o.smiles.as_deref(), (node, ppm))
}

/// `msn graph complete IN.json [--out PATH]`: the graph of the file with the key `view` added; the text and the file to write it to.
pub fn complete_cmd(
    mut a: impl Iterator<Item = String>,
) -> std::result::Result<(String, Option<PathBuf>), String> {
    let (mut file, mut out) = (None, None);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--out" => out = a.next().map(PathBuf::from),
            f if !f.starts_with("--") && file.is_none() => file = Some(PathBuf::from(f)),
            f => return Err(format!("unknown argument {f}")),
        }
    }
    let file = file.ok_or("complete needs an msn-graph/1 file")?;
    let json = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let done = mzlab_core::msngraph::completa(&json).map_err(|e| e.to_string())?;
    Ok((done + "\n", out))
}

/// The graph text `j` of `g` with the keys `interpretation` and `breaks` the options ask for (also used by `msn lib add`).
pub fn with_keys(a: &Args, g: &Graph, mut j: String) -> Result<String> {
    if let Some(ppm) = a.interpret {
        j = with_interpretation(&j, g, ppm);
    }
    if let Some(p) = a.cleavages {
        j = mzlab_feat::chem::breaks::breaks_text(g, &j, a.o.smiles.as_deref(), p)?;
    }
    Ok(j)
}

/// The text the command prints: the graph, or the line of numbers.
pub fn execute(a: &Args, tmp: &Path) -> Result<String> {
    let (g, j) = graph_of_tree(&a.file, &a.o, tmp)?;
    let j = with_keys(a, &g, j)?;
    if let Some((f, pulito, node)) = &a.export {
        return Ok(esporta(&g, *f, *pulito, node.as_deref()));
    }
    if let Some((node, ppm)) = &a.structures {
        return Ok(structures_text(&g, &j, &a.o, (node, *ppm))? + "\n");
    }
    if !a.summary {
        return Ok(j + "\n");
    }
    let v = a
        .truth
        .as_ref()
        .map(|t| std::fs::read_to_string(t).map_err(io))
        .transpose()?;
    summary(&g, v.as_deref())
}

/// With `--figure`: writes the figures of the graph text `graph` next to the file of `--out`; the `msn-figures/1` document for the standard output (the files made).
pub fn figure_files(a: &Args, graph: &str) -> std::result::Result<String, String> {
    let Some(out) = a.out.as_ref().filter(|_| !a.figure.is_empty()) else {
        return Ok(String::new());
    };
    let made = crate::msn_outputs::write_outputs(graph, &a.figure, a.view, &out.with_extension(""))
        .map_err(|e| e.to_string())?;
    Ok(crate::msn_outputs::files_json(&made))
}

/// `mzlab-cli msn graph ...`: the graph (or the line of numbers) to the standard output or `--out`.
pub(crate) fn cmd(args: impl Iterator<Item = String>) -> Outcome {
    let mut args = args.peekable();
    if args.next_if(|a| a == "compare").is_some() {
        return match crate::msn_graph_compare::run_compare(args) {
            Ok((t, out)) => crate::emit(t, &out),
            Err(e) => Outcome::fail_error(&e),
        };
    }
    if args.next_if(|a| a == "complete").is_some() {
        return match complete_cmd(args) {
            Ok((t, out)) => crate::emit(t, &out),
            Err(e) => Outcome::fail(&e),
        };
    }
    if args.next_if(|a| a == "figure").is_some() {
        return crate::msn_outputs::figure_cmd(args)
            .map_or_else(|e| Outcome::fail(&e), |t| Outcome::ok(t.into_bytes()));
    }
    let a = match parse_args(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    // one folder per call: the tests run several in one process
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("mzlab-cli-{}-msn{k}", std::process::id()));
    let r = std::fs::create_dir_all(&tmp)
        .map_err(crate::io)
        .and_then(|_| execute(&a, &tmp));
    let _ = std::fs::remove_dir_all(&tmp);
    // an engine error keeps its key, which gives the exit code: only the command line is a usage error
    let t = match r {
        Ok(t) => t,
        Err(e) => {
            let mut o = Outcome::fail_error(&e);
            // the first sample can lack what another one has
            if e.key == "err.tree.noPath" {
                o.stderr += &crate::sample_select::members::only_first_hint(&a.file, "msn graph");
            }
            return o;
        }
    };
    match figure_files(&a, &t) {
        Err(e) => Outcome::fail(&e),
        Ok(files) => {
            let mut o = crate::emit(t, &a.out);
            o.stdout.extend(files.into_bytes());
            o.stderr += &crate::sample_select::members::only_first_hint(&a.file, "msn graph");
            o
        }
    }
}

#[cfg(test)]
#[path = "msn_graph_breaks_tests.rs"]
mod breaks_tests;
