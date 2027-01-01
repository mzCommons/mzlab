//! Where the series of one remainder class begin and end along the KMD axis. A series is a run of ions no wider than the window
//! (2 x tolerance). Where close ions go on for longer than that, the runs are chosen together, not from the lowest KMD up.

use super::units::gcd;
use super::{series_of, KmdRow, Series, Unit};

/// Cost of one ion left out of every series.
const LEFT_OUT: f64 = 0.55;
/// Cost of a cut between two neighbouring ions, however far apart.
const CUT: f64 = 0.1;
/// Weight of the close pairs that a cut separates (times the square root of their number).
const NEAR: f64 = 0.3;

/// The cost of a cut before each ion of `x` (sorted KMD). A pair of ions on the two sides counts from 1 (same KMD) down to 0 (`near` apart).
fn cut_costs(x: &[f64], near: f64) -> Vec<f64> {
    // millionths of a pair: integers, so the running sum is exact
    let mut diff = vec![0i64; x.len() + 1];
    for a in 0..x.len() {
        for b in a + 1..x.len() {
            let d = x[b] - x[a];
            if d >= near {
                break;
            }
            let w = ((1.0 - d / near) * 1e6) as i64;
            diff[a + 1] += w;
            diff[b + 1] -= w;
        }
    }
    let mut pairs = 0;
    diff[..x.len()]
        .iter()
        .map(|d| {
            pairs += d;
            CUT + NEAR * (pairs as f64 * 1e-6).sqrt()
        })
        .collect()
}

/// The series of one remainder class (`cls` sorted by KMD): the runs no wider than `width`, each with `min` distinct nominal masses, that
/// together cost least. An ion in no run costs `LEFT_OUT` and a cut costs more the more close ions it separates, so a long chain of ions is
/// cut where it is thinnest, and a stray ion at one end stays out instead of splitting a group. The ions of a run whose steps are those
/// of a charge below `z` count as left out; the caller drops that run. Returned with the lowest KMD of each.
pub(super) fn windows_of(
    cls: &[usize],
    rows: &[KmdRow],
    u: &Unit,
    width: f64,
    min: usize,
    z: usize,
) -> Vec<(f64, Series)> {
    let n = cls.len();
    let x: Vec<f64> = cls.iter().map(|&k| rows[k].kmd).collect();
    let cost = cut_costs(&x, width / 3.0);
    // best[i][e]: the lowest cost of the first i ions, e = 1 when ion i - 1 ends a run. start[i] and from[i]: where that run
    // begins and the e before it.
    let mut best = vec![[f64::INFINITY; 2]; n + 1];
    let mut from = vec![[0usize; 2]; n + 1];
    let mut start = vec![0usize; n + 1];
    best[0][0] = 0.0;
    let mut seen: Vec<f64> = Vec::new();
    for i in 0..n {
        // ion i is left out
        for e in 0..2 {
            let v = best[i][e] + LEFT_OUT + if e == 1 { cost[i] } else { 0.0 };
            if v < best[i + 1][0] {
                best[i + 1][0] = v;
                from[i + 1][0] = e;
            }
        }
        // a run begins at ion i
        let e = usize::from(best[i][1] < best[i][0]);
        let v = best[i][e] + if i > 0 { cost[i] } else { 0.0 };
        seen.clear();
        // 1 when the steps of the run so far are those of charge z
        let mut common = z as u64;
        for j in i..n {
            if x[j] - x[i] > width {
                break;
            }
            let nk = rows[cls[j]].nkm;
            if seen.len() < min && !seen.contains(&nk) {
                seen.push(nk);
            }
            common = gcd(
                common,
                ((nk - rows[cls[i]].nkm).abs() / u.nominal).round() as u64,
            );
            let mut total = v;
            if common != 1 {
                // a hair under leaving the ions out, so the run is still counted as one of a lower charge
                total += (j + 1 - i) as f64 * LEFT_OUT - 1e-6;
            }
            if seen.len() >= min && total < best[j + 1][1] - 1e-9 {
                best[j + 1][1] = total;
                from[j + 1][1] = e;
                start[j + 1] = i;
            }
        }
    }
    let mut out = Vec::new();
    let (mut i, mut e) = (n, usize::from(best[n][1] < best[n][0]));
    while i > 0 {
        let first = if e == 1 { start[i] } else { i - 1 };
        if let Some(s) = (e == 1)
            .then(|| series_of(&cls[first..i], rows, u, 0, min))
            .flatten()
        {
            out.push((x[first], s));
        }
        e = from[i][e];
        i = first;
    }
    out.reverse();
    out
}
