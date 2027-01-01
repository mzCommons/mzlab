//! One ion, one line. A mean spectrum of high-resolution scans is summed on fixed cells of 3 ppm; an ion whose centroid moves from scan to scan
//! crosses the border of a cell and came out as two or more lines, each with a part of its intensity. From the strongest line down, each line
//! joins the ion of a stronger one within the tolerance of the level (the tail of a wide scatter: up to two tolerances from its ion), unless
//! the scans show both at once: two ions the instrument resolves stay two lines. A line that touches two ions makes them one when it does not
//! fall under a tenth of the smaller one (the 10 % valley of resolving power): the two maxima of one drifting ion are not resolved.

/// Lines looked at on each side (3 ppm cells: enough for twice the 10 ppm of a Q-TOF).
const REACH: usize = 7;
/// The lowest bridge between two maxima of one ion, as a share of the smaller.
const VALLEY: f64 = 0.1;
/// Two maxima are made one only from this share of the strongest line up: below it the lines are noise, touching everywhere.
const FLOOR: f64 = 1e-3;

/// In how many scans each line is, and in how many of them one of the `REACH` lines before it is too.
#[derive(Default)]
pub(crate) struct Together {
    /// Per scan: the last line it was seen in, and a bit for each of the lines before that one (bit 0 = the last line itself).
    seen: Vec<(usize, u8)>,
    scans: Vec<u32>,
    shared: Vec<[u32; REACH]>,
}

impl Together {
    /// The scan at `pos` has a peak in line `k`; for one scan the lines come in increasing order.
    pub(crate) fn see(&mut self, pos: usize, k: usize) {
        if self.seen.len() <= pos {
            self.seen.resize(pos + 1, (0, 0));
        }
        if self.scans.len() <= k {
            self.scans.resize(k + 1, 0);
            self.shared.resize(k + 1, [0; REACH]);
        }
        let (last, bits) = self.seen[pos];
        if bits != 0 && last == k {
            return;
        }
        let before = if bits == 0 || k - last > REACH {
            0
        } else {
            (u32::from(bits) << (k - last)) as u8
        };
        for (d, n) in self.shared[k].iter_mut().enumerate() {
            *n += u32::from(before >> (d + 1) & 1);
        }
        self.scans[k] += 1;
        self.seen[pos] = (k, before | 1);
    }

    /// Whether lines `a` < `b` are two ions: at least half of the scans of the rarer one hold both.
    fn apart(&self, a: usize, b: usize) -> bool {
        let both = self.shared[b][b - a - 1];
        2 * both >= self.scans[a].min(self.scans[b])
    }

    /// Whether some line of one ring and some line of the other are seen together.
    fn together(&self, ring: &[usize], a: usize, b: usize) -> bool {
        let lines = |from| {
            std::iter::successors(Some(from), move |&i| Some(ring[i]).filter(|&n| n != from))
        };
        lines(a).any(|i| lines(b).any(|j| i.abs_diff(j) <= REACH && self.apart(i.min(j), i.max(j))))
    }

    /// The lines (in order of m/z) with the pieces of one ion joined: intensities added, m/z weighted by them.
    pub(crate) fn join(&self, mz: &[f64], y: &[f64], ppm: f64) -> (Vec<f64>, Vec<f64>) {
        let n = mz.len().min(self.scans.len());
        let mut order: Vec<usize> = (0..n).collect();
        crate::sortc::by(&mut order, |a, b| y[*b].total_cmp(&y[*a]).then(a.cmp(b)));
        let near = |a: usize, b: usize, tol: f64| {
            (mz[a] - mz[b]).abs() <= mz[b] * tol * 1e-6 && !self.apart(a.min(b), a.max(b))
        };
        // the line of the ion each line belongs to, once it has one
        let mut ion: Vec<Option<usize>> = vec![None; n];
        // ions made one: the top each top now belongs to, and the lines of each ion as a ring
        let mut owner: Vec<usize> = (0..n).collect();
        let mut ring: Vec<usize> = (0..n).collect();
        let floor = order.first().map_or(0.0, |&k| y[k]) * FLOOR;
        for &k in &order {
            let mut best: Option<(f64, usize)> = None;
            let mut touched = [None; 2 * REACH + 1];
            for j in k.saturating_sub(REACH)..(k + REACH + 1).min(n) {
                let Some(top) = ion[j] else {
                    continue;
                };
                if !near(k, j, ppm) {
                    continue;
                }
                touched[j + REACH - k] = Some(top);
                let d = (mz[j] - mz[k]).abs();
                if top.abs_diff(k) <= REACH
                    && best.is_none_or(|b| d < b.0)
                    && near(k, top, 2.0 * ppm)
                {
                    best = Some((d, top));
                }
            }
            let top = best.map_or(k, |b| b.1);
            ion[k] = Some(top);
            if top == k {
                continue;
            }
            let mine = root(&mut owner, top);
            ring.swap(k, mine);
            for other in touched.into_iter().flatten() {
                let (a, b) = (root(&mut owner, top), root(&mut owner, other));
                let (a, b) = if (y[b], a) > (y[a], b) {
                    (b, a)
                } else {
                    (a, b)
                };
                if a != b
                    && y[b] >= floor
                    && y[k] >= VALLEY * y[b]
                    && (mz[a] - mz[b]).abs() <= mz[b] * 3.0 * ppm * 1e-6
                    && !self.together(&ring, a, b)
                {
                    owner[b] = a;
                    ring.swap(a, b);
                }
            }
        }
        let mut sums: Vec<(f64, f64)> = vec![(0.0, 0.0); n];
        let mut tops = Vec::with_capacity(n);
        for k in order {
            let top = root(&mut owner, ion[k].unwrap_or(k));
            if top == k {
                tops.push(k);
            }
            sums[top].0 += y[k];
            sums[top].1 += y[k] * mz[k];
        }
        let mut lines: Vec<(f64, f64)> = Vec::with_capacity(tops.len());
        for k in tops {
            let (sum, moment) = sums[k];
            // a line alone keeps its m/z as it is
            lines.push((if sum == y[k] { mz[k] } else { moment / sum }, sum));
        }
        crate::sortc::by(&mut lines, |a, b| a.0.total_cmp(&b.0));
        lines.into_iter().unzip()
    }
}

/// The top an ion now belongs to.
fn root(owner: &mut [usize], mut i: usize) -> usize {
    while owner[i] != i {
        owner[i] = owner[owner[i]];
        i = owner[i];
    }
    i
}

#[cfg(test)]
#[path = "linejoin_tests.rs"]
mod tests;
