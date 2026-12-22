//! The score that ranks the candidate formulas of one spectrum: what each explains of the peaks (the mass errors count), less what it explains by chance, with
//! the MS1 score of the candidate. The constants were chosen on half of the compounds of MSnLib and checked on the other half and on MassBank (#7019).

use crate::sortc::SortC;

/// Width of the error of a right fragment, in tolerances.
const WIDTH: f64 = 0.7;
/// Part of the share explained by chance that is taken off.
const CHANCE: f64 = 0.4;
/// Weight of the MS2 beside the MS1 score, before `strength`.
const MS2_WEIGHT: f64 = 4.0;
/// Peaks at which a spectrum counts for half.
const FEW_PEAKS: f64 = 3.0;

/// What the score needs of one candidate.
pub(super) struct Evidence {
    pub fit: f64,
    pub decoy: f64,
    pub ms1: Option<f64>,
}

/// The share of a spectrum a candidate explains, by the root of the intensity; a fragment far from the common error of the others counts less.
/// `hits` has for each peak its intensity and, when explained, the error in ppm and the weight of the assignment.
pub(super) fn fit(hits: &[(f64, Option<(f64, f64)>)], ppm_frag: f64) -> f64 {
    let total: f64 = hits.iter().map(|h| h.0.sqrt()).sum();
    let mut found: Vec<(f64, f64, f64)> = hits
        .iter()
        .filter_map(|(y, h)| h.map(|(ppm, w)| (ppm, y.sqrt(), w)))
        .collect();
    if found.is_empty() || total <= 0.0 {
        return 0.0;
    }
    found.sortc_by(|a, b| a.0.total_cmp(&b.0));
    let half = found.iter().map(|f| f.1).sum::<f64>() / 2.0;
    let mut sum = 0.0;
    let median = found
        .iter()
        .find(|f| {
            sum += f.1;
            sum >= half
        })
        .map_or(0.0, |f| f.0);
    // few fragments do not tell the calibration of the spectrum
    let n = found.len() as f64;
    let center = median * n / (n + 3.0);
    let near = |ppm: f64| libm::exp(-0.5 * ((ppm - center) / (WIDTH * ppm_frag)).powi(2));
    found.iter().map(|f| f.1 * f.2 * near(f.0)).sum::<f64>() / total
}

/// The score of each candidate of a spectrum of `peaks` peaks, 0 to 1. The MS2 weighs as much as its best candidate explains above chance: a spectrum of few
/// peaks, or one no formula explains, leaves the order to the MS1 score.
pub(super) fn scores(all: &[Evidence], peaks: usize) -> Vec<f64> {
    let above = |e: &Evidence| e.fit - CHANCE * e.decoy;
    let best = all.iter().map(above).fold(0.0, f64::max);
    let strength = best * peaks as f64 / (peaks as f64 + FEW_PEAKS);
    all.iter()
        .map(|e| {
            let ms2 = strength * above(e);
            match e.ms1 {
                Some(m) => (MS2_WEIGHT * ms2 + m) / (MS2_WEIGHT + 1.0),
                None => ms2,
            }
            .max(0.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(fit: f64, decoy: f64, ms1: f64) -> Evidence {
        Evidence {
            fit,
            decoy,
            ms1: Some(ms1),
        }
    }

    #[test]
    fn a_spectrum_explained_above_chance_outweighs_the_ms1_score_and_a_poor_one_does_not() {
        let rich = scores(&[one(0.9, 0.2, 0.6), one(0.6, 0.3, 0.8)], 20);
        assert!(rich[0] > rich[1], "{rich:?}");
        // the same distance between the two, in a spectrum explained no better than by chance, and in one of a single peak
        let poor = scores(&[one(0.4, 0.6, 0.6), one(0.1, 0.6, 0.8)], 20);
        assert!(poor[0] < poor[1], "{poor:?}");
        let single = scores(&[one(0.5, 0.1, 0.6), one(0.2, 0.1, 0.8)], 1);
        assert!(single[0] < single[1], "{single:?}");
        assert!(rich.iter().chain(&poor).all(|s| (0.0..=1.0).contains(s)));
    }

    #[test]
    fn fragments_that_share_an_error_count_more_than_scattered_ones() {
        let of = |ppm: [f64; 4]| fit(&ppm.map(|p| (100.0, Some((p, 1.0)))), 10.0);
        assert!(of([6.0, 6.5, 6.2, 6.1]) > of([-8.0, 7.0, -3.0, 9.0]));
        assert_eq!(fit(&[(100.0, None)], 10.0), 0.0);
        assert_eq!(fit(&[], 10.0), 0.0);
        // half of the root of the intensity, on the center
        let half = fit(&[(100.0, Some((0.0, 1.0))), (100.0, None)], 10.0);
        assert!((half - 0.5).abs() < 1e-12);
    }
}
