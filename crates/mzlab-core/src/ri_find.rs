//! Find the n-alkane series of a GC-EI run among its chromatographic peaks. A peak is a member candidate when its spectrum is that of a saturated
//! hydrocarbon (57, 71, 85); carbon numbers come from the molecular ions (14n+2) and, where those are too weak, from the even spacing of the series.
//! Branched alkanes that elute between two members (pristane, phytane) are left out and listed.

use crate::error::{Error, Result};
use crate::ri::{Ladder, Member, Method};

/// One chromatographic peak: apex time (min), height and the ions of its apex spectrum.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub rt: f64,
    pub height: f64,
    pub ions: Vec<(f64, f64)>,
}

/// The series and the retention times of the alkane-like peaks that are not in it.
#[derive(Clone, Debug)]
pub struct Found {
    pub ladder: Ladder,
    pub left_out: Vec<f64>,
}

/// Column bleed and septum ions (siloxanes): never the molecular ion, never the base of the comparison.
const BLEED: [f64; 8] = [73.0, 147.0, 207.0, 221.0, 281.0, 355.0, 429.0, 503.0];

/// Fewest members of a series.
const MIN_MEMBERS: usize = 3;

/// Exact mass of the n-alkane of `n` carbons (the molecular ion, electron mass ignored).
fn alkane_mass(n: u32) -> f64 {
    14.015_65 * f64::from(n) + 2.015_65
}

fn bleed(mz: f64) -> bool {
    BLEED.iter().any(|b| (mz - b).abs() <= 0.5)
}

fn at(ions: &[(f64, f64)], mz: f64, tol: f64) -> f64 {
    ions.iter()
        .filter(|(m, _)| (m - mz).abs() <= tol)
        .map(|(_, y)| y)
        .sum()
}

fn base(ions: &[(f64, f64)]) -> f64 {
    ions.iter()
        .filter(|(m, _)| !bleed(*m))
        .fold(0.0, |a, (_, y)| f64::max(a, *y))
}

/// The spectrum of a saturated acyclic hydrocarbon: strong 57, 71 and 85, the alkyl ions above their alkene neighbours.
pub fn alkane_like(ions: &[(f64, f64)]) -> bool {
    let top = base(ions);
    if top <= 0.0 {
        return false;
    }
    let a = |m: f64| at(ions, m, 0.6) / top;
    let (i43, i55, i57, i69, i71, i85) = (a(43.0), a(55.0), a(57.0), a(69.0), a(71.0), a(85.0));
    i57 >= 0.4
        && i71 >= 0.25
        && i85 >= 0.1
        && i55 < i57
        && i69 < i71
        && i43.max(i57).max(i71) >= 0.9
}

/// A run whose spectra hold no ion below this was not scanned down to 57.
const SCAN_FLOOR: f64 = 58.0;

/// The same spectrum in a run scanned from above 57 (many GC methods start at m/z 70): 71 is then the strongest alkyl ion, followed by 85
/// and 99, and the alkene ions stay low.
pub fn alkane_like_above_57(ions: &[(f64, f64)]) -> bool {
    let top = base(ions);
    if top <= 0.0 {
        return false;
    }
    let a = |m: f64| at(ions, m, 0.6) / top;
    let (i70, i71, i83, i85, i99) = (a(70.0), a(71.0), a(83.0), a(85.0), a(99.0));
    i71 >= 0.9 && i85 >= 0.4 && i99 >= 0.07 && i70 < 0.5 * i71 && i83 < 0.5 * i85
}

/// The carbon number a molecular ion in the spectrum points to, the heaviest one found.
fn molecular_carbons(ions: &[(f64, f64)]) -> Option<u32> {
    let top = base(ions);
    (6..=60u32).rev().find(|&n| {
        let m = alkane_mass(n);
        let y = at(ions, m, 0.6);
        // above the noise, and well above the 13C of the alkyl ion one mass unit below
        let isotope = 0.011 * f64::from(n) * at(ions, m - 1.0, 0.6);
        let above: f64 = ions
            .iter()
            .filter(|(x, _)| *x > m + 2.5 && !bleed(*x))
            .map(|(_, v)| v)
            .sum();
        y >= 0.003 * top && y >= 3.0 * isotope && above <= y
    })
}

/// A candidate with the carbon number its molecular ion points to.
struct Peak {
    rt: f64,
    height: f64,
    vote: Option<u32>,
}

fn nearest(peaks: &[Peak], used: &[bool], want: f64, tol: f64) -> Option<usize> {
    (0..peaks.len())
        .filter(|&i| !used[i] && (peaks[i].rt - want).abs() <= tol)
        .min_by(|&a, &b| {
            (peaks[a].rt - want)
                .abs()
                .total_cmp(&(peaks[b].rt - want).abs())
        })
}

/// Minutes per carbon between two members.
fn rate(a: (f64, u32), b: (f64, u32)) -> f64 {
    (b.0 - a.0) / f64::from(b.1 - a.1)
}

/// A chain as far as one link: (members, height of the peaks, index of the peak before).
type Link = (usize, f64, Option<usize>);

/// The longest chain of molecular-ion votes whose spacing changes smoothly: `(index, carbons)` by time.
fn chain(peaks: &[Peak]) -> Vec<(usize, u32)> {
    let v: Vec<(usize, u32)> = peaks
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.vote.map(|n| (i, n)))
        .collect();
    // state (i, j): the best chain that ends with the link i -> j; (members, height, previous i)
    let m = v.len();
    let mut best: Vec<Vec<Option<Link>>> = vec![vec![None; m]; m];
    let pt = |k: usize| (peaks[v[k].0].rt, v[k].1);
    let mut end: Option<(usize, f64, usize, usize)> = None;
    for j in 0..m {
        for i in 0..j {
            if v[j].1 <= v[i].1 || v[j].1 - v[i].1 > 6 || pt(j).0 <= pt(i).0 {
                continue;
            }
            let r = rate(pt(i), pt(j));
            let mut s = (2, peaks[v[i].0].height + peaks[v[j].0].height, None);
            for (h, row) in best.iter().enumerate().take(i) {
                let Some((len, height, _)) = row[i] else {
                    continue;
                };
                let k = r / rate(pt(h), pt(i));
                let (len, height) = (len + 1, height + peaks[v[j].0].height);
                if (0.5..=2.0).contains(&k) && (len, height) > (s.0, s.1) {
                    s = (len, height, Some(h));
                }
            }
            best[i][j] = Some(s);
            if end.is_none_or(|e| (s.0, s.1) > (e.0, e.1)) {
                end = Some((s.0, s.1, i, j));
            }
        }
    }
    let Some((_, _, mut i, mut j)) = end else {
        return Vec::new();
    };
    let mut out = vec![v[j], v[i]];
    while let Some(h) = best[i][j].and_then(|s| s.2) {
        out.push(v[h]);
        (j, i) = (i, h);
    }
    out.reverse();
    out
}

/// The carbon step of the series: the most common difference of the chain (2 for an even-numbered mix).
fn step_of(chain: &[(usize, u32)]) -> u32 {
    let d: Vec<u32> = chain.windows(2).map(|w| w[1].1 - w[0].1).collect();
    d.iter()
        .copied()
        .max_by_key(|x| (d.iter().filter(|y| *y == x).count(), std::cmp::Reverse(*x)))
        .unwrap_or(1)
}

/// Members without a molecular ion: between two of the chain at even steps, then beyond its ends while a peak sits where the series goes on.
fn grow(peaks: &[Peak], chain: &[(usize, u32)]) -> Vec<(usize, u32)> {
    let step = step_of(chain);
    let mut used = vec![false; peaks.len()];
    for &(i, _) in chain {
        used[i] = true;
    }
    let mut out = chain.to_vec();
    for w in chain.windows(2) {
        let ((a, na), (b, nb)) = (w[0], w[1]);
        let k = (nb - na) / step;
        let gap = (peaks[b].rt - peaks[a].rt) / f64::from(k.max(1));
        for j in 1..k {
            let want = peaks[a].rt + gap * f64::from(j);
            if let Some(i) = nearest(peaks, &used, want, 0.4 * gap) {
                used[i] = true;
                out.push((i, na + j * step));
            }
        }
    }
    crate::sortc::slice_by_key(&mut out, |&(_, n)| n);
    for up in [true, false] {
        loop {
            let len = out.len();
            let (last, prev, before) = if up {
                (out[len - 1], out[len - 2], out.get(len.wrapping_sub(3)))
            } else {
                (out[0], out[1], out.get(2))
            };
            let link = |x: (usize, u32), y: (usize, u32)| {
                ((peaks[x.0].rt - peaks[y.0].rt) / (f64::from(x.1) - f64::from(y.1))).abs()
            };
            let r = link(last, prev);
            let trend = before.map_or(1.0, |&h| (r / link(prev, h)).clamp(0.85, 1.2));
            let width = r * trend * f64::from(step);
            let found = [1u32, 2].into_iter().find_map(|skip| {
                let d = width * f64::from(skip);
                let want = peaks[last.0].rt + if up { d } else { -d };
                let n = if up {
                    Some(last.1 + skip * step)
                } else {
                    last.1.checked_sub(skip * step).filter(|&n| n > 0)
                }?;
                nearest(peaks, &used, want, 0.35 * width).map(|i| (i, n))
            });
            let Some(f) = found else { break };
            used[f.0] = true;
            out.insert(if up { len } else { 0 }, f);
        }
    }
    out
}

/// No molecular ion anywhere: the peaks in time order, one of each close pair (the taller), numbered from `first`.
fn by_position(peaks: &[Peak], first: u32) -> Vec<(usize, u32)> {
    let mut gaps: Vec<f64> = peaks.windows(2).map(|w| w[1].rt - w[0].rt).collect();
    crate::sortc::slice_by(&mut gaps, f64::total_cmp);
    let close = 0.4 * gaps.get(gaps.len() / 2).copied().unwrap_or(0.0);
    let mut keep: Vec<usize> = Vec::new();
    for i in 0..peaks.len() {
        match keep.last_mut() {
            Some(k) if peaks[i].rt - peaks[*k].rt < close => {
                if peaks[i].height > peaks[*k].height {
                    *k = i;
                }
            }
            _ => keep.push(i),
        }
    }
    keep.into_iter().zip(first..).collect()
}

/// The series among `candidates`. `first` is the carbon number of its first alkane when the user says it; else the molecular ions decide.
pub fn find(
    candidates: &[Candidate],
    first: Option<u32>,
    method: Method,
    t0: Option<f64>,
) -> Result<Found> {
    let seen_ions = || {
        candidates
            .iter()
            .flat_map(|c| &c.ions)
            .filter(|i| i.1 > 0.0)
    };
    let test = if seen_ions().all(|i| i.0 > SCAN_FLOOR) {
        alkane_like_above_57
    } else {
        alkane_like
    };
    let mut like: Vec<&Candidate> = candidates.iter().filter(|c| test(&c.ions)).collect();
    let top = like.iter().fold(0.0, |a, c| f64::max(a, c.height));
    like.retain(|c| c.height >= 0.01 * top);
    crate::sortc::slice_by(&mut like, |a, b| a.rt.total_cmp(&b.rt));
    let peaks: Vec<Peak> = like
        .iter()
        .map(|c| Peak {
            rt: c.rt,
            height: c.height,
            vote: molecular_carbons(&c.ions),
        })
        .collect();
    let none = || Error::new("err.ri.noSeries").with("found", peaks.len());
    let chain = chain(&peaks);
    let mut members = if chain.len() >= 2 {
        grow(&peaks, &chain)
    } else {
        let Some(first) = first else {
            return Err(if peaks.len() < MIN_MEMBERS {
                none()
            } else {
                Error::new("err.ri.noCarbon")
            });
        };
        by_position(&peaks, first)
    };
    if members.len() < MIN_MEMBERS {
        return Err(none());
    }
    // whether the molecular ion agrees with the place, before a renumbering by the user
    let seen: Vec<bool> = members
        .iter()
        .map(|&(i, n)| peaks[i].vote == Some(n))
        .collect();
    if let Some(first) = first {
        let from = members[0].1;
        for m in &mut members {
            m.1 = m.1 - from + first;
        }
    }
    let used: Vec<usize> = members.iter().map(|m| m.0).collect();
    let left_out = (0..peaks.len())
        .filter(|i| !used.contains(i))
        .map(|i| peaks[i].rt)
        .collect();
    let members = members
        .into_iter()
        .zip(seen)
        .map(|((i, carbons), molecular_ion)| Member {
            carbons,
            rt: peaks[i].rt,
            molecular_ion,
        })
        .collect();
    Ok(Found {
        ladder: Ladder::new(method, t0, members)?,
        left_out,
    })
}

#[cfg(test)]
#[path = "ri_find_tests.rs"]
mod tests;
