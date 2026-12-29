//! How often a first formula of this kind is the right one (#9482). A logistic fit on the share of the score, the margin over the second formula and the
//! score, made on data dependent runs of public standard mixtures and checked on mixtures and runs that the fit did not see.

/// Intercept, then the weights of ln(share + 0.001), ln(margin + 0.01) and the score.
const W: [f64; 4] = [5.239, 0.927, 0.969, 0.591];

/// The probability, in tenths and between 0.1 and 0.9: the fit has no data to say more.
pub(super) fn first_right(share: f64, margin: f64, score: f64) -> f64 {
    let z = W[0]
        + W[1] * libm::log(share + 0.001)
        + W[2] * libm::log(margin.max(0.0) + 0.01)
        + W[3] * score;
    let p = 1.0 / (1.0 + libm::exp(-z));
    (p * 10.0).round().clamp(1.0, 9.0) / 10.0
}

#[cfg(test)]
mod tests {
    use super::first_right;

    #[test]
    fn a_clear_winner_is_more_reliable_than_a_tie_and_both_stay_inside_the_range() {
        let (clear, tie) = (first_right(0.9, 1.5, 1.8), first_right(0.1, 0.0, 0.4));
        assert!(clear > tie, "{clear} {tie}");
        assert_eq!(first_right(1.0, 100.0, 50.0), 0.9);
        assert_eq!(first_right(0.0, -1.0, -50.0), 0.1);
    }
}
