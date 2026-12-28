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

    /// For every group the row with the smallest sum of squares on `cols` (first on ties, like `np.argmin`); the scale is solved in closed form.
    pub fn fit_groups(&self, cols: &[usize], yt: &[f64], groups: usize) -> Vec<Option<Hit>> {
        let yy: f64 = yt.iter().map(|v| v * v).sum();
        let whole = cols.len() == self.t && cols.iter().enumerate().all(|(k, &j)| k == j);
        let mut best: Vec<Option<Hit>> = vec![None; groups];
        for (i, r) in self.rows.iter().enumerate() {
            let s = &self.s[i * self.t..(i + 1) * self.t];
            let (mut smax, mut ss, mut sy) = (0.0f64, 0.0f64, 0.0f64);
            let mut add = |v: f64, w: f64| {
                smax = smax.max(v);
                ss += v * v;
                sy += v * w;
            };
            // Give the compiler a fixed bound for short courses, including the
            // leave-one-out draws. Accumulate in draw order even for repeats.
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
            if slot.is_none_or(|b| hit.sse < b.sse) {
                *slot = Some(hit);
            }
        }
        best
    }
}
