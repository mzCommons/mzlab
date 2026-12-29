//! Homologous series: rows that differ by one unit (its exact mass over the charge, within ppm) with the retention time rising from one member to the next.
//! Each row takes its best successor (smallest error) and each row has one predecessor; a link is kept when the two choices agree, so an
//! isomer pair never merges two chains. With `max_missing` the open ends are then joined over 2, 3... units the same way. A chain with `min_members`
//! rows is a candidate series with its steps, never an identification.

use super::Params;
use crate::aligned::Aligned;
use mzlab_core::kendrick::{contained, steps_fit_charge, Unit};

/// Series listed at most per run is not capped: they are the result. Chains shorter than `min_members` are counted.
#[derive(Debug, Clone)]
pub struct Series {
    pub unit: String,
    pub members: Vec<usize>,
    /// ppm error of the step from the previous member (0 for the first), RT step from it, and units between the two (more than 1 = missing members).
    pub ppm: Vec<f64>,
    pub rt_step: Vec<f64>,
    pub units: Vec<usize>,
}

impl Series {
    pub fn rt_median(&self) -> f64 {
        let mut v: Vec<f64> = self.rt_step.iter().skip(1).copied().collect();
        crate::sortc::by(&mut v, |a, b| a.total_cmp(b));
        let m = v.len() / 2;
        if v.len() % 2 == 1 {
            v[m]
        } else {
            (v[m - 1] + v[m]) / 2.0
        }
    }

    /// Standard deviation of the RT steps over their mean: how regular the series is in time.
    pub fn rt_cv(&self) -> f64 {
        let v: Vec<f64> = self.rt_step.iter().skip(1).copied().collect();
        let n = v.len() as f64;
        let mean = v.iter().sum::<f64>() / n;
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        var.sqrt() / mean
    }
}

/// The series of every unit asked for, the number of chains cut for having fewer than `min_members` rows, and the series told by a longer one.
pub fn find_series(t: &Aligned, p: &Params) -> (Vec<Series>, usize, usize) {
    let mut out = Vec::new();
    let mut short = 0;
    let list = p.series.list();
    for unit in &list {
        let (s, c) = chains(t, p, unit);
        out.extend(s);
        short += c;
    }
    // CH2 and CF2 never hold one another: only a longer list is compared
    if list.len() <= 2 {
        return (out, short, 0);
    }
    let sets: Vec<&[usize]> = out.iter().map(|s| s.members.as_slice()).collect();
    let mut gone = contained(&sets).into_iter();
    let all = out.len();
    out.retain(|_| gone.next() != Some(true));
    let told = all - out.len();
    (out, short, told)
}

/// ppm error, RT step and the other row of a link.
type Link = (f64, f64, usize);

/// The links of the rows for one unit: `next[i]` is the row after `i` with the units between them.
struct Links<'a> {
    t: &'a Aligned,
    p: &'a Params,
    order: Vec<usize>,
    sorted: Vec<f64>,
    next: Vec<Option<(Link, usize)>>,
    has_prev: Vec<bool>,
}

impl Links<'_> {
    /// Joins the rows without a successor to those without a predecessor that are `k` units of mass `mass` higher; both must choose each other.
    fn join(&mut self, mass: f64, k: usize) {
        let (t, p, n) = (self.t, self.p, self.t.len());
        let mut next: Vec<Option<Link>> = vec![None; n];
        let mut prev: Vec<Option<Link>> = vec![None; n];
        let better = |a: Link, b: Option<Link>| {
            b.is_none_or(|b| (a.0.abs(), a.1, a.2) < (b.0.abs(), b.1, b.2))
        };
        for &i in self.order.iter().filter(|&&i| self.next[i].is_none()) {
            let target = t.mz[i] + mass * k as f64;
            let tol = target * p.ppm * 1e-6;
            let lo = self.sorted.partition_point(|&m| m < target - tol);
            for &j in &self.order[lo..] {
                if t.mz[j] > target + tol {
                    break;
                }
                let dt = t.rt[j] - t.rt[i];
                if self.has_prev[j] || dt < p.rt_min_step || dt > p.rt_max_step * k as f64 {
                    continue;
                }
                let ppm = (t.mz[j] - target) / target * 1e6;
                if better((ppm, dt, j), next[i]) {
                    next[i] = Some((ppm, dt, j));
                }
                if better((ppm, dt, i), prev[j]) {
                    prev[j] = Some((ppm, dt, i));
                }
            }
        }
        for (i, link) in next.into_iter().enumerate() {
            if let Some(l) = link.filter(|l| prev[l.2].is_some_and(|b| b.2 == i)) {
                self.next[i] = Some((l, k));
                self.has_prev[l.2] = true;
            }
        }
    }
}

fn chains(t: &Aligned, p: &Params, unit: &Unit) -> (Vec<Series>, usize) {
    let n = t.len();
    let order: Vec<usize> = crate::sortc::order(n, &mut |i, j| {
        crate::sortc::asc_nan_last(t.mz[i], t.mz[j]).then(i.cmp(&j))
    })
    .into_iter()
    .map(|i| i as usize)
    .collect();
    let mut links = Links {
        t,
        p,
        sorted: order.iter().map(|&i| t.mz[i]).collect(),
        order,
        next: vec![None; n],
        has_prev: vec![false; n],
    };
    for k in 1..=p.max_missing + 1 {
        links.join(unit.mass / p.series_charge as f64, k);
    }
    let (mut out, mut short) = (Vec::new(), 0);
    for &i in &links.order {
        if links.has_prev[i] || links.next[i].is_none() {
            continue;
        }
        let mut s = Series {
            unit: unit.id.to_string(),
            members: vec![i],
            ppm: vec![0.0],
            rt_step: vec![0.0],
            units: vec![0],
        };
        let mut at = i;
        while let Some(((ppm, dt, j), k)) = links.next[at] {
            s.members.push(j);
            s.ppm.push(ppm);
            s.rt_step.push(dt);
            s.units.push(k);
            at = j;
        }
        // at charge 2 the rows of a charge 1 series are two steps apart: not a series of this charge
        if s.members.len() < p.min_members {
            short += 1;
        } else if steps_fit_charge(s.units[1..].iter().map(|&k| k as u64), p.series_charge) {
            out.push(s);
        }
    }
    (out, short)
}
