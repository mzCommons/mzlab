//! The points of a spectrum with an ion mobility array: an ion seen at several mobilities has one m/z many times. The spectrum the engine works on
//! holds each m/z once, with the intensities added, as the reader of a maker's folder gives it; the points stay with the mobility (`Mobility::apart`).

/// m/z, intensity, its wide copy, extra arrays.
pub(super) type Points = (
    Vec<f64>,
    Vec<f32>,
    Option<Vec<f64>>,
    Vec<(String, Vec<f64>)>,
);

/// Adds the points of equal m/z that follow each other in `p` (an extra array keeps the first value of each m/z) and returns the m/z and the
/// intensity of the points as they were; `None`, with `p` untouched, when no m/z repeats.
pub(super) fn added(p: &mut Points) -> Option<(Vec<f64>, Vec<f64>)> {
    let (mz, it, wide, extra) = p;
    if mz.windows(2).all(|w| w[0] != w[1]) {
        return None;
    }
    let y = match wide.take() {
        Some(w) => w,
        None => it.iter().map(|&v| f64::from(v)).collect(),
    };
    let (mut out, mut sums): (Vec<f64>, Vec<f64>) = Default::default();
    let mut first = Vec::new();
    for (i, (&m, &v)) in mz.iter().zip(&y).enumerate() {
        match sums.last_mut() {
            Some(s) if out.last() == Some(&m) => *s += v,
            _ => {
                out.push(m);
                sums.push(v);
                first.push(i);
            }
        }
    }
    for (_, v) in extra.iter_mut() {
        *v = first.iter().map(|&i| v[i]).collect();
    }
    *it = sums.iter().map(|&v| v as f32).collect();
    // the wide copy only where 32 bits do not hold every sum
    *wide = sums
        .iter()
        .zip(it.iter())
        .any(|(s, v)| f64::from(*v) != *s)
        .then_some(sums);
    Some((std::mem::replace(mz, out), y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_mz_become_one_and_the_points_stay_apart() {
        let mut p: Points = (
            vec![100.0, 100.0, 200.0],
            vec![1.0, 2.0, 5.0],
            None,
            vec![("a".into(), vec![7.0, 8.0, 9.0])],
        );
        let apart = added(&mut p).unwrap();
        assert_eq!(apart, (vec![100.0, 100.0, 200.0], vec![1.0, 2.0, 5.0]));
        assert_eq!((p.0, p.1, p.2), (vec![100.0, 200.0], vec![3.0, 5.0], None));
        assert_eq!(p.3[0].1, [7.0, 9.0]);
    }

    #[test]
    fn a_sum_past_32_bits_keeps_its_wide_copy() {
        let mut p: Points = (vec![1.0, 1.0], vec![16_777_216.0, 1.0], None, Vec::new());
        added(&mut p).unwrap();
        assert_eq!(p.2, Some(vec![16_777_217.0]));
    }

    #[test]
    fn different_mz_are_left_as_they_are() {
        let mut p: Points = (vec![1.0, 2.0], vec![1.0, 1.0], None, Vec::new());
        let before = p.clone();
        assert_eq!(added(&mut p), None);
        assert_eq!(p, before);
        assert_eq!(added(&mut Points::default()), None);
    }
}
