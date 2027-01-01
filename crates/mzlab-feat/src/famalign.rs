//! Alignment "per family": the unit that is matched across files is the family of ions of the same compound (the ion, its isotopologues, adducts
//! and in-source fragments), not the single ion. Steps: (1) groups of ions as in `align`; (2) the map of RT (`rtmap`) from those groups; (3) the
//! groups again with the RT corrected to the reference RT of the map; (4) the groups that hold members of the same family in some file are
//! joined (union-find, deterministic) unless the RT of the two ions differ too much, their charges differ, or the joined row would span more RT than
//! `max_span`; (5) one row per set: the reference ion (the one that is the root of its family most often over the files and that no proof puts under another) gives the cells, and the
//! other ions are listed as members. A cell is `CELL_DETECTED` only where the reference ion has a peak; the other ions of the family stay visible
//! in the members and are what the gap filling does not need to guess.

use crate::align::{align_grouped, AlignParams};
use crate::rtmap::{build, split_anchors, RtMap, RtParams};
use crate::sortc;
use crate::table::{
    Aligned, FileFeatures, CELL_DETECTED, ROLE_ADDUCT, ROLE_DIMER, ROLE_ISF, ROLE_ISOTOPE, ROLE_M,
    ROLE_NONE, ROLE_UNDETERMINED,
};
use crate::trace_base::filled;
use mzlab_core::error::Result;

/// Parameters of `align_families`.
#[derive(Debug, Clone, Copy)]
pub struct FamAlignParams {
    pub ion: AlignParams,
    pub rt: RtParams,
    /// Correct the RT of every feature with the map before grouping.
    pub use_rtmap: bool,
    /// Correction of the RT between files from a coarse alignment (`rtwarp`); off keeps the map of `rtmap` in "per family" mode and nothing in "per ion".
    pub warp: crate::rtwarp::WarpParams,
    /// Largest RT distance (minutes) between an ion and the root of its family in the same file.
    pub link_rt: f64,
    /// Largest RT span (minutes) of the groups joined in one row.
    pub max_span: f64,
    /// An ion that is mostly the base of its own family joins another family only if it follows exactly one root and is a dependent in at least
    /// this many files.
    pub min_dependent: u32,
}

impl Default for FamAlignParams {
    fn default() -> Self {
        FamAlignParams {
            ion: AlignParams::default(),
            rt: RtParams::default(),
            use_rtmap: true,
            warp: crate::rtwarp::WarpParams::default(),
            link_rt: 0.2,
            max_span: 0.5,
            min_dependent: 1,
        }
    }
}

/// Disjoint sets of groups; the root is the smallest index; each set keeps the RT range of its groups.
struct Sets {
    parent: Vec<u32>,
    lo: Vec<f64>,
    hi: Vec<f64>,
}

impl Sets {
    fn new(rt: &[f64]) -> Sets {
        Sets {
            parent: (0..rt.len() as u32).collect(),
            lo: rt.to_vec(),
            hi: rt.to_vec(),
        }
    }

    fn root(&mut self, mut x: u32) -> u32 {
        while self.parent[x as usize] != x {
            let up = self.parent[self.parent[x as usize] as usize];
            self.parent[x as usize] = up;
            x = up;
        }
        x
    }

    /// Joins the sets of `a` and `b` unless the joined RT range exceeds `max_span`.
    fn join(&mut self, a: u32, b: u32, max_span: f64) {
        let (ra, rb) = (self.root(a), self.root(b));
        if ra == rb {
            return;
        }
        let (lo, hi) = (
            self.lo[ra as usize].min(self.lo[rb as usize]),
            self.hi[ra as usize].max(self.hi[rb as usize]),
        );
        if hi - lo > max_span {
            return;
        }
        let (keep, drop) = (ra.min(rb) as usize, ra.max(rb) as usize);
        self.parent[drop] = keep as u32;
        self.lo[keep] = lo;
        self.hi[keep] = hi;
    }
}

/// What the files say about each group: in how many files it is the root of a family (or a lone ion), the count of each role and the links
/// (ion, root) that a proof decides in some file, sorted.
struct Votes {
    base: Vec<u16>,
    role: Vec<[u16; 7]>,
    proved: Vec<(u32, u32)>,
    /// The links of an in-source fragment proved in the MS2 of its root.
    fragments: Vec<(u32, u32)>,
}

impl Votes {
    /// Whether the files prove that `g` derives from `root` more often than the opposite.
    fn derives(&self, g: u32, root: u32) -> bool {
        let count = |link: (u32, u32)| {
            let from = self.proved.partition_point(|&x| x < link);
            self.proved[from..]
                .iter()
                .take_while(|&&x| x == link)
                .count()
        };
        count((g, root)) > count((root, g))
    }
}

/// Counts how often each group is a root of a family or a lone ion and which role it has, and collects the links (group, group of the root of its
/// family) that pass the RT and charge checks. The files are added one at a time, in order, so a series can be read file by file.
pub(crate) struct Collector {
    votes: Votes,
    links: Vec<(u32, u32)>,
    /// The last file that voted for each group as a base: a split ion votes once per file.
    last: Vec<u32>,
}

impl Collector {
    pub(crate) fn new(groups: usize) -> Result<Collector> {
        Ok(Collector {
            votes: Votes {
                base: filled(groups, 0)?,
                role: filled(groups, [0; 7])?,
                proved: Vec::new(),
                fragments: Vec::new(),
            },
            links: Vec::new(),
            last: filled(groups, u32::MAX)?,
        })
    }

    /// File `k` (columns `role`, `family_id`, `charge`, `rt`) with the group of each of its rows.
    pub(crate) fn add(&mut self, k: usize, f: &FileFeatures, group_of: &[u32], p: &FamAlignParams) {
        for i in 0..f.len() {
            let g = group_of[i];
            if g == u32::MAX {
                continue;
            }
            self.votes.role[g as usize][f.role[i].min(6) as usize] += 1;
            if (f.role[i] == ROLE_M || f.role[i] == ROLE_NONE) && self.last[g as usize] != k as u32
            {
                self.last[g as usize] = k as u32;
                self.votes.base[g as usize] += 1;
            }
            if f.family_id[i] == 0 {
                continue;
            }
            let root = f.family_id[i] as usize - 1;
            let gr = group_of[root];
            let same_charge =
                f.charge[i] == 0 || f.charge[root] == 0 || f.charge[i] == f.charge[root];
            if gr != u32::MAX
                && gr != g
                && same_charge
                && (f.rt[i] - f.rt[root]).abs() as f64 <= p.link_rt
            {
                self.links.push((g, gr));
                if matches!(f.role[i], ROLE_ADDUCT | ROLE_DIMER | ROLE_ISF) {
                    self.votes.proved.push((g, gr));
                }
                if f.role[i] == ROLE_ISF {
                    self.votes.fragments.push((g, gr));
                }
            }
        }
    }

    /// The votes and the links, sorted and with repeated links merged.
    fn done(mut self) -> (Votes, Vec<(u32, u32)>) {
        sortc::ord(&mut self.links);
        sortc::ord(&mut self.votes.proved);
        sortc::ord(&mut self.votes.fragments);
        (self.votes, self.links)
    }
}

/// Joins each group with the group of the root it follows most often. An ion that is mostly the base of its own family joins only when it follows
/// one root and was a dependent in `min_dependent` files: a fragment shared by two compounds would otherwise join their families. Without the proof of an
/// adduct, a dimer or a fragment, the link is a guess from the co-elution: it needs half of the files that hold both ions (`in_few`) and none that
/// contradicts it (`contradicts`). An ion that is mostly a base and that some file proves to be a fragment stays out too when another file shows it without the
/// root where the root should be seen: it is a compound of its own that the root also gives as a fragment.
fn link(ions: &Aligned, c: Collector, p: &FamAlignParams) -> (Sets, Votes) {
    let (votes, links) = c.done();
    let mut sets = Sets::new(&ions.rt);
    let floor = weakest(ions);
    for chunk in links.chunk_by(|a, b| a.0 == b.0) {
        let g = chunk[0].0;
        let v = &votes.role[g as usize];
        let role = main_role(v);
        let dependent = v[2..].iter().map(|&x| x as u32).sum::<u32>();
        let base = role == ROLE_M || role == ROLE_NONE;
        if base && dependent < p.min_dependent {
            continue;
        }
        let mut best = (0usize, chunk[0].1);
        for run in chunk.chunk_by(|a, b| a.1 == b.1) {
            if run.len() > best.0 {
                best = (run.len(), run[0].1);
            }
        }
        let alone = contradicts(ions, &floor, g, best.1);
        // a compound can have the mass of a fragment of another one: the loss that one file proves does not hold for the series. An adduct is no such case
        let fragment = base && v[ROLE_ADDUCT as usize] + v[ROLE_DIMER as usize] == 0;
        let guess = (base || role == ROLE_UNDETERMINED) && !votes.derives(g, best.1);
        if (fragment && alone)
            || (guess && (in_few(ions, g, best) || alone || contradicts(ions, &floor, best.1, g)))
        {
            continue;
        }
        if apart(ions, g, best.1) {
            continue;
        }
        sets.join(g, best.1, p.max_span);
    }
    (sets, votes)
}

/// Apex distance (minutes) above which two ions of one file do not elute together (`coelution_min` of the family rules).
const APART_RT: f32 = 0.05;

/// Whether most files that show both ions show them eluting apart: the ions of one compound elute together in every file, so a single file
/// where two compounds happen to cross must not fold one of them into the other.
fn apart(ions: &Aligned, a: u32, b: u32) -> bool {
    let nf = ions.n_files;
    let cell = |g: u32, k: usize| g as usize * nf + k;
    let both = (0..nf).filter(|&k| {
        ions.state[cell(a, k)] == CELL_DETECTED && ions.state[cell(b, k)] == CELL_DETECTED
    });
    let (mut n, mut off) = (0, 0);
    for k in both {
        n += 1;
        off += usize::from((ions.apex_rt[cell(a, k)] - ions.apex_rt[cell(b, k)]).abs() > APART_RT);
    }
    2 * off > n
}

/// Whether the link of `g` with its root (files, root) is there in fewer than half of the files that show both ions.
fn in_few(ions: &Aligned, g: u32, (files, root): (usize, u32)) -> bool {
    let there = |g: u32, k: usize| ions.state[g as usize * ions.n_files + k] == CELL_DETECTED;
    let both = (0..ions.n_files).filter(|&k| there(g, k) && there(root, k));
    2 * files < both.count()
}

/// How far over the weakest peak of a file an ion must be expected for its absence there to count.
const EXPECTED_OVER: f32 = 3.0;

/// The height of the weakest detected peak of each file: under it an ion can be there and not be seen.
fn weakest(ions: &Aligned) -> Vec<f32> {
    let mut low = vec![f32::INFINITY; ions.n_files];
    for (c, (&s, &h)) in ions.state.iter().zip(&ions.height).enumerate() {
        if s == CELL_DETECTED && h > 0.0 {
            let k = c % ions.n_files;
            low[k] = low[k].min(h);
        }
    }
    low
}

/// Whether a file that shows `a` without `b` says that they are two compounds: at the smallest ratio of the files with both, `b` would be there
/// at `EXPECTED_OVER` times the weakest peak. A product that elutes with a constant contaminant is told apart from it by the files without the product.
fn contradicts(ions: &Aligned, floor: &[f32], a: u32, b: u32) -> bool {
    let nf = ions.n_files;
    let at = |g: u32, k: usize| {
        let c = g as usize * nf + k;
        (ions.state[c] == CELL_DETECTED).then_some(ions.height[c])
    };
    let ratio = (0..nf)
        .filter_map(|k| Some(at(b, k)? / at(a, k)?))
        .fold(f32::INFINITY, f32::min);
    ratio.is_finite()
        && (0..nf).any(|k| {
            at(b, k).is_none() && at(a, k).is_some_and(|h| h * ratio >= EXPECTED_OVER * floor[k])
        })
}

/// Reference ion of a set of groups: the ones that are mostly a base come first; then most votes as the root of a family, the largest total area
/// and the smallest index. An ion that a proof puts under another ion of the set leaves it the place, unless that one is seen in fewer than half as
/// many files: where the molecular ion is weak its fragment is alone and votes for itself. Last, a stronger ion of the set takes the place, unless it
/// is an isotopologue or a fragment proved in the MS2: a strong peak read from its mass step as the dimer or adduct of a weak one would otherwise
/// leave the table. Stronger is larger in total area and in total height: a low, wide trace can have more area than a sharp, tall peak.
fn reference(ions: &Aligned, votes: &Votes, set: &[u32]) -> u32 {
    let nf = ions.n_files;
    let area = |g: u32| {
        ions.area[g as usize * nf..(g as usize + 1) * nf]
            .iter()
            .sum::<f64>()
    };
    let height = |g: u32| {
        ions.height[g as usize * nf..(g as usize + 1) * nf]
            .iter()
            .map(|&h| f64::from(h))
            .sum::<f64>()
    };
    let key = |g: u32| {
        let role = main_role(&votes.role[g as usize]);
        (
            (role == ROLE_M || role == ROLE_NONE) as u8,
            votes.base[g as usize],
        )
    };
    let seen = |g: u32| {
        ions.state[g as usize * nf..(g as usize + 1) * nf]
            .iter()
            .filter(|&&s| s == CELL_DETECTED)
            .count()
    };
    let yields = |g: u32| {
        set.iter()
            .any(|&x| x != g && votes.derives(g, x) && 2 * seen(x) >= seen(g))
    };
    let free: Vec<u32> = set.iter().copied().filter(|&g| !yields(g)).collect();
    let among = if free.is_empty() { set } else { &free };
    let mut best = among[0];
    for &g in &among[1..] {
        if key(g) > key(best) || (key(g) == key(best) && area(g) > area(best)) {
            best = g;
        }
    }
    let fragment = |g: u32| {
        set.iter().any(|&x| {
            x != g && votes.fragments.binary_search(&(g, x)).is_ok() && 2 * seen(x) >= seen(g)
        })
    };
    for &g in set {
        if main_role(&votes.role[g as usize]) != ROLE_ISOTOPE
            && !fragment(g)
            && area(g) > area(best)
            && height(g) > height(best)
        {
            best = g;
        }
    }
    best
}

/// Role code most often seen for the ion (ties: the smaller code). On a tie "isotope" loses: an ion that stands on its own in as many files is a compound
/// that another one covers with its isotopologue in the rest (a product 2 Da above a chlorinated one).
fn main_role(v: &[u16; 7]) -> u8 {
    (0..7).fold(0u8, |b, r| {
        let (new, old) = (v[r as usize], v[b as usize]);
        if new > old || (b == ROLE_ISOTOPE && new == old && new > 0) {
            r
        } else {
            b
        }
    })
}

/// The sets of groups with their reference ion, ordered by reference.
fn runs(ions: &Aligned, sets: &mut Sets, votes: &Votes) -> Vec<(u32, Vec<u32>)> {
    let mut by_root: Vec<(u32, u32)> = (0..ions.len() as u32).map(|g| (sets.root(g), g)).collect();
    sortc::ord(&mut by_root);
    let mut runs: Vec<(u32, Vec<u32>)> = Vec::new();
    for chunk in by_root.chunk_by(|a, b| a.0 == b.0) {
        let set: Vec<u32> = chunk.iter().map(|x| x.1).collect();
        runs.push((reference(ions, votes, &set), set));
    }
    sortc::any_by_key(&mut runs, |r| r.0);
    runs
}

/// One row per set of groups, in the order of the reference ions; the cells are the ones of the reference ion. The table of ions is compacted in
/// place (a row never moves to a higher position), so the peak of memory is that of the table of ions.
fn rows(mut t: Aligned, sets: &mut Sets, votes: &Votes) -> Aligned {
    let nf = t.n_files;
    let runs = runs(&t, sets, votes);
    t.member_start.reserve_exact(runs.len() + 1);
    t.member_start.push(0);
    t.member_mz.reserve_exact(t.mz.len());
    t.member_rt.reserve_exact(t.mz.len());
    t.member_role.reserve_exact(t.mz.len());
    for (g, set) in &runs {
        for &m in std::iter::once(g).chain(set.iter().filter(|&m| m != g)) {
            t.member_mz.push(t.mz[m as usize]);
            t.member_rt.push(t.rt[m as usize] as f32);
            t.member_role.push(main_role(&votes.role[m as usize]));
        }
        t.member_start.push(t.member_mz.len() as u32);
    }
    for (r, (g, _)) in runs.iter().enumerate() {
        let g = *g as usize;
        t.mz[r] = t.mz[g];
        t.rt[r] = t.rt[g];
        let c = g * nf..(g + 1) * nf;
        t.area.copy_within(c.clone(), r * nf);
        t.height.copy_within(c.clone(), r * nf);
        t.apex_rt.copy_within(c.clone(), r * nf);
        t.width.copy_within(c.clone(), r * nf);
        t.state.copy_within(c.clone(), r * nf);
        if !t.snr.is_empty() {
            t.snr.copy_within(c, r * nf);
        }
    }
    let n = runs.len();
    t.mz.truncate(n);
    t.rt.truncate(n);
    t.area.truncate(n * nf);
    t.height.truncate(n * nf);
    t.apex_rt.truncate(n * nf);
    t.width.truncate(n * nf);
    t.state.truncate(n * nf);
    t.snr.truncate(n * nf);
    for v in [&mut t.mz, &mut t.rt, &mut t.area] {
        v.shrink_to_fit();
    }
    for v in [&mut t.height, &mut t.apex_rt, &mut t.width] {
        v.shrink_to_fit();
    }
    t.state.shrink_to_fit();
    t
}

/// The map of the first alignment (`fine`, the parameters of the recipe), or the one of `coarse`, made with the wide RT gap of `warp.coarse_gap`, when
/// that one brings within `rt_gap` at least one anchor in ten (and 3) more: a drift larger than the gap keeps the two apexes of a peak out of one group
/// of the first alignment, so its map never learns it.
pub(crate) fn drift_map(fine: &Aligned, coarse: &Aligned, p: &FamAlignParams) -> RtMap {
    let near = rt_map(fine, p);
    if !wide_applies(&p.ion) {
        return near;
    }
    let rt = RtParams {
        max_spread: p.warp.coarse_gap.max(p.rt.max_spread),
        ..p.rt
    };
    let wide = build(coarse, &rt);
    if !wide.ok() {
        return near;
    }
    let (left, _) = split_anchors(coarse, &near, &rt, p.ion.rt_gap);
    let (still, anchors) = split_anchors(coarse, &wide, &rt, p.ion.rt_gap);
    let gain = left.saturating_sub(still);
    if gain >= MIN_GAIN && gain * 10 >= anchors {
        wide
    } else {
        near
    }
}

/// The wide map and the warning of `rtfar` need m/z in ppm: at unit resolution many ions share a nominal mass, so the anchors and the landmarks of a
/// wide search are often different compounds.
pub(crate) fn wide_applies(ion: &AlignParams) -> bool {
    ion.ppm >= 0.0
}

/// Fewest anchors the wide map must bring together to be taken.
const MIN_GAIN: usize = 3;

/// The map of RT of the first alignment, or none when the parameters ask for none or the map is not usable.
pub(crate) fn rt_map(first: &Aligned, p: &FamAlignParams) -> RtMap {
    if p.use_rtmap {
        build(first, &p.rt)
    } else {
        RtMap::default()
    }
}

/// Last step of "per family" mode: joins the groups of `ions` with the votes of the files and gives one row per set.
pub(crate) fn assemble(ions: Aligned, c: Collector, p: &FamAlignParams) -> Aligned {
    let (mut sets, votes) = link(&ions, c, p);
    rows(ions, &mut sets, &votes)
}

/// Aligns the files in "per ion" mode, with the RT corrected between files when the parameters ask for it; `rt` picks the anchors (the `rt` of the recipe).
pub fn align_ions(files: &[&FileFeatures], p: &FamAlignParams, rt: &RtParams) -> Result<Aligned> {
    if p.warp.on() {
        crate::rtwarp::align_warped(files, &p.ion, rt, &p.warp)
    } else {
        crate::align::align(files, &p.ion)
    }
}

/// Aligns the files in "per family" mode (each file must carry `family_id`, `role` and `charge`).
pub fn align_families(files: &[&FileFeatures], p: &FamAlignParams) -> Result<Aligned> {
    let map = if p.warp.on() {
        crate::rtwarp::warp_map(files, &p.ion, &p.rt, &p.warp)?
    } else if p.use_rtmap && !wide_applies(&p.ion) {
        rt_map(&align_grouped(files, &p.ion, None, false)?.table, p)
    } else if p.use_rtmap {
        let fine = align_grouped(files, &p.ion, None, false)?.table;
        let coarse = crate::rtwarp::coarse(&p.ion, &p.warp);
        drift_map(&fine, &align_grouped(files, &coarse, None, false)?.table, p)
    } else {
        RtMap::default()
    };
    let adj = map.ok().then_some(&map);
    let g = align_grouped(files, &p.ion, adj, true)?;
    let mut c = Collector::new(g.table.len())?;
    for (k, f) in files.iter().enumerate() {
        c.add(k, f, &g.group_of[k], p);
    }
    drop(g.group_of);
    Ok(assemble(g.table, c, p))
}
