//! The chlorine and bromine groups: for a row M, the rows 1, 2 and 3 substitution steps (37Cl or 81Br, about 1.9975 Da divided by the charge) above it
//! within the RT window, the intensity ratio of each to M over the files that measure both, and the (Cl, Br) counts whose binomial pattern reproduces
//! every ratio seen and does not leave out a level that should be strong. All fits within the tolerance are kept, the best first.

use super::{Params, BR_STEP, CL_STEP, STEP, STEP_SLACK};
use crate::aligned::Aligned;
use crate::companions::evidence::{of, Evidence};
use mzlab_core::powint::pow_int;

/// Natural abundance of the heavy isotope of Cl (37Cl) and Br (81Br).
const P_CL: f64 = 0.2423;
const P_BR: f64 = 0.4931;
/// Levels searched above M: M+2, M+4, M+6.
const LEVELS: usize = 3;
/// Rejected pairs listed at most; the count covers all of them.
pub const REJECT_CAP: usize = 200;
/// Alternative readings listed at most per group.
pub const ALT_CAP: usize = 5;

/// One row at a substitution step above M.
#[derive(Debug, Clone)]
pub struct Level {
    pub row: usize,
    /// 1 for M+2, 2 for M+4, 3 for M+6.
    pub step: usize,
    pub ppm: f64,
    pub ev: Evidence,
}

/// A (Cl, Br) reading of a group; `error` is the largest relative distance of an observed ratio from the expected one.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    pub cl: usize,
    pub br: usize,
    pub error: f64,
    pub expected: [f64; LEVELS],
}

#[derive(Debug, Clone)]
pub struct Group {
    pub row: usize,
    pub charge: usize,
    pub levels: Vec<Level>,
    pub best: Fit,
    pub alternatives: Vec<Fit>,
    /// Every level has a Pearson over at least `min_corr_samples` files.
    pub tested: bool,
    pub confidence: &'static str,
}

/// A row pair that had the mass step but was not accepted, with the reason (`correlation` or `ratio`).
#[derive(Debug, Clone)]
pub struct Reject {
    pub row: usize,
    pub other: usize,
    pub step: usize,
    pub reason: &'static str,
    pub ratio: f64,
    pub r: f64,
}

#[derive(Debug, Default)]
pub struct Cluster {
    pub groups: Vec<Group>,
    pub rejected: Vec<Reject>,
    pub rejected_total: usize,
}

/// Ratios of the rows M+2, M+4, M+6 to M for `cl` chlorines and `br` bromines (M carries only the light isotopes).
pub fn pattern(cl: usize, br: usize) -> [f64; LEVELS] {
    let mut p = binomial(cl, P_CL);
    let q = binomial(br, P_BR);
    let mut out = vec![0.0; p.len() + q.len() - 1];
    for (i, a) in p.iter().enumerate() {
        for (j, b) in q.iter().enumerate() {
            out[i + j] += a * b;
        }
    }
    p = out;
    let mut r = [0.0; LEVELS];
    for (k, v) in r.iter_mut().enumerate() {
        *v = p.get(k + 1).copied().unwrap_or(0.0) / p[0];
    }
    r
}

fn binomial(n: usize, p: f64) -> Vec<f64> {
    let mut c = 1.0;
    (0..=n)
        .map(|k| {
            if k > 0 {
                c = c * (n - k + 1) as f64 / k as f64;
            }
            c * pow_int(p, k as u32) * pow_int(1.0 - p, (n - k) as u32)
        })
        .collect()
}

/// The readings of `levels` (observed ratios) within the tolerance: every seen level inside `ratio_tol` and no unseen level whose expected ratio is
/// at least `miss_ratio`. Best first (smallest error, then fewest halogens).
fn fits(levels: &[Level], p: &Params) -> Vec<Fit> {
    let mut out = Vec::new();
    for cl in 0..=p.max_cl {
        for br in 0..=p.max_br {
            if cl + br == 0 {
                continue;
            }
            let expected = pattern(cl, br);
            let mut error = 0.0f64;
            let mut ok = true;
            for (k, &want) in expected.iter().enumerate() {
                match levels.iter().find(|l| l.step == k + 1) {
                    Some(l) => {
                        let e = (l.ev.ratio_med - want).abs() / want.max(1e-12);
                        error = error.max(e);
                        ok &= e <= p.ratio_tol;
                    }
                    None => ok &= want < p.miss_ratio,
                }
            }
            if ok {
                out.push(Fit {
                    cl,
                    br,
                    error,
                    expected,
                });
            }
        }
    }
    crate::sortc::any_by(&mut out, |a, b| {
        a.error
            .total_cmp(&b.error)
            .then((a.cl + a.br).cmp(&(b.cl + b.br)))
            .then(a.br.cmp(&b.br))
    });
    out
}

/// The rows of `t` sorted by m/z, ties by index.
fn by_mz(t: &Aligned) -> Vec<usize> {
    crate::sortc::order(t.len(), &mut |i, j| {
        crate::sortc::asc_nan_last(t.mz[i], t.mz[j]).then(i.cmp(&j))
    })
    .into_iter()
    .map(|i| i as usize)
    .collect()
}

pub fn find_groups(t: &Aligned, p: &Params) -> Cluster {
    let order = by_mz(t);
    let sorted: Vec<f64> = order.iter().map(|&i| t.mz[i]).collect();
    let mut claimed = vec![false; t.len()];
    let mut out = Cluster::default();
    for &i in &order {
        if claimed[i] {
            continue;
        }
        for z in 1..=p.max_charge {
            let mut levels = Vec::new();
            let mut rejects = Vec::new();
            for step in 1..=LEVELS {
                let target = t.mz[i] + step as f64 * STEP / z as f64;
                let tol = target * p.ppm * 1e-6 + step as f64 * STEP_SLACK / z as f64;
                let lo = sorted.partition_point(|&m| m < target - tol);
                let mut best: Option<Level> = None;
                for &j in &order[lo..] {
                    if t.mz[j] > target + tol {
                        break;
                    }
                    if j == i || claimed[j] || (t.rt[j] - t.rt[i]).abs() > p.rt_tol {
                        continue;
                    }
                    let ev = of(t, i, j, p.min_corr_samples);
                    let ppm = step_ppm(t.mz[j] - t.mz[i], t.mz[j], step, z);
                    if !ev.ratio_med.is_finite() {
                        continue;
                    }
                    if ev.r.is_finite() && ev.r < p.min_corr {
                        rejects.push(reject(i, j, step, "correlation", &ev));
                        continue;
                    }
                    let better = best.as_ref().is_none_or(|b| ppm.abs() < b.ppm.abs());
                    if better {
                        best = Some(Level {
                            row: j,
                            step,
                            ppm,
                            ev,
                        });
                    }
                }
                levels.extend(best);
            }
            let first = levels.iter().find(|l| l.step == 1).cloned();
            let Some(first) = first else {
                out.keep_rejects(rejects);
                continue;
            };
            let all = fits(&levels, p);
            let Some(best) = all.first().cloned() else {
                out.keep_rejects(vec![reject(i, first.row, 1, "ratio", &first.ev)]);
                continue;
            };
            for l in &levels {
                claimed[l.row] = true;
            }
            let tested = levels.iter().all(|l| l.ev.r.is_finite());
            let confidence = match (tested, levels.len()) {
                (true, n) if n >= 2 => "high",
                (true, _) => "medium",
                _ => "low",
            };
            out.groups.push(Group {
                row: i,
                charge: z,
                alternatives: all.into_iter().skip(1).take(ALT_CAP).collect(),
                levels,
                best,
                tested,
                confidence,
            });
            break;
        }
    }
    out
}

/// ppm distance of the observed step from the nearer of the 37Cl and 81Br steps (the two are 0.9 mDa apart); the search window covers both.
fn step_ppm(d: f64, mz: f64, step: usize, z: usize) -> f64 {
    let at = |s: f64| {
        let want = step as f64 * s / z as f64;
        (d - want) / mz * 1e6
    };
    let (a, b) = (at(CL_STEP), at(BR_STEP));
    if a.abs() <= b.abs() {
        a
    } else {
        b
    }
}

fn reject(row: usize, other: usize, step: usize, reason: &'static str, ev: &Evidence) -> Reject {
    Reject {
        row,
        other,
        step,
        reason,
        ratio: ev.ratio_med,
        r: ev.r,
    }
}

impl Cluster {
    fn keep_rejects(&mut self, v: Vec<Reject>) {
        for r in v {
            self.rejected_total += 1;
            if self.rejected.len() < REJECT_CAP {
                self.rejected.push(r);
            }
        }
    }
}
