//! Isotope and adduct rules of the parent/product MS2 comparison (#8985), written before they were used.
//! Isotopes: a peak one 13C spacing above a stronger peak is its isotope, not a fragment of its own. Such peaks share a `corr_group`
//! (counted once), and a product peak that is the isotope of a stronger one is a competing reading of a match. The spacing is for
//! singly charged ions; the peaks of other charges are not grouped. An isotope of an absent ion is never a reason for it to be absent.
//! Adducts: sodium, potassium and ammonium in positive mode; chloride, formate and acetate in negative mode (shifts from the
//! protonated or deprotonated ion). Nothing else is tried.

use super::types::FragPeak;
use crate::sortc::SortC;
use mzlab_core::elements::C13_STEP;

/// Mass of one neutron-count step between isotopes of a singly charged ion (13C minus 12C), in Da.
pub const ISOTOPE_SPACING: f64 = C13_STEP;

/// Adduct swaps from [M-H]- (Da): Cl-, HCOO-, CH3COO-.
pub const NEGATIVE_ADDUCT_DELTAS: [f64; 3] = [35.976_678, 46.005_48, 60.021_13];

/// The adduct swaps looked for in a spectrum of this polarity (`1` or `-1`; unknown polarity tries the positive ones).
pub fn adduct_deltas(polarity: Option<i8>) -> &'static [f64; 3] {
    if polarity.is_some_and(|p| p < 0) {
        &NEGATIVE_ADDUCT_DELTAS
    } else {
        &super::COMPETING_ADDUCT_DELTAS
    }
}

/// Give the isotope peaks of singly charged ions one `corr_group` with the stronger peak one spacing below them. Groups already set are kept.
pub fn isotope_groups(peaks: &mut [FragPeak], tol_ppm: f64) {
    if !tol_ppm.is_finite() || tol_ppm < 0.0 {
        return;
    }
    let mut order: Vec<usize> = (0..peaks.len())
        .filter(|&i| {
            peaks[i].mz.is_finite() && peaks[i].mz > 0.0 && peaks[i].charge.is_none_or(|z| z == 1)
        })
        .collect();
    order.sortc_by(|&a, &b| peaks[a].mz.total_cmp(&peaks[b].mz));
    for (pos, &i) in order.iter().enumerate() {
        let tol = peaks[i].mz * tol_ppm * 1e-6;
        let want = peaks[i].mz - ISOTOPE_SPACING;
        let lo = order[..pos].partition_point(|&j| peaks[j].mz < want - tol);
        let parent = order[lo..pos]
            .iter()
            .copied()
            .filter(|&j| (peaks[j].mz - want).abs() <= tol && peaks[j].rel > peaks[i].rel)
            .min_by(|&a, &b| {
                (peaks[a].mz - want)
                    .abs()
                    .total_cmp(&(peaks[b].mz - want).abs())
            });
        let Some(j) = parent else { continue };
        let id = peaks[j].corr_group.unwrap_or(j as u32 + 1);
        peaks[j].corr_group = Some(id);
        if peaks[i].corr_group.is_none() {
            peaks[i].corr_group = Some(id);
        }
    }
}

/// Whether `peak` of `peaks` may be the isotope of a stronger peak one spacing below it.
pub fn is_isotope_of_stronger(peak: &FragPeak, peaks: &[FragPeak], tol_ppm: f64) -> bool {
    if !tol_ppm.is_finite() || tol_ppm < 0.0 || peak.charge.is_some_and(|z| z != 1) {
        return false;
    }
    let want = peak.mz - ISOTOPE_SPACING;
    let tol = peak.mz * tol_ppm * 1e-6;
    peaks.iter().any(|q| {
        q.mz.is_finite()
            && (q.mz - want).abs() <= tol
            && q.rel > peak.rel
            && q.charge.is_none_or(|z| z == 1)
    })
}
