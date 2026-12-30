//! Correlation of two rows of a per-ion table (the metaCorrelate idea of mzmine and the `groupFWHM`/`groupCorr` of CAMERA, Kuhl et al. 2011,
//! doi:10.1021/ac202450g), from the table alone: same RT, apexes within a share of the peak width in the files that detect both, and heights that
//! rise and fall together over the files (Pearson).

use super::net::{Masses, Union};
use super::Params;
use crate::table::{Aligned, CELL_DETECTED, CELL_FILLED, CELL_TARGETED};

/// Evidence that two rows are one compound: `r` = Pearson of the heights (NaN when not tested: too few shared files or no spread).
#[derive(Debug, Clone, Copy)]
pub struct Corr {
    pub a: usize,
    pub b: usize,
    pub r: f64,
}

pub(crate) fn measured(t: &Aligned, c: usize) -> bool {
    matches!(t.state[c], CELL_DETECTED | CELL_TARGETED | CELL_FILLED) && t.height[c] > 0.0
}

/// Pearson of `x` and `y`; NaN when one of them has no spread.
pub(crate) fn pearson(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (a, b) in x.iter().zip(y) {
        sxy += (a - mx) * (b - my);
        sxx += (a - mx) * (a - mx);
        syy += (b - my) * (b - my);
    }
    // a spread below 1e-6 of the mean is a constant level: no evidence either way
    if sxx <= (1e-6 * mx).powi(2) * n || syy <= (1e-6 * my).powi(2) * n {
        return f64::NAN;
    }
    sxy / (sxx * syy).sqrt()
}

/// Compact per-row bitmasks of measured and detected-and-measured files so dense RT windows skip empty columns.
struct Masks {
    words: usize,
    meas: Vec<u64>,
    det: Vec<u64>,
}

impl Masks {
    fn new(t: &Aligned) -> Masks {
        let nf = t.n_files;
        let n = t.len();
        let words = nf.div_ceil(64);
        let mut meas = vec![0u64; n * words];
        let mut det = vec![0u64; n * words];
        for r in 0..n {
            let cell_base = r * nf;
            let mask_base = r * words;
            for f in 0..nf {
                let c = cell_base + f;
                if measured(t, c) {
                    let bit = 1u64 << (f & 63);
                    let w = mask_base + (f >> 6);
                    meas[w] |= bit;
                    if t.state[c] == CELL_DETECTED {
                        det[w] |= bit;
                    }
                }
            }
        }
        Masks { words, meas, det }
    }

    fn row_meas(&self, r: usize) -> &[u64] {
        let base = r * self.words;
        &self.meas[base..base + self.words]
    }

    fn row_det(&self, r: usize) -> &[u64] {
        let base = r * self.words;
        &self.det[base..base + self.words]
    }
}

/// The evidence of rows `a` and `b`, or `None` when they are not one compound. `heights` = the two lists of heights it fills, kept from pair to pair:
/// a dense table has hundreds of millions of pairs to test.
fn corr(
    t: &Aligned,
    p: &Params,
    masks: &Masks,
    (a, b): (usize, usize),
    heights: &mut [Vec<f64>; 2],
) -> Option<Corr> {
    if (t.rt[a] - t.rt[b]).abs() > p.rt_tol {
        return None;
    }
    let (ma, mb) = (masks.row_meas(a), masks.row_meas(b));
    let (da, db) = (masks.row_det(a), masks.row_det(b));
    let (mut shared, mut both) = (0usize, 0usize);
    for w in 0..masks.words {
        shared += (ma[w] & mb[w]).count_ones() as usize;
        both += (da[w] & db[w]).count_ones() as usize;
    }
    if shared == 0 {
        return None;
    }
    let nf = t.n_files;
    let (base_a, base_b) = (a * nf, b * nf);
    if both > 0 {
        // Exact equivalent of `2 * agree < both`, exiting as soon as the outcome is decided.
        let needed = both.div_ceil(2);
        let (mut agree, mut rem) = (0usize, both);
        'apex: for w in 0..masks.words {
            let mut bits = da[w] & db[w];
            let f_base = w << 6;
            while bits != 0 {
                let f = f_base + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                rem -= 1;
                let (ca, cb) = (base_a + f, base_b + f);
                let width = f64::from(t.width[ca].max(t.width[cb]));
                let d = f64::from((t.apex_rt[ca] - t.apex_rt[cb]).abs());
                if d <= p.apex_fwhm * width + 1e-9 {
                    agree += 1;
                    if agree >= needed {
                        break 'apex;
                    }
                } else if agree + rem < needed {
                    return None;
                }
            }
        }
    }
    if shared < p.min_corr_samples {
        return Some(Corr { a, b, r: f64::NAN });
    }
    let [ha, hb] = heights;
    ha.clear();
    hb.clear();
    for w in 0..masks.words {
        let mut bits = ma[w] & mb[w];
        let f_base = w << 6;
        while bits != 0 {
            let f = f_base + bits.trailing_zeros() as usize;
            bits &= bits - 1;
            ha.push(f64::from(t.height[base_a + f]));
            hb.push(f64::from(t.height[base_b + f]));
        }
    }
    let r = pearson(ha, hb);
    if r < p.min_corr {
        return None;
    }
    Some(Corr { a, b, r })
}

/// The correlating pairs of a table, in row order.
pub(crate) enum Pairs {
    /// Every pair.
    All(Vec<Corr>),
    /// More pairs than a report holds: those that can be an isotope or ion identity edge, the components of all of them and their number.
    Many {
        fits: Vec<Corr>,
        corr_group: Vec<u32>,
        count: usize,
    },
}

/// Every pair of rows that correlates, `a < b`, in row order (rows visited by RT, so the cost is the RT window and not all pairs). Past `most` pairs
/// only those with a mass relation are kept: the others can lead no isotope or ion, just `corr_group`, which is made as they are found. `cap` = the
/// pairs that fit in memory: past it none is kept and the rest is counted, `Err(count)`, so a dense table is refused with its true size.
pub(crate) fn all(t: &Aligned, p: &Params, cap: usize, most: usize) -> Result<Pairs, usize> {
    let order = crate::sortc::order(t.len(), &mut |i, j| {
        crate::sortc::asc_nan_last(t.rt[i], t.rt[j]).then(i.cmp(&j))
    });
    let masks = Masks::new(t);
    let (mut out, mut count, mut fits) = (Vec::new(), 0usize, 0usize);
    let mut joined: Option<(Union, Masses)> = None;
    let mut heights = [Vec::new(), Vec::new()];
    let mut iso_buf = Vec::new();
    for (k, &i) in order.iter().enumerate() {
        let i = i as usize;
        for &j in &order[k + 1..] {
            let j = j as usize;
            if t.rt[j] - t.rt[i] > p.rt_tol {
                break;
            }
            let Some(c) = corr(t, p, &masks, (i.min(j), i.max(j)), &mut heights) else {
                continue;
            };
            count += 1;
            if count <= cap.min(most) {
                out.push(c);
                continue;
            }
            let (up, masses) = joined.get_or_insert_with(|| {
                let masses = Masses::new(t, p);
                let mut up = Union::new(t.len());
                out.iter().for_each(|c: &Corr| up.join(c.a, c.b));
                out.retain(|c| super::iso::fits_with(t, p, c, &mut iso_buf) || masses.join(p, c));
                out.shrink_to_fit();
                fits = out.len();
                (up, masses)
            });
            up.join(c.a, c.b);
            if super::iso::fits_with(t, p, &c, &mut iso_buf) || masses.join(p, &c) {
                fits += 1;
                if fits <= cap {
                    out.push(c);
                } else {
                    out = Vec::new();
                }
            }
        }
    }
    let sort = |mut v: Vec<Corr>| {
        crate::sortc::by(&mut v, |x, y| x.a.cmp(&y.a).then(x.b.cmp(&y.b)));
        v
    };
    match joined {
        None => Ok(Pairs::All(sort(out))),
        // a report that could hold every edge is never cut for want of memory: the same plan gives the same text on every computer
        Some(_) if count <= most => Err(count),
        Some(_) if fits > cap => Err(fits),
        Some((up, _)) => Ok(Pairs::Many {
            fits: sort(out),
            corr_group: up.ids(),
            count,
        }),
    }
}
