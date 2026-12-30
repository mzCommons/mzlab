//! Isotope edges of `features.group`: a step of 13C (or a +2 step of 13C2, 34S, 37Cl, 81Br) divided by a charge 1..`max_charge`, between two
//! correlated rows, with a height ratio that natural abundance allows. The rule that gives the charge:
//! - the charge is decided per envelope (the rows that isotope steps link, whatever the charge), never per pair, so a row never ends with a charge
//!   other than the one of the edge that links it;
//! - a pair that fits only one charge is evidence for it (a row at 13C/2 or 13C/3 from another correlated row, a +2 step of Cl, Br or S);
//!   the envelope takes the highest charge with such evidence, since a half-step row exists only in a charge 2 envelope while a charge 1 envelope
//!   has nothing at it;
//! - the pair M, M+1.0034 fits 13C at charge 1 and 13C2 at charge 2 with the same error: without evidence in the envelope it is read at the lowest
//!   charge, and the edge note names both readings and the one kept (the user decides; the evidence is in the note);
//! - a heavy row keeps the one light partner with the smallest error among the readings at the charge of its envelope; a row with only partners
//!   at another charge gets no isotope edge, and a correlation edge whose note says what was left out.

use super::net::{components, tol};
use super::pairs::Corr;
use super::{Edge, EdgeKind, Params};
use crate::table::Aligned;

const C13: f64 = mzlab_core::elements::C13_STEP;
/// (step in Da, isotopes the step stands for, steps of 13C it counts as)
const ISO_STEPS: [(f64, &str, u8); 5] = [
    (C13, "13C", 1),
    (2.0 * C13, "13C2", 2),
    (1.995_796, "34S", 2),
    (1.997_050, "37Cl", 2),
    (1.997_953, "81Br", 2),
];
/// Errors closer than this (Da) are one measurement read two ways: the readings are equally good.
const TIE: f64 = 1e-9;

/// Median of the height ratio b/a over the files that measure both (NaN when none), reusing `buf`.
fn ratio(t: &Aligned, a: usize, b: usize, buf: &mut Vec<f64>) -> f64 {
    let nf = t.n_files;
    let (base_a, base_b) = (a * nf, b * nf);
    buf.clear();
    for f in 0..nf {
        let ha = t.height[base_a + f];
        let hb = t.height[base_b + f];
        if ha > 0.0 && hb > 0.0 {
            buf.push(f64::from(hb) / f64::from(ha));
        }
    }
    crate::sortc::select_median(buf).unwrap_or(f64::NAN)
}

/// One reading of a pair: step index, charge, error in Da.
#[derive(Clone, Copy)]
struct Read {
    k: usize,
    z: i8,
    err: f64,
}

/// A correlated pair that fits an isotope step: light row `a`, heavy row `b`, Pearson, and the best reading at each charge (charge order).
struct Cand {
    a: usize,
    b: usize,
    r: f64,
    reads: Vec<Read>,
}

impl Cand {
    /// The reading with the smallest error (a tie keeps the lower charge).
    fn best(&self) -> Read {
        self.reads
            .iter()
            .fold(self.reads[0], |b, &x| if x.err < b.err { x } else { b })
    }
}

// averagine: M+1/M is about 0.000475 per Da of neutral mass; allow 2.5 times that. +2 steps: the M+2 of the most halogens the mass
// holds (Br2 1.95, Br3 2.92), as the per-file grouping (`isotopes::plus2_cap`); a flat 1.2 dropped the M+2 of every Br2 compound
fn step_max(mz_a: f64, z: i8, c13: u8) -> f64 {
    let mass = mz_a * f64::from(z);
    if c13 == 1 {
        (2.5 * 0.000_475 * mass).max(0.1)
    } else {
        mzlab_core::isogroup::plus2_cap(mass, 0.0)
    }
}

/// The readings of the step from light row `a` to heavy row `b`: the best step at each charge.
fn readings(t: &Aligned, p: &Params, a: usize, b: usize, buf: &mut Vec<f64>) -> Vec<Read> {
    let (d, tol) = (t.mz[b] - t.mz[a], tol(p, t.mz[b]));
    let (mut out, mut ratio_ab) = (Vec::new(), None);
    for z in 1..=p.max_charge {
        let mut best: Option<Read> = None;
        for (k, &(step, _, c13)) in ISO_STEPS.iter().enumerate() {
            let err = (d - step / f64::from(z)).abs();
            if err > tol || best.is_some_and(|x| x.err <= err) {
                continue;
            }
            if *ratio_ab.get_or_insert_with(|| ratio(t, a, b, buf)) <= step_max(t.mz[a], z, c13) {
                best = Some(Read { k, z, err });
            }
        }
        out.extend(best);
    }
    out
}

/// The pair in the order of its m/z: (light row, heavy row).
fn by_mz(t: &Aligned, c: &Corr) -> (usize, usize) {
    if t.mz[c.a] <= t.mz[c.b] {
        (c.a, c.b)
    } else {
        (c.b, c.a)
    }
}

/// True when the pair fits an isotope step at some charge, reusing `buf` and allocating nothing.
pub(super) fn fits_with(t: &Aligned, p: &Params, c: &Corr, buf: &mut Vec<f64>) -> bool {
    let (a, b) = by_mz(t, c);
    let (d, tol) = (t.mz[b] - t.mz[a], tol(p, t.mz[b]));
    let mut ratio_ab = None;
    for z in 1..=p.max_charge {
        for &(step, _, c13) in &ISO_STEPS {
            let err = (d - step / f64::from(z)).abs();
            if err > tol {
                continue;
            }
            if *ratio_ab.get_or_insert_with(|| ratio(t, a, b, buf)) <= step_max(t.mz[a], z, c13) {
                return true;
            }
        }
    }
    false
}

/// The charge of each envelope (indexed by the component id of its rows): the highest charge a pair fits alone, else the lowest charge any pair fits.
fn envelope_charges(cands: &[Cand], comp: &[u32], n: usize) -> Vec<i8> {
    let (mut sole, mut low) = (vec![0i8; n + 1], vec![i8::MAX; n + 1]);
    for c in cands {
        let e = comp[c.b] as usize;
        if let [only] = c.reads[..] {
            sole[e] = sole[e].max(only.z);
        }
        low[e] = low[e].min(c.reads[0].z);
    }
    sole.iter()
        .zip(&low)
        .map(|(&s, &l)| if s > 0 { s } else { l })
        .collect()
}

/// The note of an edge: step, charge and `dm`; when another charge reads the pair as well as the kept one, both readings and why one was kept.
fn note(t: &Aligned, c: &Cand, rd: Read) -> String {
    let name = |x: Read| format!("{} z={}", ISO_STEPS[x.k].1, x.z);
    let mut s = format!("{} dm={:.4}", name(rd), t.mz[c.b] - t.mz[c.a]);
    let alt: Vec<Read> = c
        .reads
        .iter()
        .copied()
        .filter(|x| x.z != rd.z && (x.err - rd.err).abs() <= TIE)
        .collect();
    if let Some(&first) = alt.first() {
        let names: Vec<String> = alt.iter().map(|&x| name(x)).collect();
        let why = if rd.z > first.z {
            format!("rows at 13C/{} correlate", rd.z)
        } else {
            format!("no correlated row at 13C/{}", first.z)
        };
        s += &format!(" or {}: z={} kept, {why}", names.join(" or "), rd.z);
    }
    s
}

/// Isotope edges: each heavy row gets the one light partner with the smallest error at the charge of its envelope; `iso[b]` = 13C steps above the
/// lightest member, `charge` the charge of the envelope. The second list holds the correlation edges that say which step was left out for a charge.
pub fn isotopes(
    t: &Aligned,
    p: &Params,
    corr: &[Corr],
    iso: &mut [u8],
    charge: &mut [i8],
) -> (Vec<Edge>, Vec<Edge>) {
    let n = t.len();
    let mut buf = Vec::new();
    let cands: Vec<Cand> = corr
        .iter()
        .filter_map(|c| {
            let (a, b) = by_mz(t, c);
            let reads = readings(t, p, a, b, &mut buf);
            (!reads.is_empty()).then_some(Cand {
                a,
                b,
                r: c.r,
                reads,
            })
        })
        .collect();
    let comp = components(n, cands.iter().map(|c| (c.a, c.b)));
    let zs = envelope_charges(&cands, &comp, n);
    // per heavy row: the best partner at the charge of its envelope, and the best one at another charge
    let mut light: Vec<Option<(usize, Read)>> = vec![None; n];
    let mut other: Vec<Option<(usize, Read)>> = vec![None; n];
    for (i, c) in cands.iter().enumerate() {
        let z = zs[comp[c.b] as usize];
        let (slot, rd) = match c.reads.iter().find(|x| x.z == z) {
            Some(&rd) => (&mut light[c.b], rd),
            None => (&mut other[c.b], c.best()),
        };
        if slot.is_none_or(|x| rd.err < x.1.err) {
            *slot = Some((i, rd));
        }
    }
    // rows by m/z: a light partner has its own level before its heavy row
    let order = crate::sortc::order(n, &mut |i, j| {
        crate::sortc::asc_nan_last(t.mz[i], t.mz[j]).then(i.cmp(&j))
    });
    let (mut edges, mut left) = (Vec::new(), Vec::new());
    for &b in &order {
        let b = b as usize;
        if let Some((i, rd)) = light[b] {
            let c = &cands[i];
            iso[b] = iso[c.a].saturating_add(ISO_STEPS[rd.k].2);
            (charge[b], charge[c.a]) = (rd.z, rd.z);
            edges.push(Edge {
                a: c.a,
                b,
                kind: EdgeKind::Isotope,
                score: c.r,
                note: note(t, c, rd),
            });
        } else if let Some((i, rd)) = other[b] {
            let c = &cands[i];
            let note = format!(
                "{} z={} dm={:.4} not used: the envelope is read at z={}",
                ISO_STEPS[rd.k].1,
                rd.z,
                t.mz[b] - t.mz[c.a],
                zs[comp[b] as usize]
            );
            left.push(Edge {
                a: c.a,
                b,
                kind: EdgeKind::Corr,
                score: c.r,
                note,
            });
        }
    }
    (edges, left)
}
