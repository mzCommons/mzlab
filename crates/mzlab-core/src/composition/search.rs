//! The candidates of `compose`: the hits of the grid that pass the filters (parent, atoms of the adduct, double bonds, nitrogen rule, chosen rules),
//! sorted as numpy sorts them (`np.unique(axis=0)`, then `np.lexsort`).

use super::{
    base_of, grid, lookup, sym_mass, Ion, Opts, Ranges, ATOMIC_NUMBER, DBEQ, RATIO_RULES, RULES,
    VALENCE,
};
use crate::elements::{mass_of, Formula};

/// Counts by base element (isotopes folded in) into `out`, in the order of `bases`; `slot[i]` is the position in `bases` of the base of symbol `i`.
fn fold_into(row: &[i64], slot: &[usize], out: &mut [i64]) {
    out.fill(0);
    for (v, &k) in row.iter().zip(slot) {
        out[k] += *v;
    }
}

/// What `broken` needs about the base elements, looked up once instead of by name for every candidate.
struct RuleCtx {
    c: Option<usize>,
    ratio_at: [Option<usize>; 8],
    valence: Vec<i64>,
}

impl RuleCtx {
    fn new(bases: &[&str]) -> Self {
        let pos = |s: &str| bases.iter().position(|b| *b == s);
        let mut ratio_at = [None; 8];
        for (slot, (_, sym, _, _)) in ratio_at.iter_mut().zip(&RATIO_RULES) {
            *slot = pos(sym);
        }
        RuleCtx {
            c: pos("C"),
            ratio_at,
            valence: bases
                .iter()
                .map(|b| lookup(&VALENCE, b).unwrap_or(0))
                .collect(),
        }
    }
}

/// Which rules a row BREAKS, in the order of `RULES`.
fn broken(form: &[i64], ctx: &RuleCtx, r_db: f64, half_ok: bool) -> [bool; 10] {
    let at = |i: Option<usize>| i.map_or(0, |i| form[i]);
    let c = at(ctx.c);
    let mut out = [false; 10];
    for (i, (_, _, lo, hi)) in RATIO_RULES.iter().enumerate() {
        let ratio = if c > 0 {
            at(ctx.ratio_at[i]) as f64 / c as f64
        } else {
            0.0
        };
        out[i] = c > 0 && (ratio < lo - 1e-12 || ratio > hi + 1e-12);
    }
    let whole = (r_db - r_db.round_ties_even()).abs() < 1e-6
        || (half_ok && (r_db - r_db.floor() - 0.5).abs() < 1e-6);
    out[8] = r_db < 0.0 || !whole;
    let tot: i64 = ctx.valence.iter().zip(form).map(|(v, n)| v * n).sum();
    let n_atoms: i64 = form.iter().sum();
    let vmax = ctx
        .valence
        .iter()
        .zip(form)
        .map(|(v, n)| if *n > 0 { *v } else { 0 })
        .max()
        .unwrap_or(0);
    out[9] = n_atoms > 0 && !(tot % 2 == 0 && tot >= 2 * vmax && tot >= 2 * (n_atoms - 1));
    out
}

/// A grid hit that passed the filters: its row in the flat `xs`, the mass error, the double-bond count and the rules it fails.
pub(super) struct Cand {
    at: usize,
    e: f64,
    pub r_db: f64,
    pub failed: [bool; 10],
}

/// The candidates, closest mass first.
pub(super) struct Found {
    /// C, H, then the other elements in grid order: the columns of a row.
    pub syms: Vec<String>,
    /// Atoms the adduct adds, by column.
    pub added: Vec<i64>,
    pub cands: Vec<Cand>,
    xs: Vec<i64>,
}

impl Found {
    pub fn row(&self, c: &Cand) -> &[i64] {
        row(&self.xs, self.syms.len(), c)
    }
}

fn row<'a>(xs: &'a [i64], ns: usize, c: &Cand) -> &'a [i64] {
    &xs[c.at..c.at + ns]
}

/// The filters of one request, with the scratch rows they fill for every candidate.
struct Filter<'a> {
    o: &'a Opts<'a>,
    ion: &'a Ion,
    added: &'a [i64],
    slot: Vec<usize>,
    db: Vec<f64>,
    atomic: Vec<i64>,
    par_max: Option<Vec<i64>>,
    ctx: RuleCtx,
    half_ok: bool,
    b: Vec<i64>,
    bn: Vec<i64>,
    nn: Vec<i64>,
}

impl<'a> Filter<'a> {
    fn new(
        o: &'a Opts<'a>,
        ion: &'a Ion,
        syms: &[String],
        added: &'a [i64],
        par: Option<&Formula>,
    ) -> Self {
        let base: Vec<&str> = syms.iter().map(|s| base_of(s)).collect();
        let mut bases: Vec<&str> = base.clone();
        crate::sortc::ord(&mut bases);
        bases.dedup();
        let par_max = par.map(|p| {
            let of = |bb: &&str| {
                p.iter()
                    .filter(|(e, _)| base_of(e) == *bb)
                    .map(|(_, c)| *c as i64)
                    .sum()
            };
            bases.iter().map(of).collect()
        });
        Filter {
            o,
            ion,
            added,
            slot: base
                .iter()
                .map(|b| bases.iter().position(|x| x == b).unwrap())
                .collect(),
            db: bases
                .iter()
                .map(|b| lookup(&DBEQ, b).unwrap_or(0.0))
                .collect(),
            atomic: bases
                .iter()
                .map(|b| lookup(&ATOMIC_NUMBER, b).unwrap_or(0))
                .collect(),
            par_max,
            ctx: RuleCtx::new(&bases),
            half_ok: o.ion == "[M]+" || o.ion == "[M]-",
            b: vec![0; bases.len()],
            bn: vec![0; bases.len()],
            nn: vec![0; syms.len()],
        }
    }

    /// The double-bond count of the row `x` and the rules it breaks, or `None` when a filter drops it.
    fn keep(&mut self, x: &[i64]) -> Option<(f64, [bool; 10])> {
        let o = self.o;
        if x.iter().sum::<i64>() <= 0 {
            return None;
        }
        fold_into(x, &self.slot, &mut self.b);
        if let Some(pm) = &self.par_max
            && self.b.iter().zip(pm).any(|(n, m)| n > m)
        {
            return None;
        }
        for ((v, d), out) in x.iter().zip(self.added).zip(self.nn.iter_mut()) {
            *out = v - d;
        }
        if self.nn.iter().any(|v| *v < 0) {
            return None;
        }
        fold_into(&self.nn, &self.slot, &mut self.bn);
        let form = if self.ion.add.is_empty() {
            &self.b
        } else {
            &self.bn
        };
        let mut r_db = 0.0;
        for (d, n) in self.db.iter().zip(form.iter()) {
            r_db += *n as f64 * *d;
        }
        let r_db = 1.0 + r_db;
        if !(r_db >= o.rdb.0 && r_db <= o.rdb.1) {
            return None;
        }
        if o.nitrogen != "none" {
            let atoms = self.atomic.iter().zip(&self.b);
            let n_e: i64 = atoms.map(|(a, n)| a * n).sum::<i64>() - self.ion.z as i64;
            let odd = n_e.rem_euclid(2) == 1;
            if (o.nitrogen == "even") == odd {
                return None;
            }
        }
        let failed = broken(form, &self.ctx, r_db, self.half_ok);
        let refused = |rn: &String| {
            RULES
                .iter()
                .position(|r| r == rn)
                .is_some_and(|i| failed[i])
        };
        (!o.rules.iter().any(refused)).then_some((r_db, failed))
    }
}

/// The formulas of `els` with the mass of the ion that pass the filters of `o`.
pub(super) fn find(o: &Opts, ion: &Ion, els: &Ranges, par: Option<&Formula>) -> Found {
    let get = |s: &str| els.iter().find(|(e, _)| e == s).map(|(_, r)| *r);
    let mh = mass_of("H").unwrap();
    let t = ion.t;
    let others: Vec<&(String, (i64, i64))> =
        els.iter().filter(|(s, _)| s != "C" && s != "H").collect();
    let masses: Vec<f64> = others.iter().map(|(s, _)| sym_mass(s)).collect();
    let ranges: Vec<(i64, i64)> = others.iter().map(|(_, r)| *r).collect();
    // hits: (carbons, hydrogens, mass error); the grid row of hit k is rows[k * no..][..no]
    let no = others.len();
    let (hits, rows) = grid::hits(
        &grid::Walk {
            t,
            tol_da: ion.tol_da,
            mh,
            c: get("C").unwrap_or((0, (t / 12.0).floor() as i64)),
            h: get("H").unwrap_or((0, ((t / mh).floor() as i64).saturating_add(1))),
            ranges: &ranges,
            masses: &masses,
        },
        !o.uncut,
    );
    let mut syms: Vec<String> = vec!["C".into(), "H".into()];
    syms.extend(others.iter().map(|(s, _)| s.clone()));
    let added: Vec<i64> = syms
        .iter()
        .map(|k| ion.add.iter().find(|(e, _)| e == k).map_or(0, |(_, n)| *n))
        .collect();
    let mut filter = Filter::new(o, ion, &syms, &added, par);
    // a candidate is a row of `xs`: carbons, hydrogens, then the grid row
    let (mut xs, mut cands): (Vec<i64>, Vec<Cand>) = (vec![], vec![]);
    for (k, &(cm, h, e)) in hits.iter().enumerate() {
        let at = xs.len();
        xs.push(cm);
        xs.push(h);
        xs.extend_from_slice(&rows[k * no..(k + 1) * no]);
        match filter.keep(&xs[at..]) {
            Some((r_db, failed)) => cands.push(Cand {
                at,
                e,
                r_db,
                failed,
            }),
            None => xs.truncate(at),
        }
    }
    drop((hits, rows, filter));
    let row = |c: &Cand| row(&xs, 2 + no, c);
    // np.unique(axis=0): rows in lexicographic order, the first of equal rows kept
    crate::sortc::slice_by(&mut cands, |p, q| row(p).cmp(row(q)));
    cands.dedup_by(|b, a| row(a) == row(b));
    // np.lexsort((nfail, |E|)): by |E|, then by the rules broken; stable
    crate::sortc::slice_by(&mut cands, |p, q| {
        let nf = |c: &Cand| c.failed.iter().filter(|b| **b).count();
        p.e.abs().total_cmp(&q.e.abs()).then(nf(p).cmp(&nf(q)))
    });
    Found {
        syms,
        added,
        cands,
        xs,
    }
}
