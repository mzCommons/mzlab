//! Chlorine from the M+2 of an ion in MS1: a PFAS with one or two chlorines has a 37Cl line 1.99705 above the ion, about 0.32 of it per chlorine. The formula search of
//! `table pfas` has no chlorine by default (almost any mass would fit), so the isotope pattern is what asks for it.

/// 37Cl - 35Cl.
pub const STEP: f64 = 1.997050;

/// The MS1 scans of the peak of a feature: those within this many minutes of its RT.
pub const RT_HALF: f64 = 0.1;

/// The M+2 / M ratio over the scans at the top of the peak (M at least half its largest) and the M summed over them; `scans` holds (M, M+2) of each MS1 scan of the peak.
/// An isotope rises and falls with its ion, so the ratio has to be the same in those scans (within 20 % of it in scans holding 80 % of M); another ion in the M+2
/// window does not. None with fewer than three such scans or when they disagree.
pub fn ratio(scans: &[(f64, f64)]) -> Option<(f64, f64)> {
    let top = scans.iter().map(|s| s.0).fold(0.0, f64::max);
    let used: Vec<&(f64, f64)> = scans
        .iter()
        .filter(|s| s.0 > 0.0 && s.0 >= 0.5 * top)
        .collect();
    if used.len() < 3 {
        return None;
    }
    let m: f64 = used.iter().map(|s| s.0).sum();
    let r = used.iter().map(|s| s.1).sum::<f64>() / m;
    let agree: f64 = used
        .iter()
        .filter(|s| (s.1 / s.0 - r).abs() <= 0.2 * r)
        .map(|s| s.0)
        .sum();
    (agree >= 0.8 * m).then_some((r, m))
}

/// The chlorines a ratio says, one or two; a ratio between or above says nothing (0.97 is also what one bromine gives).
pub fn count(ratio: f64) -> Option<u32> {
    if (0.25..=0.46).contains(&ratio) {
        Some(1)
    } else if (0.57..=0.78).contains(&ratio) {
        Some(2)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{count, ratio};

    /// Invented traces: the scans of the top of the peak count, the tail (where M+2 is noise) does not.
    #[test]
    fn the_top_of_the_peak_says_how_many_chlorines() {
        let peak = [
            (100.0, 90.0),
            (800.0, 250.0),
            (1000.0, 330.0),
            (900.0, 290.0),
        ];
        let (r, m) = ratio(&peak).unwrap();
        assert!((r - 870.0 / 2700.0).abs() < 1e-12 && m == 2700.0);
        assert_eq!(count(r), Some(1));
        assert!(ratio(&peak[..3]).is_none() && ratio(&[]).is_none());
        // another ion under the M+2 window: the ratio changes along the peak
        let other = [(600.0, 600.0), (900.0, 340.0), (1000.0, 200.0)];
        assert!(ratio(&other).is_none());
        assert_eq!(
            [0.04, 0.24, 0.65, 0.5, 0.97].map(count),
            [None, None, Some(2), None, None]
        );
    }
}
