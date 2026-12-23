//! The graph of the proofs: one identity per row of the aligned table (a family with its members), its proofs graded by the table of points, the arcs
//! between members, from the parent, to the library and to the external results, and the order of the candidates. Pure function of its inputs: the
//! same tables give the same graph (stable sorts, no `HashMap`, sums in a fixed order).

use super::arcs::{proof_evidence, RowArc};
use super::proofs::{frequency, graded, kinetic_proofs, rt_proof};
use super::*;
use crate::aligned::Aligned;
use crate::family::evidence::EdgeKind as FamilyEdge;
use crate::hypo::{Hypothesis, Registry, SRC_RULE};
use crate::kinetic::Setup;
use crate::table::*;

pub const SOURCE_FEATURES: &str = "mzlab-feat/evid";
/// Window (ppm) to match a row to a hypothesis, RT window (min) when the hypothesis has one, margin (min) of the direction of the RT.
pub const HYPOTHESIS_PPM: f64 = 5.0;
pub const HYPOTHESIS_RT: f64 = 0.3;
pub const RT_MARGIN: f64 = 0.05;
/// The highest level reachable: 2a only with the MS2 spectrum matched to an experimental library (mzCloud, MassBank, MoNA); 2b is the chemist's, never the
/// programme's. A match to an in-silico library stays a candidate (3a); without a library MS2 proof, 4.
pub const MAX_LEVEL_WITH_MS2: &str = "2a";
pub const MAX_LEVEL_IN_SILICO: &str = "3a";
/// At unit resolution a library match on nominal masses is not above 4: an MS2 does not raise a level (decision D6 of Tabui).
pub const MAX_LEVEL_UNIT: &str = "4";
pub const MAX_LEVEL_WITHOUT_MS2: &str = "4";

/// Measurements that need the data of the files and are made by the caller; absent = not measured.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Score of the fine isotope pattern of the family (`isoscore`), 0..1.
    pub isotope: Option<f64>,
    /// Share of the peaks of the MS2 explained by sub-formulas of the candidate.
    pub fragments: Option<f64>,
    /// Purity of the best MS2 of the row.
    pub purity: Option<f64>,
    /// Share of the fragments of the MS2 equal to those of the parent, shifted by the mass of the reaction or explained by losses.
    pub network: Option<f64>,
}

/// A hit of the library search on a row.
#[derive(Clone, Debug)]
pub struct LibHit {
    pub row: usize,
    pub name: String,
    pub library: String,
    pub entropy: f64,
    pub shared: u32,
    /// Error on the precursor, ppm.
    pub ppm: f64,
    /// The entry comes from an experimental spectrum (mzCloud, MassBank, MoNA); false for a library of in-silico spectra.
    pub experimental: bool,
}

/// A result of another program on a row (SIRIUS/COSMIC, MetFrag, GNPS2, mzmine): `score` is the confidence it gives.
#[derive(Clone, Debug)]
pub struct ExternalHit {
    pub row: usize,
    pub name: String,
    pub score: f64,
    pub source: &'static str,
}

/// Kinetics of the series: the setup (times, banks, decay of the parent) and the files of the treated samples (in time order) and of the controls.
pub struct Kinetics<'a> {
    pub setup: &'a Setup<'a>,
    pub treated: &'a [usize],
    pub controls: &'a [usize],
}

impl Kinetics<'_> {
    /// The files at time 0.
    fn t0(&self) -> Vec<usize> {
        let timed = self.treated.iter().zip(self.setup.times);
        timed.filter(|&(_, &m)| m == 0.0).map(|(&k, _)| k).collect()
    }
}

pub struct Inputs<'a> {
    pub table: &'a PointsTable,
    pub aligned: &'a Aligned,
    pub facts: &'a [Facts],
    pub arcs: &'a [RowArc],
    pub registry: &'a Registry,
    pub libs: &'a [LibHit],
    pub external: &'a [ExternalHit],
    pub kinetics: Option<Kinetics<'a>>,
    /// m/z and RT of the parent in the table.
    pub parent: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    Adduct,
    Isf,
    Isotope,
    Undetermined,
    Other,
    ParentProduct,
    Library,
    External,
}

impl EdgeKind {
    pub fn name(self) -> &'static str {
        match self {
            EdgeKind::Adduct => "adduct",
            EdgeKind::Isf => "isf",
            EdgeKind::Isotope => "isotope",
            EdgeKind::Undetermined => "undetermined",
            EdgeKind::Other => "other",
            EdgeKind::ParentProduct => "parent-product",
            EdgeKind::Library => "library",
            EdgeKind::External => "external",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Identity(u32),
    /// Identity and place among its members.
    Member(u32, u32),
    Library(String),
    External(String),
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub kind: EdgeKind,
    pub from: Node,
    pub to: Node,
    pub label: String,
    pub proofs: Vec<Evidence>,
}

#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub mz: f64,
    pub rt: f64,
    pub role: u8,
}

#[derive(Clone, Debug)]
pub struct Identity {
    /// Row of the aligned table (the id is stable: it does not depend on the order of the candidates).
    pub id: u32,
    pub hypothesis: Option<u32>,
    pub neutral: f64,
    pub formula: Option<String>,
    pub members: Vec<Member>,
    pub breakdown: Breakdown,
    pub edges: Vec<Edge>,
    /// Largest area of the row over the files: the tie-break of equal totals (then the order of the rows).
    pub area_max: f64,
    /// The highest level the cascade can reach with these proofs: 2a only with an experimental library MS2 (3a with an in-silico one), never above 4 without it.
    pub max_level: &'static str,
}

/// Row -> index of the hypothesis it confirms: the closest in m/z within the window (and in RT when the hypothesis has one). A row stands for its whole
/// family: the ion that roots it (the [M+H]+ of a product) confirms first, then the reference ion of the row (an [M+Na]+, say), then the others. An
/// isotope peak never does: the m/z of a hypothesis is that of the monoisotopic ion.
pub fn match_hypotheses(hyps: &[Hypothesis], aligned: &Aligned) -> Vec<Option<usize>> {
    match_hypotheses_in(hyps, aligned, HYPOTHESIS_PPM)
}

/// `match_hypotheses` with the window of m/z given (ppm, or minus Da at unit resolution).
pub fn match_hypotheses_in(hyps: &[Hypothesis], aligned: &Aligned, win: f64) -> Vec<Option<usize>> {
    let mut by_mz: Vec<usize> = (0..hyps.len()).collect();
    crate::sortc::by(&mut by_mz, |&a, &b| hyps[a].mz.total_cmp(&hyps[b].mz));
    let closest = |mz: f64, rt: f64| {
        let tol = crate::axis::half(mz, win);
        let from = by_mz.partition_point(|&h| hyps[h].mz < mz - tol);
        by_mz[from..]
            .iter()
            .take_while(|&&h| hyps[h].mz <= mz + tol)
            .copied()
            .filter(|&h| {
                hyps[h]
                    .rt_ref
                    .is_none_or(|x| (f64::from(x) - rt).abs() <= HYPOTHESIS_RT)
            })
            .min_by(|&a, &b| (hyps[a].mz - mz).abs().total_cmp(&(hyps[b].mz - mz).abs()))
    };
    (0..aligned.len())
        .map(|r| {
            let at = |k: usize| closest(aligned.member_mz[k], f64::from(aligned.member_rt[k]));
            let role = |k: usize| aligned.member_role[k];
            let roots = aligned.members(r).filter(|&k| role(k) == ROLE_M);
            // the first member is the reference ion
            let isotope = aligned
                .members(r)
                .next()
                .is_some_and(|k| role(k) == ROLE_ISOTOPE);
            // the root of the family speaks first, then the reference ion of the row, then the other ions
            roots
                .clone()
                .find_map(at)
                .or_else(|| closest(aligned.mz[r], aligned.rt[r]).filter(|_| !isotope))
                .or_else(|| {
                    aligned
                        .members(r)
                        .filter(|&k| !matches!(role(k), ROLE_M | ROLE_ISOTOPE))
                        .find_map(at)
                })
        })
        .collect()
}

/// Best library hit of every row (highest entropy, the first on a tie).
pub(super) fn best_hits(inp: &Inputs) -> Vec<Option<usize>> {
    let mut best: Vec<Option<usize>> = vec![None; inp.aligned.len()];
    for (i, h) in inp.libs.iter().enumerate() {
        if h.row < best.len() && best[h.row].is_none_or(|b| inp.libs[b].entropy < h.entropy) {
            best[h.row] = Some(i);
        }
    }
    best
}

/// N of every candidate: itself and the others of the same neutral mass (within the tolerance of the table) that the MS2 does not separate. The same
/// rule as `indistinguishable`, with the masses sorted once.
pub(super) fn counts_of_n(table: &PointsTable, c: &[Candidate]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..c.len()).collect();
    crate::sortc::by(&mut order, |&a, &b| c[a].mass.total_cmp(&c[b].mass));
    let mut n = vec![1; c.len()];
    for (k, &i) in order.iter().enumerate() {
        let reach = crate::axis::half(c[i].mass, table.mass_ppm);
        let below = order[..k]
            .iter()
            .rev()
            .take_while(|&&j| c[i].mass - c[j].mass <= reach);
        let above = order[k + 1..]
            .iter()
            .take_while(|&&j| c[j].mass - c[i].mass <= reach);
        n[i] += below
            .chain(above)
            .filter(|&&j| !separated(table, c[i], c[j]))
            .count();
    }
    n
}

fn separated(table: &PointsTable, a: Candidate, b: Candidate) -> bool {
    matches!((a.ms2, b.ms2), (Some(x), Some(y)) if (x - y).abs() >= table.ms2_margin)
}

fn area_max(t: &Aligned, row: usize) -> f64 {
    t.area[row * t.n_files..(row + 1) * t.n_files]
        .iter()
        .copied()
        .filter(|a| a.is_finite())
        .fold(0.0, f64::max)
}

fn members_of(t: &Aligned, row: usize) -> Vec<Member> {
    let m = t.members(row);
    if m.is_empty() {
        return vec![Member {
            mz: t.mz[row],
            rt: t.rt[row],
            role: ROLE_M,
        }];
    }
    m.map(|k| Member {
        mz: t.member_mz[k],
        rt: f64::from(t.member_rt[k]),
        role: t.member_role[k],
    })
    .collect()
}

fn edge_of_arc(id: u32, a: &RowArc) -> Edge {
    let kind = match a.kind {
        FamilyEdge::Adduct => EdgeKind::Adduct,
        FamilyEdge::Isf => EdgeKind::Isf,
        FamilyEdge::Undetermined => EdgeKind::Undetermined,
        FamilyEdge::Other => EdgeKind::Other,
    };
    Edge {
        kind,
        from: Node::Member(id, a.lo as u32),
        to: Node::Member(id, a.up as u32),
        label: a.readings.join("/"),
        proofs: a.proofs.iter().map(proof_evidence).collect(),
    }
}

fn internal_edges(inp: &Inputs, row: usize, members: &[Member]) -> Vec<Edge> {
    let id = row as u32;
    let mut edges: Vec<Edge> = inp
        .arcs
        .iter()
        .filter(|a| a.row == row)
        .map(|a| edge_of_arc(id, a))
        .collect();
    for (pos, _) in members
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, m)| m.role == ROLE_ISOTOPE)
    {
        edges.push(Edge {
            kind: EdgeKind::Isotope,
            from: Node::Member(id, 0),
            to: Node::Member(id, pos as u32),
            label: String::new(),
            proofs: vec![],
        });
    }
    edges
}

pub(super) fn parent_row(inp: &Inputs) -> Option<usize> {
    let (mz, rt) = inp.parent?;
    let tol = crate::axis::half(mz, inp.table.window(HYPOTHESIS_PPM));
    let t0 = inp.kinetics.as_ref().map_or_else(Vec::new, Kinetics::t0);
    let at = crate::evid::parent_at::places(inp.aligned, mz, tol, Some(rt), &t0);
    at.first().map(|p| p.row)
}

/// The graph: identities ordered by the explanation of their points (none against first, then the total, higher first, then the larger area; equal
/// ones keep the order of the rows).
pub fn build_graph(inp: &Inputs) -> Vec<Identity> {
    let mut ids = super::identities::identities(inp);
    sort_graph(&mut ids);
    ids
}

/// `ids` in the order of the graph.
pub fn sort_graph(ids: &mut Vec<Identity>) {
    crate::sortc::any_by(ids, |a, b| super::prepared::order(&super::prepared::Key::of(a), &super::prepared::Key::of(b)));
}

/// Everything that grades an identity: the proofs in a fixed order, the library MS2 proof apart, the detections and the filled cells.
struct Gathered {
    ev: Vec<Evidence>,
    ms2: Option<Evidence>,
    detected: usize,
    filled: usize,
}

fn gather(
    inp: &Inputs,
    row: usize,
    hyp: Option<usize>,
    lib: Option<usize>,
    is_parent: bool,
) -> Gathered {
    // fixed size: the facts of one row, empty when the row has none
    let facts = inp.facts.get(row).cloned().unwrap_or_default();
    let mut ev: Vec<Evidence> = Vec::new();
    let ppm = hyp
        .map(|i| &inp.registry.hyps[i])
        .map(|h| (inp.aligned.mz[row] - h.mz) / h.mz * 1e6)
        .or(lib.map(|l| inp.libs[l].ppm));
    if let Some(p) = ppm.filter(|_| !inp.table.unit) {
        ev.push(graded(inp, Kind::Mass, p, None, false, vec![]));
    }
    let opt = |k, v: Option<f64>| v.map(|v| graded(inp, k, v, None, false, vec![]));
    ev.extend(opt(Kind::Isotopes, facts.isotope));
    let ms2 = lib.map(|l| {
        let hit = &inp.libs[l];
        let params = facts
            .purity
            .map(|p| vec![("purity", p)])
            // fixed size: a string of one identity, empty when absent
            .unwrap_or_default();
        graded(
            inp,
            Kind::Ms2,
            hit.entropy,
            Some(f64::from(hit.shared)),
            false,
            params,
        )
    });
    ev.extend(ms2.clone());
    ev.extend(opt(Kind::Fragments, facts.fragments));
    ev.extend(opt(Kind::Network, facts.network));
    if !is_parent {
        ev.extend(kinetic_proofs(inp, row));
        ev.extend(rt_proof(inp, row, hyp));
    }
    let (freq, detected, filled) = frequency(inp, row);
    ev.push(freq);
    ev.extend(
        inp.external
            .iter()
            .filter(|e| e.row == row)
            .map(|e| graded(inp, Kind::External, e.score, None, false, vec![])),
    );
    Gathered {
        ev,
        ms2,
        detected,
        filled,
    }
}

/// The arcs that leave an identity: from the parent, to the library entry, to the external results.
fn link_edges(
    inp: &Inputs,
    row: usize,
    hyp: Option<usize>,
    lib: Option<usize>,
    parent: Option<usize>,
    g: &Gathered,
) -> Vec<Edge> {
    let id = row as u32;
    let mut edges = Vec::new();
    if let (Some(p), Some(i)) = (parent, hyp) {
        let h = &inp.registry.hyps[i];
        if p != row && h.sources & SRC_RULE != 0 {
            let proofs =
                g.ev.iter()
                    .filter(|e| matches!(e.kind, Kind::Network | Kind::Kinetics | Kind::Rt))
                    .cloned()
                    .collect();
            edges.push(Edge {
                kind: EdgeKind::ParentProduct,
                from: Node::Identity(p as u32),
                to: Node::Identity(id),
                label: h.label.clone(),
                proofs,
            });
        }
    }
    if let (Some(l), Some(e)) = (lib, &g.ms2) {
        let hit = &inp.libs[l];
        edges.push(Edge {
            kind: EdgeKind::Library,
            from: Node::Identity(id),
            to: Node::Library(hit.name.clone()),
            label: hit.library.clone(),
            proofs: vec![e.clone()],
        });
    }
    let ext = inp.external.iter().filter(|e| e.row == row);
    for (x, e) in ext.zip(g.ev.iter().filter(|e| e.kind == Kind::External)) {
        edges.push(Edge {
            kind: EdgeKind::External,
            from: Node::Identity(id),
            to: Node::External(x.name.clone()),
            label: x.source.to_string(),
            proofs: vec![e.clone()],
        });
    }
    edges
}

pub(super) fn identity_of(
    inp: &Inputs,
    row: usize,
    hyp: Option<usize>,
    lib: Option<usize>,
    n: usize,
    parent: Option<usize>,
    neutral: f64,
) -> Identity {
    let h = hyp.map(|i| &inp.registry.hyps[i]);
    let g = gather(inp, row, hyp, lib, parent == Some(row));
    let members = members_of(inp.aligned, row);
    let mut edges = internal_edges(inp, row, &members);
    edges.extend(link_edges(inp, row, hyp, lib, parent, &g));
    let has_ms2 =
        g.ev.iter()
            .any(|e| e.kind == Kind::Ms2 && !e.value.is_nan());
    let experimental = lib.is_some_and(|l| inp.libs[l].experimental);
    let mut breakdown = breakdown(inp.table, g.ev, n);
    let undetermined = edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Undetermined)
        .count();
    if undetermined > 0 {
        breakdown.reasons.push(Reason {
            code: R_UNDETERMINED_EDGE,
            numbers: vec![("arcs", undetermined as f64)],
        });
    }
    if g.detected == 0 && g.filled > 0 {
        breakdown.reasons.push(Reason {
            code: R_ONLY_FILLED,
            numbers: vec![("filled", g.filled as f64)],
        });
    }
    Identity {
        id: row as u32,
        hypothesis: h.map(|h| h.id),
        neutral,
        formula: h.map(|h| h.formula.clone()),
        members,
        breakdown,
        edges,
        area_max: area_max(inp.aligned, row),
        max_level: if has_ms2 && inp.table.unit {
            MAX_LEVEL_UNIT
        } else if has_ms2 && experimental {
            MAX_LEVEL_WITH_MS2
        } else if has_ms2 {
            MAX_LEVEL_IN_SILICO
        } else {
            MAX_LEVEL_WITHOUT_MS2
        },
    }
}
