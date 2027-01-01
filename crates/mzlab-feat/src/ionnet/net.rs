//! Ion identity edges over the correlated pairs, and the groups the isotope and identity edges make. An ion identity edge is two species of the
//! library giving one neutral mass. Each row keeps the species most of its partners agree on (ties: library order), as the IIN of mzmine resolves
//! conflicts; a pair that loses the vote on both rows keeps one reading (charges as the isotope envelopes say, then the lower charge). The isotope edges are in `iso.rs`.

use super::ions::Ion;
use super::pairs::Corr;
use super::{Edge, EdgeKind, Params};
use crate::table::Aligned;

pub fn tol(p: &Params, mz: f64) -> f64 {
    (p.ppm * 1e-6 * mz).max(p.mz_abs)
}

/// One candidate ion identity edge: the species of `a` and of `b` (indices into the list) that give one neutral mass.
struct Cand {
    a: usize,
    b: usize,
    ia: usize,
    ib: usize,
    r: f64,
}

fn fits(ion: &Ion, charge: i8) -> bool {
    // Zero means unknown. Even a singly charged envelope constrains the ion choice.
    charge == 0 || ion.z.unsigned_abs() as i8 == charge
}

/// True when species `ia` of row `a` and `ib` of row `b` give one neutral mass.
fn same_neutral(t: &Aligned, p: &Params, (a, ia): (usize, usize), (b, ib): (usize, usize)) -> bool {
    let (ma, mb) = (p.ions[ia].neutral(t.mz[a]), p.ions[ib].neutral(t.mz[b]));
    ia != ib && ma > 0.0 && (ma - mb).abs() <= tol(p, ma.max(mb))
}

/// The neutral mass of every row as each species, to test many pairs fast.
pub(super) struct Masses {
    neutral: Vec<f64>,
    /// The tolerance at the largest of them: a pair further apart than this fits at no mass.
    widest: f64,
}

impl Masses {
    pub(super) fn new(t: &Aligned, p: &Params) -> Masses {
        let neutral: Vec<f64> =
            t.mz.iter()
                .flat_map(|&mz| p.ions.iter().map(move |i| i.neutral(mz)))
                .collect();
        let widest = tol(p, neutral.iter().copied().fold(0.0, f64::max));
        Masses { neutral, widest }
    }

    /// True when two species of the list join the pair, whatever its charges: the others play no part in `identities`.
    pub(super) fn join(&self, p: &Params, c: &Corr) -> bool {
        let n = p.ions.len();
        let ma_row = &self.neutral[c.a * n..(c.a + 1) * n];
        let mb_row = &self.neutral[c.b * n..(c.b + 1) * n];
        for (ia, &ma) in ma_row.iter().enumerate() {
            if ma > 0.0 {
                for (ib, &mb) in mb_row.iter().enumerate() {
                    if ia == ib {
                        continue;
                    }
                    let diff = (ma - mb).abs();
                    if diff <= self.widest && diff <= tol(p, ma.max(mb)) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn ion_note(t: &Aligned, p: &Params, c: &Cand) -> String {
    let (x, y) = (p.ions[c.ia].name, p.ions[c.ib].name);
    let mut note = format!("{x} {y} dm={:.4}", t.mz[c.b] - t.mz[c.a]);
    if matches!((x, y), ("[M+H]+", "[M+NH4]+") | ("[M+NH4]+", "[M+H]+")) {
        note.push_str(" (also fits NH3 loss)");
    }
    note
}

// Without a measured charge, accept a multiple-charge anchor only when its
// profile correlates across files and it dominates in a shared detection.
fn supported(t: &Aligned, row: usize, other: usize, r: f64, ion: Ion, charge: i8) -> bool {
    ion.z.unsigned_abs() == 1
        || charge != 0
        || (r.is_finite()
            && (0..t.n_files).any(|f| {
                let h = t.height[other * t.n_files + f];
                super::pairs::measured(t, other * t.n_files + f)
                    && super::pairs::measured(t, row * t.n_files + f)
                    && t.height[row * t.n_files + f] >= h
            }))
}

fn primary(p: &Params, i: usize) -> bool {
    matches!(
        p.ions[i].name,
        "[M+H]+" | "[M-H]-" | "[M+Na]+" | "[M+2H]2+" | "[M-2H]2-"
    )
}

fn candidates(t: &Aligned, p: &Params, corr: &[Corr], iso: &[u8], charge: &[i8]) -> Vec<Cand> {
    let mut out = Vec::new();
    for c in corr.iter().filter(|c| iso[c.a] == 0 && iso[c.b] == 0) {
        for (ia, _) in p
            .ions
            .iter()
            .enumerate()
            .filter(|(_, x)| fits(x, charge[c.a]))
        {
            for (ib, _) in p
                .ions
                .iter()
                .enumerate()
                .filter(|(_, y)| fits(y, charge[c.b]))
            {
                if same_neutral(t, p, (c.a, ia), (c.b, ib))
                    && supported(t, c.a, c.b, c.r, p.ions[ia], charge[c.a])
                    && supported(t, c.b, c.a, c.r, p.ions[ib], charge[c.b])
                {
                    out.push(Cand {
                        a: c.a,
                        b: c.b,
                        ia,
                        ib,
                        r: c.r,
                    });
                }
            }
        }
    }
    // A secondary pair can extend an anchored neutral, but a homolog
    // spacing alone must not create one. Match both row and species.
    let ni = p.ions.len();
    let mut anchored = vec![false; t.len() * ni];
    for c in &out {
        anchored[c.a * ni + c.ia] |= primary(p, c.ib);
        anchored[c.b * ni + c.ib] |= primary(p, c.ia);
    }
    out.retain(|c| anchored[c.a * ni + c.ia] || anchored[c.b * ni + c.ib]);
    out
}

/// Ion identity edges: the species of each row is the one with most partners (ties: library order); an edge stays when both ends keep its species.
pub fn identities(
    t: &Aligned,
    p: &Params,
    corr: &[Corr],
    iso: &[u8],
    charge: &[i8],
    ion: &mut [Option<usize>],
    neutral: &mut [f64],
) -> Vec<Edge> {
    let cands = candidates(t, p, corr, iso, charge);
    let ni = p.ions.len();
    let mut support = vec![0u32; t.len() * ni];
    for c in &cands {
        support[c.a * ni + c.ia] += 1;
        support[c.b * ni + c.ib] += 1;
    }
    let pick: Vec<Option<usize>> = (0..t.len())
        .map(|r| {
            let s = &support[r * ni..(r + 1) * ni];
            (0..ni).fold(None, |acc: Option<usize>, k| match acc {
                Some(b) if s[b] >= s[k] => Some(b),
                _ if s[k] > 0 => Some(k),
                _ => acc,
            })
        })
        .collect();
    let mut edges = Vec::new();
    for c in cands
        .iter()
        .filter(|c| pick[c.a] == Some(c.ia) && pick[c.b] == Some(c.ib))
    {
        let (x, y) = (p.ions[c.ia], p.ions[c.ib]);
        ion[c.a] = Some(c.ia);
        ion[c.b] = Some(c.ib);
        neutral[c.a] = x.neutral(t.mz[c.a]);
        neutral[c.b] = y.neutral(t.mz[c.b]);
        let note = ion_note(t, p, c);
        edges.push(Edge {
            a: c.a,
            b: c.b,
            kind: EdgeKind::Ion,
            score: c.r,
            note,
        });
    }
    tie_edges(t, p, charge, &cands, &support, &mut edges, ion, neutral);
    retain_anchored(p, &mut edges, ion, neutral);
    edges
}

// A primary candidate may have won a different assignment. Only surviving
// ion edges connect rows of the same neutral, not correlation or isotope edges.
fn retain_anchored(
    p: &Params,
    edges: &mut Vec<Edge>,
    ion: &mut [Option<usize>],
    neutral: &mut [f64],
) {
    if edges.is_empty() {
        return;
    }
    let mut groups = Union::new(ion.len());
    for e in edges.iter() {
        groups.join(e.a, e.b);
    }
    let mut anchored = vec![false; ion.len()];
    for (row, &species) in ion.iter().enumerate() {
        if species.is_some_and(|i| primary(p, i)) {
            anchored[groups.root(row)] = true;
        }
    }
    edges.retain(|e| {
        if anchored[groups.root(e.a)] {
            return true;
        }
        for row in [e.a, e.b] {
            ion[row] = None;
            neutral[row] = f64::NAN;
        }
        false
    });
}

/// A pair whose readings all lost the per-row vote (a monomer and its dimer: `[M+H]+`/`[2M+H]+` and `[M+2H]2+`/`[M+H]+` fit the same masses, each
/// species has one partner) still gets one edge: the reading whose charges agree with the isotope envelopes, then the lower charge, then library order.
#[allow(clippy::too_many_arguments)]
fn tie_edges(
    t: &Aligned,
    p: &Params,
    charge: &[i8],
    cands: &[Cand],
    support: &[u32],
    edges: &mut Vec<Edge>,
    ion: &mut [Option<usize>],
    neutral: &mut [f64],
) {
    let ni = p.ions.len();
    // the edges so far follow the pairs of `cands`, which are in row order: a search by halves, not a scan of the edges per pair
    let voted = edges.len();
    let mut i = 0;
    while i < cands.len() {
        let j = i + cands[i..]
            .iter()
            .take_while(|c| (c.a, c.b) == (cands[i].a, cands[i].b))
            .count();
        let group = &cands[i..j];
        i = j;
        let pair = (group[0].a, group[0].b);
        if edges[..voted]
            .binary_search_by(|e| (e.a, e.b).cmp(&pair))
            .is_ok()
        {
            continue;
        }
        let agree =
            |row: usize, k: usize| u8::from(p.ions[k].z.unsigned_abs() as i8 == charge[row].max(1));
        // only a true tie: both species have as much support on their row as the best one (a reading that lost the vote stays out)
        let top = |r: usize| {
            support[r * ni..(r + 1) * ni]
                .iter()
                .copied()
                .max()
                .unwrap_or(0)
        };
        let tied = |c: &&Cand| {
            support[c.a * ni + c.ia] == top(c.a) && support[c.b * ni + c.ib] == top(c.b)
        };
        let free = |c: &&Cand| {
            tied(c) && ion[c.a].is_none_or(|k| k == c.ia) && ion[c.b].is_none_or(|k| k == c.ib)
        };
        let best = group.iter().filter(free).min_by_key(|c| {
            let z = p.ions[c.ia].z.unsigned_abs() + p.ions[c.ib].z.unsigned_abs();
            (2 - agree(c.a, c.ia) - agree(c.b, c.ib), z)
        });
        let Some(c) = best else { continue };
        let (x, y) = (p.ions[c.ia], p.ions[c.ib]);
        let others: Vec<String> = group
            .iter()
            .filter(|o| (o.ia, o.ib) != (c.ia, c.ib))
            .map(|o| format!("{} {}", p.ions[o.ia].name, p.ions[o.ib].name))
            .collect();
        ion[c.a] = Some(c.ia);
        ion[c.b] = Some(c.ib);
        neutral[c.a] = x.neutral(t.mz[c.a]);
        neutral[c.b] = y.neutral(t.mz[c.b]);
        let mut note = ion_note(t, p, c);
        if !others.is_empty() {
            note.push_str(&format!(" (tie, also fits: {})", others.join("; ")));
        }
        edges.push(Edge {
            a: c.a,
            b: c.b,
            kind: EdgeKind::Ion,
            score: c.r,
            note,
        });
    }
}

/// Union-find over the rows; a group is known by its first row.
pub(super) struct Union(Vec<usize>);

impl Union {
    pub(super) fn new(n: usize) -> Union {
        Union((0..n).collect())
    }

    fn root(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    pub(super) fn join(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.root(a), self.root(b));
        if ra != rb {
            self.0[ra.max(rb)] = ra.min(rb);
        }
    }

    /// The group of each row, numbered by the first row of each group (1-based).
    pub(super) fn ids(mut self) -> Vec<u32> {
        let mut id = vec![0u32; self.0.len()];
        let mut next = 0u32;
        for i in 0..id.len() {
            let r = self.root(i);
            if r == i {
                next += 1;
                id[i] = next;
            } else {
                id[i] = id[r];
            }
        }
        id
    }
}

/// The connected components of `edges` over `n` rows, one id per row.
pub fn components(n: usize, edges: impl Iterator<Item = (usize, usize)>) -> Vec<u32> {
    let mut up = Union::new(n);
    edges.for_each(|(a, b)| up.join(a, b));
    up.ids()
}
