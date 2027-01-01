//! One compound whose RT drifted between files is cut in two rows (`join_gap`). Two rows of one m/z that no file detects both are joined after
//! the gap filling, unless the trace of some file shows two apexes between them: then they are two compounds and stay two rows.

use crate::recipe::Recipe;
use crate::sortc;
use crate::table::{Aligned, CELL_DETECTED};

/// Smallest ratio of the median areas of two rows that may be one compound: a far weaker row is noise, not the rest of a drifting peak.
const AREA_RATIO: f64 = 0.05;
/// An apex counts when it reaches this share of the tallest point of the window.
const APEX_SHARE: f64 = 0.1;

/// Rows (a, b) of one m/z (within `ppm`), at most `gap` minutes apart, that no file detects both. Read from m/z, RT and cell states only, so
/// that the filling of one file and the join find the same pairs.
pub(crate) fn pairs(al: &Aligned, gap: f64, ppm: f64) -> Vec<(u32, u32)> {
    if gap.is_nan() || gap <= 0.0 || !al.q3.is_empty() {
        return Vec::new();
    }
    let nf = al.n_files;
    let seen = |r: usize, k: usize| al.state[r * nf + k] == CELL_DETECTED;
    let mut by_mz: Vec<u32> = (0..al.len() as u32).collect();
    sortc::by(&mut by_mz, |&a, &b| {
        al.mz[a as usize]
            .total_cmp(&al.mz[b as usize])
            .then(a.cmp(&b))
    });
    let mut out = Vec::new();
    for (i, &a) in by_mz.iter().enumerate() {
        let a = a as usize;
        for &b in &by_mz[i + 1..] {
            let b = b as usize;
            if al.mz[b] - al.mz[a] > al.mz[a] * ppm * 1e-6 {
                break;
            }
            if (al.rt[a] - al.rt[b]).abs() <= gap && !(0..nf).any(|k| seen(a, k) && seen(b, k)) {
                out.push((a as u32, b as u32));
            }
        }
    }
    out
}

/// Whether the trace has two apexes: two maxima, each at least `floor` and `APEX_SHARE` of the tallest, with a valley under half of both.
pub(crate) fn two_apexes(y: &[f64], floor: f64) -> bool {
    let n = y.len();
    // three-point mean: one empty scan inside a peak is not a valley
    let at = |i: usize| (y[i.saturating_sub(1)] + y[i] + y[(i + 1).min(n - 1)]) / 3.0;
    let top = (0..n).map(at).fold(0.0, f64::max);
    let least = floor.max(APEX_SHARE * top);
    let (mut apexes, mut rising, mut high, mut low) = (0, true, 0.0f64, 0.0f64);
    for v in (0..n).map(at) {
        if rising {
            if v > high {
                high = v;
            } else if v < 0.5 * high && high >= least {
                apexes += 1;
                rising = false;
                low = v;
            }
        } else if v < low {
            low = v;
        } else if v >= least && low < 0.5 * v {
            rising = true;
            high = v;
        }
    }
    apexes + usize::from(rising && high >= least) >= 2
}

/// `join` with the gap of the recipe, only where the filling read the traces between the two rows.
pub(crate) fn join_filled(al: &mut Aligned, r: &Recipe) {
    if r.fill_gaps
        && r.peak_finder.is_none()
        && let Some(gap) = r.align.ion.join_gap
    {
        join(al, gap, r.align.ion.ppm);
    }
}

/// Joins the pairs that no file showed as two apexes (`al.apart`), the closest first; returns how many rows went.
pub(crate) fn join(al: &mut Aligned, gap: f64, ppm: f64) -> usize {
    let mut apart = std::mem::take(&mut al.apart);
    sortc::ord(&mut apart);
    let mut list = pairs(al, gap, ppm);
    let nf = al.n_files;
    let detected = |al: &Aligned, r: usize, k: usize| al.state[r * nf + k] == CELL_DETECTED;
    let median = |r: usize| {
        let mut v: Vec<f64> = (0..nf)
            .filter(|&k| detected(al, r, k))
            .map(|k| al.area[r * nf + k])
            .collect();
        sortc::by(&mut v, f64::total_cmp);
        if v.is_empty() {
            0.0
        } else {
            (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0
        }
    };
    list.retain(|&(a, b)| {
        let (x, y) = (median(a as usize), median(b as usize));
        x.min(y) >= AREA_RATIO * x.max(y)
    });
    sortc::by(&mut list, |p, q| {
        let d = |p: &(u32, u32)| (al.rt[p.0 as usize] - al.rt[p.1 as usize]).abs();
        d(p).total_cmp(&d(q)).then(p.cmp(q))
    });
    // rows of each group, under its first row
    let mut root: Vec<u32> = (0..al.len() as u32).collect();
    let mut group: Vec<Vec<u32>> = (0..al.len() as u32).map(|r| vec![r]).collect();
    let mut gone = 0;
    for (a, b) in list {
        let (x, y) = (root[a as usize] as usize, root[b as usize] as usize);
        if x == y {
            continue;
        }
        let clash = group[x].iter().any(|&p| {
            group[y].iter().any(|&q| {
                apart.binary_search(&(p.min(q), p.max(q))).is_ok()
                    || (0..nf).any(|k| detected(al, p as usize, k) && detected(al, q as usize, k))
            })
        });
        if clash {
            continue;
        }
        let moved = std::mem::take(&mut group[y]);
        for &r in &moved {
            root[r as usize] = x as u32;
        }
        group[x].extend(moved);
        gone += 1;
    }
    if gone > 0 {
        merge(al, &group);
    }
    gone
}

/// Writes each group into the row that most files detect (ties: the larger area, the first row) and removes the others.
fn merge(al: &mut Aligned, group: &[Vec<u32>]) {
    let nf = al.n_files;
    let mut keep = vec![false; al.len()];
    let mut members: Vec<Vec<u32>> = (0..al.len()).map(|_| Vec::new()).collect();
    for rows in group.iter().filter(|g| !g.is_empty()) {
        let weight = |r: u32| {
            let cells = (0..nf).filter(|&k| al.state[r as usize * nf + k] == CELL_DETECTED);
            cells.fold((0, 0.0), |(n, s), k| {
                (n + 1, s + al.area[r as usize * nf + k])
            })
        };
        let mut best = rows[0];
        for &r in &rows[1..] {
            let (x, y) = (weight(r), weight(best));
            if x.0 > y.0 || (x.0 == y.0 && x.1 > y.1) {
                best = r;
            }
        }
        let to = best as usize;
        keep[to] = true;
        for &r in rows.iter().filter(|&&r| r != best) {
            for k in 0..nf {
                let (from, at) = (r as usize * nf + k, to * nf + k);
                // a detected cell moves; where neither row detects the compound, the larger filled signal stays (NaN: not measured)
                let larger = al.area[from] > al.area[at] || al.area[at].is_nan();
                let take =
                    al.state[from] == CELL_DETECTED || (al.state[at] != CELL_DETECTED && larger);
                if take {
                    al.area[at] = al.area[from];
                    al.height[at] = al.height[from];
                    al.apex_rt[at] = al.apex_rt[from];
                    al.width[at] = al.width[from];
                    al.state[at] = al.state[from];
                    if !al.left.is_empty() {
                        al.left[at] = al.left[from];
                    }
                    if !al.snr.is_empty() {
                        al.snr[at] = al.snr[from];
                    }
                }
            }
        }
        members[to] = std::iter::once(best)
            .chain(rows.iter().copied().filter(|&r| r != best))
            .collect();
    }
    if !al.member_start.is_empty() {
        let (mut start, mut mz, mut rt, mut role) =
            (vec![0u32], Vec::new(), Vec::new(), Vec::new());
        for rows in &members {
            for &r in rows {
                let m = al.members(r as usize);
                mz.extend_from_slice(&al.member_mz[m.clone()]);
                rt.extend_from_slice(&al.member_rt[m.clone()]);
                role.extend_from_slice(&al.member_role[m]);
            }
            start.push(mz.len() as u32);
        }
        (al.member_start, al.member_mz, al.member_rt, al.member_role) = (start, mz, rt, role);
    }
    al.retain_rows(|_, r| keep[r]);
}

#[cfg(test)]
#[path = "driftjoin_tests.rs"]
mod tests;
