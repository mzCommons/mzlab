//! The ions worth looking for when the structures left are still more than one: pieces that some of them give easily and the others do not, and that the
//! spectrum in hand does not show. Read with the same costs as the spectra; no new weight.

use crate::sortc::SortC;

use super::{Product, Reading, Sheet, Spectra};

/// Ions named, the cheapest ions of each structure compared, and the lightest worth a search.
const NAMED: usize = 5;
const CHEAPEST: usize = 40;
const LIGHTEST: f64 = 50.0;
/// Log odds an ion must be able to move.
const LEAST: f64 = 1.0;

/// An ion and the structures (indices of the list) it would speak for.
#[derive(Debug, Clone, PartialEq)]
pub struct Ion {
    pub mz: f64,
    pub speaks_for: Vec<usize>,
}

/// The ions that would best separate the structures of `kept`, the most telling first: how likely the ion is where it is possible, how much it would move
/// the odds, and how evenly it splits the probability left.
pub fn telling_ions(
    products: &[Product],
    r: &Reading,
    s: &Spectra,
    kept: &[bool],
    below: f64,
) -> Vec<Ion> {
    let left: Vec<usize> = (0..products.len()).filter(|i| kept[*i]).collect();
    if left.len() < 2 {
        return vec![];
    }
    let mut sheet = Sheet {
        own: vec![],
        parent: r.peaks[r.own..].to_vec(),
        positive: s.positive,
        res: s.resolution,
        w: s.resolution.weights(),
    };
    let seen = &r.peaks[..r.own];
    let end = below - s.resolution.merge(below).1;
    let mut masses: Vec<f64> = vec![];
    for &i in &left {
        let mut ions: Vec<(f64, f64)> = vec![];
        sheet.costs(&products[i], |mz, cost| {
            if mz >= LIGHTEST && mz < end {
                ions.push((cost, mz));
            }
        });
        ions.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        ions.dedup_by(|a, b| (a.1 - b.1).abs() < 1e-6);
        masses.extend(ions.iter().take(CHEAPEST).map(|x| x.1));
    }
    masses.sortc_by(f64::total_cmp);
    let same = |a: f64, b: f64| (a - b).abs() <= s.resolution.window(b);
    masses.dedup_by(|a, b| same(*a, *b));
    masses.retain(|m| !seen.iter().any(|p| same(p.0, *m)));
    sheet.own = masses.iter().map(|m| (*m, 1.0)).collect();
    // how likely each ion is from each structure left
    let floor = 1.0 / (1.0 + libm::exp(-sheet.w.product.floor));
    let give: Vec<Vec<f64>> = left
        .iter()
        .map(|&i| {
            let costs = sheet.costs(&products[i], |_, _| {}).map_or(vec![], |c| c.0);
            costs
                .iter()
                .map(|c| floor + (1.0 - floor) * libm::exp(-c.cost.max(0.0)))
                .collect()
        })
        .collect();
    if give.iter().any(|g| g.len() != masses.len()) {
        return vec![];
    }
    let total: f64 = left.iter().map(|i| r.p[*i]).sum();
    let mut out: Vec<(f64, Ion)> = vec![];
    for (k, &mz) in masses.iter().enumerate() {
        let high = give.iter().map(|g| g[k]).fold(0.0, f64::max);
        let low = give.iter().map(|g| g[k]).fold(f64::INFINITY, f64::min);
        let moves = libm::log(high / low);
        if moves < LEAST {
            continue;
        }
        let middle = libm::sqrt(high * low);
        let mut speaks_for = vec![];
        let mut share = 0.0;
        for (g, &i) in give.iter().zip(&left) {
            if g[k] > middle {
                speaks_for.push(i);
                share += r.p[i] / total;
            }
        }
        out.push((high * moves * share * (1.0 - share), Ion { mz, speaks_for }));
    }
    out.sortc_by(|a, b| b.0.total_cmp(&a.0).then(a.1.mz.total_cmp(&b.1.mz)));
    out.truncate(NAMED);
    out.into_iter().map(|x| x.1).collect()
}
