// Ported from Attributio diagnostics/schymanski_export.py.
//! The reading of the mass difference between a sample ion and its library hit (`_interpret_delta`).

pub(super) const DELTA_TOL: f64 = 0.01;
pub(super) const CH2: f64 = 14.01565;
pub(super) const DELTA_ARTIFACTS: [(f64, &str); 4] = [
    (mzlab_core::elements::C13_STEP, "13C isotopologue"),
    (0.984016, "deamidation (NH->OH)"),
    (21.981943, "Na/H adduct swap"),
    (37.955882, "K/H adduct swap"),
];
pub(super) const DELTA_TRANSFORM: [(f64, &str); 16] = [
    (2.01565, "2H (reduction / (de)saturation)"),
    (15.994915, "O (oxidation / hydroxylation)"),
    (18.010565, "H2O ((de)hydration)"),
    (26.01565, "C2H2"),
    (27.994915, "CO"),
    (30.010565, "CH2O"),
    (42.010565, "C2H2O (acetylation)"),
    (43.98983, "CO2 ((de)carboxylation)"),
    (44.026215, "C2H4O"),
    (33.961028, "Cl<->H (chlorination)"),
    (79.956815, "SO3 (sulfation)"),
    (79.966331, "HPO3 (phosphorylation)"),
    (132.042259, "pentose (C5H8O4)"),
    (146.057909, "deoxyhexose (C6H10O4)"),
    (162.052824, "hexose (glycosylation, C6H10O5)"),
    (176.032088, "glucuronide (C6H8O6)"),
];

/// Columns that open the identity sheet, in this order.
pub const FRONT: [&str; 28] = [
    "schymanski_level",
    "identity",
    "category",
    "is_contaminant_CEC",
    "cec_category",
    "confidence_score",
    "why_level",
    "rt_logp_z",
    "rt_logp_check",
    "match_type",
    "putative_class",
    "analog_hypothesis",
    "mass_diff_Da",
    "matched_peaks",
    "mz_error_ppm",
    "evidence_sources",
    "library",
    "neutral_formula",
    "inchikey",
    "smiles",
    "adducts",
    "polarity",
    "rt_min_repr",
    "mz_repr",
    "n_features_collapsed",
    "feature_locations (pol:mzMine_id)",
    "mzMine_files",
    "gnps_network_component",
];

/// The entry nearest to `a` within the tolerance: SO3 and HPO3 are 9.5 mDa apart, so both can be inside it.
fn nearest(table: &[(f64, &'static str)], a: f64) -> Option<&'static str> {
    let mut best: Option<(f64, &'static str)> = None;
    for (m, n) in table {
        let d = (a - m).abs();
        if d <= DELTA_TOL && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, n));
        }
    }
    best.map(|(_, n)| n)
}

/// `_interpret_delta`: `(hypothesis, putative class)` from the mass difference (sample neutral mass minus library).
pub fn interpret_delta(dm: f64) -> (String, &'static str) {
    let a = dm.abs();
    let sign = if dm > 0.0 { "+" } else { "-" };
    if a < 0.02 {
        return (
            "near-isobaric: likely SAME compound (low-res library precursor)".into(),
            "near-isobaric",
        );
    }
    if let Some(n) = nearest(&DELTA_ARTIFACTS, a) {
        return (
            format!("likely artifact: {n} (not a real transformation)"),
            "artifact",
        );
    }
    let k = (a / CH2).round_ties_even();
    if k >= 1.0 && (a - k * CH2).abs() <= DELTA_TOL {
        return (
            format!(
                "putative homolog: sample {sign}{}xCH2 vs library hit",
                k as i64
            ),
            "homolog",
        );
    }
    if let Some(n) = nearest(&DELTA_TRANSFORM, a) {
        return (
            format!("putative transformation: sample {sign}{n} vs library hit"),
            "transformation",
        );
    }
    (
        format!("unassigned (delta {sign}{a:.4} Da; analog, relationship unknown)"),
        "unassigned",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every mass of the tables is read as itself; the first entry within the tolerance called each phosphorylation a sulfation.
    #[test]
    fn a_listed_mass_is_its_own_reading() {
        for (m, n) in DELTA_TRANSFORM.iter().chain(&DELTA_ARTIFACTS) {
            let (h, _) = interpret_delta(*m);
            assert!(h.contains(n), "{m}: {h}");
        }
        assert!(interpret_delta(-79.9655).0.contains("-HPO3"));
        assert!(interpret_delta(79.9575).0.contains("+SO3"));
        assert_eq!(interpret_delta(79.99).1, "unassigned");
    }
}
