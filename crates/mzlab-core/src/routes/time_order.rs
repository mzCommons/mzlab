//! A trace lists its points by time. A file may list its scans in another order (an MGF sorted by precursor m/z, and the mzML made of it): a line
//! drawn in that order shows only a part of the run. Points of one time keep the order of the file.

use std::borrow::Cow;

/// The places of `rt` in time order; `None` when it is in time order already.
pub(crate) fn time_order(rt: &[f64]) -> Option<Vec<usize>> {
    if !rt.windows(2).any(|w| matches!(w, [a, b] if b < a)) {
        return None;
    }
    let mut at: Vec<(usize, f64)> = rt.iter().copied().enumerate().collect();
    crate::sortc::slice_by(&mut at, |a, b| a.1.total_cmp(&b.1));
    Some(at.into_iter().map(|p| p.0).collect())
}

/// `v` with its points at the places `at`; as it is when there is no order to apply.
pub(crate) fn placed<'a>(at: Option<&[usize]>, v: &'a [f64]) -> Cow<'a, [f64]> {
    match at {
        Some(at) => Cow::Owned(at.iter().filter_map(|&k| v.get(k).copied()).collect()),
        None => Cow::Borrowed(v),
    }
}

/// A trace in time order, for what takes neighbours or integrates (`api/xic`, the difference from a reference, the alignment on an ion).
pub(crate) fn in_time(rt: Vec<f64>, y: Vec<f64>) -> (Vec<f64>, Vec<f64>) {
    match time_order(&rt) {
        Some(at) => (
            placed(Some(&at), &rt).into_owned(),
            placed(Some(&at), &y).into_owned(),
        ),
        None => (rt, y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_trace_out_of_time_is_moved_and_equal_times_keep_their_order() {
        assert_eq!(time_order(&[1.0, 1.0, 2.0]), None);
        assert_eq!(time_order(&[]), None);
        let at = time_order(&[5.0, 1.0, 3.0, 1.0]);
        assert_eq!(at.as_deref(), Some(&[1, 3, 2, 0][..]));
        assert_eq!(
            *placed(at.as_deref(), &[9.0, 8.0, 7.0, 6.0]),
            [8.0, 6.0, 7.0, 9.0]
        );
        assert_eq!(*placed(at.as_deref(), &[]), [0.0; 0]);
        let (rt, y) = in_time(vec![2.0, 1.0], vec![20.0, 10.0]);
        assert_eq!((rt, y), (vec![1.0, 2.0], vec![10.0, 20.0]));
    }
}
