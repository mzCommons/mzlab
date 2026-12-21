//! Fixes applied to the arrays of one spectrum after they are read: a frame of ion mobility data is put in m/z order and its equal m/z merged (mzLab has no mobility per point).
use super::signal::Series;

/// A spectrum that is ordered by ion mobility first (a frame) has m/z that go up and down: all its arrays are put in m/z order (stable), as the readers of the other formats do.
pub(super) fn sort_by_mz(series: &mut [Series]) {
    let Some(m) = series.iter().position(|s| s.array_type == "MS:1000514") else {
        return;
    };
    if series[m].values.windows(2).all(|w| w[0] <= w[1]) {
        return;
    }
    let mut order: Vec<usize> = (0..series[m].values.len()).collect();
    let key = series[m].values.clone();
    order.sort_by(|a, b| key[*a].total_cmp(&key[*b]));
    for s in series.iter_mut() {
        if s.values.len() == order.len() {
            s.values = order.iter().map(|i| s.values[*i]).collect();
        }
    }
}

/// The arrays of ion mobility (raw, mean, deconvoluted, inverse reduced, drift time): mzLab has no mobility per point, so a frame is read as one spectrum.
pub(super) fn mobility(array_type: &str) -> bool {
    matches!(
        array_type,
        "MS:1002893"
            | "MS:1003007"
            | "MS:1002816"
            | "MS:1003154"
            | "MS:1003008"
            | "MS:1003006"
            | "MS:1003155"
            | "MS:1003153"
            | "MS:1002477"
            | "MS:1003156"
    )
}

/// The points of one m/z (the same ion seen at several mobilities) become one: intensities add up, any other array keeps its first value.
pub(super) fn merge_equal_mz(series: &mut [Series]) {
    let Some(m) = series.iter().position(|s| s.array_type == "MS:1000514") else {
        return;
    };
    let n = series[m].values.len();
    if n < 2 || series.iter().any(|s| s.values.len() != n) {
        return;
    }
    let keep: Vec<usize> = (0..n)
        .filter(|i| *i == 0 || series[m].values[*i] != series[m].values[i - 1])
        .collect();
    if keep.len() == n {
        return;
    }
    for s in series.iter_mut() {
        let sum = s.array_type == "MS:1000515";
        let mut out = Vec::with_capacity(keep.len());
        for (j, &a) in keep.iter().enumerate() {
            let b = keep.get(j + 1).copied().unwrap_or(n);
            out.push(if sum {
                s.values[a..b].iter().sum()
            } else {
                s.values[a]
            });
        }
        s.values = out;
    }
}
