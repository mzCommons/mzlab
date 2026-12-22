//! What the trace of an internal standard (or a standard of the mix) says besides its mass error: where it elutes, how much of it there is, how wide the peak is. Numbers only; the
//! batch part (the spread of the area over the files) is `area_rsd`.

use super::measure::Trace;

#[cfg(test)]
#[path = "istd_tests.rs"]
mod known;

/// The retention and the size of one standard in one file.
#[derive(Clone, Debug, PartialEq)]
pub struct Istd {
    pub r: usize,
    /// RT of the most intense scan, minutes.
    pub rt: f64,
    /// Peak area of the summed window over the scans above the intensity floor, counts x seconds (trapezoids; a scan with nothing above it counts as zero).
    pub area: f64,
    /// Full width at half maximum, minutes; `None` when the trace does not fall to half on both sides, or falls below a floor that is higher than half.
    pub fwhm: Option<f64>,
}

/// The RT where the line through two points (rt, y) reaches `level`.
fn cross(a: (f64, f64), b: (f64, f64), level: f64) -> f64 {
    if (b.1 - a.1).abs() < f64::MIN_POSITIVE {
        return a.0;
    }
    a.0 + (level - a.1) / (b.1 - a.1) * (b.0 - a.0)
}

/// The RT where the trace falls to half its top, walking from `top` to the first scan (`back`) or to the last. A scan without an entry is below `floor`,
/// taken as zero; it says nothing of the half when the floor is higher.
fn half_at(t: &Trace, top: usize, back: bool, floor: f64) -> Option<f64> {
    let half = t.sum[top] / 2.0;
    let mut i = top;
    loop {
        let (beside, next) = if back {
            (t.beside[i].0, i.checked_sub(1))
        } else {
            (t.beside[i].1, Some(i + 1).filter(|&k| k < t.rt.len()))
        };
        let here = (t.rt[i], t.sum[i]);
        match next.filter(|&k| t.rt[k] == beside) {
            Some(k) if t.sum[k] <= half => return Some(cross((t.rt[k], t.sum[k]), here, half)),
            Some(k) => i = k,
            // the end of the run or of the window is not a fall
            None if beside == t.rt[i] || floor > half => return None,
            None => return Some(cross((beside, 0.0), here, half)),
        }
    }
}

/// The standard of the trace `t`, made of the peaks of at least `floor` counts.
pub fn of_trace(t: &Trace, floor: f64) -> Option<Istd> {
    let top = (0..t.sum.len()).max_by(|&i, &j| t.sum[i].total_cmp(&t.sum[j]).then(j.cmp(&i)))?;
    // the trapezoids of the whole run: each scan weighs half the time from the scan before it to the one after
    let area = t
        .sum
        .iter()
        .zip(&t.beside)
        .map(|(y, (before, after))| y * (after - before) * 60.0 / 2.0)
        .sum();
    let (left, right) = (half_at(t, top, true, floor), half_at(t, top, false, floor));
    Some(Istd {
        r: t.r,
        rt: t.rt[top],
        area,
        fwhm: left.zip(right).map(|(a, b)| b - a),
    })
}

/// Relative standard deviation (sample) of `v`; `None` below three values or with a zero mean.
pub fn area_rsd(v: &[f64]) -> Option<f64> {
    let n = v.len();
    let mean = v.iter().sum::<f64>() / n.max(1) as f64;
    if n < 3 || mean <= 0.0 {
        return None;
    }
    let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1) as f64;
    Some(var.sqrt() / mean)
}
