//! Which peak of a trace belongs to the cell being filled. Two rows can share an m/z (isomers): the window of one often reaches the peak, or the tail of
//! the peak, of the other. A cell takes a maximum of its own only: not a peak another row already holds in this file,
//! not a peak that lies nearer to where another empty row (or another ion of a family) expects its own. What it takes ends at the valley towards them.

use crate::axis::half;
use crate::sortc;
use crate::table::{Aligned, CELL_ABSENT};

/// Two apexes closer than this (minutes) are one peak: a row split in two by its m/z still reads its own signal.
pub(super) const SAME_PEAK: f64 = 0.03;
/// Two maxima are two peaks when the valley between them is lower than this fraction of the lower one (`ResolveParams::valley_frac`).
pub(super) const VALLEY: f64 = 0.5;

/// Another ion with the m/z of the row: where its peak is in this file (`held`), or where it is expected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rival {
    pub rt: f64,
    pub held: bool,
}

/// The ions of the table by m/z with their place in one file.
pub(crate) struct Rivals {
    /// (m/z, row, place), by m/z.
    ions: Vec<(f64, usize, Rival)>,
}

impl Rivals {
    /// `centre(row)`: where the row is expected in `file`; `place(rt)`: the RT in `file` of a reference RT (the members of a family carry no cells).
    pub fn new(
        al: &Aligned,
        file: usize,
        centre: impl Fn(usize) -> Option<f64>,
        place: impl Fn(f64) -> f64,
    ) -> Rivals {
        let mut ions = Vec::with_capacity(al.len().max(al.member_mz.len()));
        for row in 0..al.len() {
            let cell = row * al.n_files + file;
            let held = al.state[cell] != CELL_ABSENT && !al.apex_rt[cell].is_nan();
            let rt = if held {
                Some(f64::from(al.apex_rt[cell]))
            } else {
                centre(row)
            };
            if let Some(rt) = rt {
                ions.push((al.mz[row], row, Rival { rt, held }));
            }
            if al.member_start.len() == al.len() + 1 {
                // the first member is the reference ion, the row itself
                let (a, z) = (
                    al.member_start[row] as usize,
                    al.member_start[row + 1] as usize,
                );
                for m in a + 1..z {
                    let rt = place(f64::from(al.member_rt[m]));
                    ions.push((al.member_mz[m], row, Rival { rt, held: false }));
                }
            }
        }
        sortc::any_by(&mut ions, |a, b| {
            a.0.total_cmp(&b.0)
                .then(a.1.cmp(&b.1))
                .then(a.2.rt.total_cmp(&b.2.rt))
        });
        Rivals { ions }
    }

    /// The other ions within `tol` of `mz` whose peak is not where `row` expects its own (`centre`), into `out`.
    pub fn of(&self, row: usize, mz: f64, centre: f64, tol: f64, out: &mut Vec<Rival>) {
        out.clear();
        let h = half(mz, tol);
        let from = self.ions.partition_point(|x| x.0 < mz - h);
        out.extend(
            self.ions[from..]
                .iter()
                .take_while(|x| x.0 <= mz + h)
                .filter(|x| x.1 != row && (x.2.rt - centre).abs() > SAME_PEAK)
                .map(|x| x.2),
        );
    }
}

/// Lowest point of `x` between `a` and `b` (the first one if several).
fn valley(x: &[f64], a: usize, b: usize) -> usize {
    let (a, b) = (a.min(b), a.max(b));
    (a..=b).fold(a, |m, i| if x[i] < x[m] { i } else { m })
}

/// Whether no valley parts the maxima `a` and `b`.
fn joined(x: &[f64], a: usize, b: usize) -> bool {
    x[valley(x, a, b)] >= VALLEY * x[a].min(x[b])
}

/// The top of the peak that the point `j` stands on: from a flank it moves to the higher points reached before the trace falls to half of where it is.
fn top_of(x: &[f64], mut j: usize) -> usize {
    let climb = |j: usize, path: &mut dyn Iterator<Item = usize>| {
        path.take_while(|&i| x[i] >= VALLEY * x[j])
            .find(|&i| x[i] > x[j])
    };
    while let Some(up) = climb(j, &mut (0..j).rev()).or_else(|| climb(j, &mut (j + 1..x.len()))) {
        j = up;
    }
    j
}

/// The index of the time nearest to `at`.
fn nearest(rt: &[f64], at: f64) -> usize {
    let k = rt.partition_point(|&t| t < at).min(rt.len() - 1);
    if k > 0 && at - rt[k - 1] < rt[k] - at {
        k - 1
    } else {
        k
    }
}

/// The points a peak may reach (inclusive): up to the valley towards the peaks others hold, and towards a higher peak that no row holds.
fn reach(x: &[f64], apex: usize, held: &[usize]) -> (usize, usize) {
    let (mut lo, mut hi) = (0, x.len() - 1);
    for &h in held {
        if h < apex {
            lo = lo.max(valley(x, h, apex));
        } else {
            hi = hi.min(valley(x, apex, h));
        }
    }
    if let Some(h) = (lo..apex).rev().find(|&i| x[i] > x[apex]) {
        lo = valley(x, h, apex);
    }
    if let Some(h) = (apex + 1..=hi).find(|&i| x[i] > x[apex]) {
        hi = valley(x, apex, h);
    }
    (lo, hi)
}

/// The top of the highest peak seen in `x[a0..a1]` that is the cell's own, with the points it may reach (inclusive). `rt` (minutes) is aligned with `x`, `centre` is
/// where the peak is expected. `None`: no signal, or only that of others.
pub(super) fn own_apex(
    x: &[f64],
    rt: &[f64],
    (a0, a1): (usize, usize),
    centre: f64,
    rivals: &[Rival],
) -> Option<(usize, usize, usize)> {
    let last = x.len() - 1;
    let is_top = |j: usize| (j == 0 || x[j] > x[j - 1]) && (j == last || x[j] >= x[j + 1]);
    // the edges of the window count too: the peak may stand just outside it
    let mut seen: Vec<usize> = (a0..a1)
        .filter(|&j| x[j] > 0.0 && (is_top(j) || j == a0 || j + 1 == a1))
        .collect();
    sortc::by(&mut seen, |&a, &b| x[b].total_cmp(&x[a]));
    let held: Vec<usize> = rivals
        .iter()
        .filter(|r| r.held && r.rt >= rt[0] && r.rt <= rt[last])
        .map(|r| nearest(rt, r.rt))
        .collect();
    let own = |j: usize| {
        !held.iter().any(|&h| joined(x, j, h))
            && !rivals
                .iter()
                .any(|r| !r.held && (rt[j] - r.rt).abs() < (rt[j] - centre).abs())
    };
    let apex = seen.into_iter().map(|j| top_of(x, j)).find(|&j| own(j))?;
    let (lo, hi) = reach(x, apex, &held);
    Some((apex, lo, hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scans every 0.01 min with a peak (time, height) of 0.03 min of sigma each.
    fn trace(peaks: &[(f64, f64)]) -> (Vec<f64>, Vec<f64>) {
        let rt: Vec<f64> = (0..200).map(|i| i as f64 * 0.01).collect();
        let at = |t: f64| {
            let one = |&(c, h): &(f64, f64)| h * libm::exp(-0.5 * ((t - c) / 0.03).powi(2));
            peaks.iter().map(one).sum()
        };
        (rt.iter().map(|&t| at(t)).collect(), rt)
    }

    /// The window of a row expected at 1.0 min reaches 0.25 min on both sides.
    fn own(peaks: &[(f64, f64)], rivals: &[Rival]) -> Option<(usize, usize, usize)> {
        let (x, rt) = trace(peaks);
        own_apex(&x, &rt, (75, 126), 1.0, rivals)
    }

    #[test]
    fn the_peak_of_a_neighbour_is_not_taken() {
        for held in [true, false] {
            assert_eq!(own(&[(1.2, 1e6)], &[Rival { rt: 1.2, held }]), None);
        }
        // both present: the own one, up to the valley
        let both = own(
            &[(1.0, 1e5), (1.2, 1e6)],
            &[Rival {
                rt: 1.2,
                held: true,
            }],
        );
        let (apex, lo, hi) = both.unwrap();
        assert_eq!((apex, lo), (100, 0));
        assert!((105..115).contains(&hi), "{hi}");
    }

    #[test]
    fn a_drifted_peak_with_no_rival_is_taken_whole() {
        assert_eq!(own(&[(1.28, 1e6)], &[]), Some((128, 0, 199)));
    }
}
