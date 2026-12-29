//! Bank of model curves on a fixed vector of times and the least-squares search over it (port of `kinetics.fit_chain`).
//! Every row is one parameter set of one model; the curve is stored as its square root (the variance-stabilising scale of the fit).

/// Parameter grid of the rate constants, 1/min: `np.geomspace(0.003, 3.0, 28)`.
pub fn grid() -> Vec<f64> {
    const N: usize = 28;
    let (a, b) = (libm::log10(0.003), libm::log10(3.0));
    (0..N)
        .map(|i| match i {
            0 => 0.003,
            _ if i == N - 1 => 3.0,
            _ => libm::pow(10.0, a + (b - a) * i as f64 / (N - 1) as f64),
        })
        .collect()
}

/// The grid of a series: `grid()` continued with its own ratio down to a constant whose fall over the whole series is `SLOWEST` and up to one that is over
/// after the shortest interval (`FASTEST`). A series of minutes keeps `grid()`; one of days has constants far under 0.003 1/min and one of seconds far over 3.
pub fn grid_for(times: &[f64]) -> Vec<f64> {
    const SLOWEST: f64 = 0.1;
    const FASTEST: f64 = 5.0;
    let mut g = grid();
    let mut s = times.to_vec();
    crate::sortc::by(&mut s, f64::total_cmp);
    let (Some(first), Some(last)) = (s.first(), s.last()) else {
        return g;
    };
    let span = last - first;
    let step = s
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|d| *d > 1e-6 * span)
        .fold(span, f64::min);
    if span.is_nan() || span <= 0.0 {
        return g;
    }
    let ratio = g[1] / g[0];
    let mut low = Vec::new();
    let mut k = g[0];
    while k > SLOWEST / span {
        k /= ratio;
        low.push(k);
    }
    let mut k = g[g.len() - 1];
    while k < FASTEST / step {
        k *= ratio;
        g.push(k);
    }
    low.reverse();
    low.extend(g);
    low
}

/// `AICc` of a fit with sum of squares `sse` on `n` points and `k` parameters (the scale included).
pub fn aicc(sse: f64, n: usize, k: usize) -> f64 {
    let (n, k) = (n as f64, k as f64);
    n * libm::log(sse.max(1e-300) / n) + 2.0 * k + 2.0 * k * (k + 1.0) / (n - k - 1.0).max(1.0)
}

/// The columns of `y` that are points of the course. A NaN is a file that says nothing of the peak (it ends before it): no point, and never an area of 0.
pub fn known(y: &[f64]) -> Vec<usize> {
    (0..y.len()).filter(|&j| !y[j].is_nan()).collect()
}

/// One parameter set: `group` is the model it belongs to, `p` the first `np` rate constants.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub group: u8,
    pub p: [f64; 3],
}

/// Best row of a model on a set of columns: its index, the sum of squares and the scale (in the normalised square-root space).
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub row: usize,
    pub sse: f64,
    pub scale: f64,
}

pub struct Bank {
    pub rows: Vec<Row>,
    s: Vec<f64>,
    t: usize,
}

impl Bank {
    /// `curve(row, time)` is the concentration of the product in the model of that row.
    pub fn new(rows: Vec<Row>, t: usize, curve: impl Fn(&Row, usize) -> f64) -> Bank {
        let mut s = Vec::with_capacity(rows.len() * t);
        for r in &rows {
            s.extend((0..t).map(|j| curve(r, j).max(0.0).sqrt()));
        }
        Bank { rows, s, t }
    }

    pub fn n_times(&self) -> usize {
        self.t
    }

    /// Square-root normalised data on the columns `cols`: `sqrt(y / max y)` and the maximum.
    pub fn normalise(y: &[f64], cols: &[usize]) -> (Vec<f64>, f64) {
        let ymax = cols.iter().fold(0.0f64, |m, &j| m.max(y[j])).max(1e-300);
        (
            cols.iter()
                .map(|&j| (y[j] / ymax).max(0.0).sqrt())
                .collect(),
            ymax,
        )
    }

    /// `(max, sum of squares, sum of products with yt)` of row `i` on `cols`. Short courses get a fixed bound (the leave-one-out draws too), and every sum
    /// runs in draw order, repeats included.
    #[inline(always)]
    fn moments(&self, i: usize, cols: &[usize], yt: &[f64], whole: bool) -> (f64, f64, f64) {
        let s = &self.s[i * self.t..(i + 1) * self.t];
        let (mut smax, mut ss, mut sy) = (0.0f64, 0.0f64, 0.0f64);
        let mut add = |v: f64, w: f64| {
            smax = smax.max(v);
            ss += v * v;
            sy += v * w;
        };
        let mut short = |n: usize| {
            for k in 0..n {
                add(s[cols[k]], yt[k]);
            }
        };
        match cols.len() {
            4 => short(4),
            5 => short(5),
            6 => short(6),
            7 => short(7),
            8 => short(8),
            _ if whole => {
                for (&v, &w) in s.iter().zip(yt) {
                    add(v, w);
                }
            }
            _ => {
                for (k, &j) in cols.iter().enumerate() {
                    add(s[j], yt[k]);
                }
            }
        }
        (smax, ss, sy)
    }

    /// `moments` of the four rows from `i` at once: the sums of one row are those of `moments`, in the same order, and the four chains run side by side.
    #[inline(always)]
    fn moments4(&self, i: usize, cols: &[usize], yt: &[f64], n: usize) -> [(f64, f64, f64); 4] {
        let rows: [&[f64]; 4] =
            std::array::from_fn(|q| &self.s[(i + q) * self.t..(i + q + 1) * self.t]);
        let (mut mx, mut ss, mut sy) = ([0.0f64; 4], [0.0f64; 4], [0.0f64; 4]);
        for k in 0..n {
            let (j, w) = (cols[k], yt[k]);
            for q in 0..4 {
                let v = rows[q][j];
                if v > mx[q] {
                    mx[q] = v;
                }
                ss[q] += v * v;
                sy[q] += v * w;
            }
        }
        std::array::from_fn(|q| (mx[q], ss[q], sy[q]))
    }

    /// The sum of squares of the row of the moments `(smax, ss, sy)`, with `yy` the sum of squares of the data.
    #[inline(always)]
    fn sse_of((smax, ss, sy): (f64, f64, f64), yy: f64) -> f64 {
        if smax > 0.0 {
            let gg = (ss / (smax * smax)).max(1e-300);
            let gy = sy / smax;
            yy - gy * gy / gg
        } else {
            yy
        }
    }

    /// For every group the row with the smallest sum of squares on `cols` (first on ties, like `np.argmin`); the scale is solved in closed form, for the
    /// row that wins only.
    pub fn fit_groups(&self, cols: &[usize], yt: &[f64], groups: usize) -> Vec<Option<Hit>> {
        let yy: f64 = yt.iter().map(|v| v * v).sum();
        let whole = cols.len() == self.t && cols.iter().enumerate().all(|(k, &j)| k == j);
        let mut best: Vec<Option<(usize, f64)>> = vec![None; groups];
        let mut take = |i: usize, sse: f64| {
            let slot = &mut best[self.rows[i].group as usize];
            if slot.is_none_or(|b| sse < b.1) {
                *slot = Some((i, sse));
            }
        };
        let mut i = 0;
        // four rows at a time, then the rest one by one; the rows are taken in order either way
        macro_rules! blocks {
            ($n:expr) => {
                while i + 4 <= self.rows.len() {
                    let m = self.moments4(i, cols, yt, $n);
                    for (q, m) in m.into_iter().enumerate() {
                        take(i + q, Self::sse_of(m, yy));
                    }
                    i += 4;
                }
            };
        }
        match cols.len() {
            4 => blocks!(4),
            5 => blocks!(5),
            6 => blocks!(6),
            7 => blocks!(7),
            8 => blocks!(8),
            n => blocks!(n),
        }
        while i < self.rows.len() {
            take(i, Self::sse_of(self.moments(i, cols, yt, whole), yy));
            i += 1;
        }
        best.into_iter()
            .map(|b| {
                b.map(|(row, sse)| {
                    let (smax, ss, sy) = self.moments(row, cols, yt, whole);
                    let scale = if smax > 0.0 {
                        sy / smax / (ss / (smax * smax)).max(1e-300)
                    } else {
                        0.0
                    };
                    Hit { row, sse, scale }
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The search of `fit_groups` as one row at a time, with its scale solved for every row: the answer the blocks of four must give bit for bit.
    fn one_by_one(b: &Bank, cols: &[usize], yt: &[f64], groups: usize) -> Vec<Option<Hit>> {
        let yy: f64 = yt.iter().map(|v| v * v).sum();
        let mut best: Vec<Option<Hit>> = vec![None; groups];
        for (i, r) in b.rows.iter().enumerate() {
            let s = &b.s[i * b.t..(i + 1) * b.t];
            let (mut smax, mut ss, mut sy) = (0.0f64, 0.0f64, 0.0f64);
            for (k, &j) in cols.iter().enumerate() {
                smax = smax.max(s[j]);
                ss += s[j] * s[j];
                sy += s[j] * yt[k];
            }
            let hit = if smax > 0.0 {
                let gg = (ss / (smax * smax)).max(1e-300);
                let gy = sy / smax;
                Hit {
                    row: i,
                    sse: yy - gy * gy / gg,
                    scale: gy / gg,
                }
            } else {
                Hit {
                    row: i,
                    sse: yy,
                    scale: 0.0,
                }
            };
            let slot = &mut best[r.group as usize];
            if slot.is_none_or(|h| hit.sse < h.sse) {
                *slot = Some(hit);
            }
        }
        best
    }

    #[test]
    fn blocks_of_four_rows_give_the_hits_of_one_row_at_a_time() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1u64 << 53) as f64
        };
        let t = 9;
        for n_rows in [1, 3, 4, 7, 8, 13, 30] {
            let rows: Vec<Row> = (0..n_rows)
                .map(|i| Row {
                    group: (i % 3) as u8,
                    p: [i as f64, 0.0, 0.0],
                })
                .collect();
            // some rows are all zero, some repeat another row (ties)
            let mut vals: Vec<Vec<f64>> = (0..n_rows)
                .map(|_| (0..t).map(|_| next() * 5.0).collect())
                .collect();
            if n_rows > 2 {
                vals[1] = vec![0.0; t];
                vals[2] = vals[0].clone();
            }
            let b = Bank::new(rows, t, |r, j| vals[r.p[0] as usize][j]);
            for len in 3..=12 {
                for _ in 0..20 {
                    let cols: Vec<usize> = (0..len)
                        .map(|k| {
                            if len <= t && next() < 0.5 {
                                k
                            } else {
                                (next() * t as f64) as usize % t
                            }
                        })
                        .collect();
                    let y: Vec<f64> = (0..t).map(|_| next() * 3.0).collect();
                    let (yt, _) = Bank::normalise(&y, &cols);
                    let got = b.fit_groups(&cols, &yt, 3);
                    let want = one_by_one(&b, &cols, &yt, 3);
                    for (g, w) in got.iter().zip(&want) {
                        let same = match (g, w) {
                            (Some(g), Some(w)) => {
                                g.row == w.row
                                    && g.sse.to_bits() == w.sse.to_bits()
                                    && g.scale.to_bits() == w.scale.to_bits()
                            }
                            (None, None) => true,
                            _ => false,
                        };
                        assert!(same, "{n_rows} rows, {len} columns: {g:?} vs {w:?}");
                    }
                }
            }
        }
    }
}
