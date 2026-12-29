//! Hold the candidate and integrated area fixed while changing only the local shape.
use super::*;

fn panel(scale: f64) -> Case {
    let mut formulas: Vec<String> = (8..=14)
        .flat_map(|c| [6, 8, 10, 12, 14, 16, 18].map(move |h| format!("C{c}H{h}N2O3")))
        .collect();
    formulas.push("C14H18N2O5S".into());
    let mut case = Case::new(&formulas.iter().map(String::as_str).collect::<Vec<_>>());
    case.table.area.fill(64. * scale);
    case
}

#[test]
fn matched_area_drift_and_transient_peak_under_both_promotion_routes() {
    let times = [1., 2., 3., 4., 5., 6., 7., 8., 9.];
    for scale in [1. / 1024., 1., 1024.] {
        let case = panel(scale);
        let row = case.table.area.len() - 1;
        let drift = times.map(|t| (t + 3.) * scale);
        let mut peak = drift.map(|v| v - scale);
        peak[4] += 6. * scale;
        peak[5] += 2. * scale;
        for min_score in [-9., 5.] {
            let fresh = || block(&vec![ST_UNEXPLAINED; row + 1]);
            let mut baseline = fresh();
            case.rank(&mut baseline, min_score);
            assert_eq!(baseline.status[row], ST_TP);
            let input = Rank {
                aligned: &case.table,
                hyps: &case.hyps,
                formula: PARENT,
                mz: mz_of(PARENT),
                spec: None,
                polarity: 1,
                pieces: &case.pieces,
                spectra: &|_| None,
                m1: &case.m1,
                min_score,
                family: &case.family,
            };
            for (signal, expected, status) in [
                (&drift, Support::NoProminence, ST_UNEXPLAINED),
                (&peak, Support::Coherent, ST_TP),
            ] {
                let area: f64 = signal.windows(2).map(|w| (w[0] + w[1]) / 2.).sum();
                assert_eq!(area, case.table.area[row]);
                let mut ranked = fresh();
                let mut observed = None;
                ranked.rank_with_traces(
                    &input,
                    &[0],
                    |r, _| {
                        (r == row).then_some(LocalTrace {
                            time: &times,
                            signal,
                            centre: case.table.rt[row],
                            radius: 1.,
                        })
                    },
                    |r, _, value| {
                        if r == row {
                            observed = value.map(|e| e.support());
                        }
                    },
                );
                assert_eq!(observed, Some(expected));
                assert_eq!(ranked.status[row], status);
                assert_eq!(ranked.score_of(row), baseline.score_of(row));
            }
        }
    }
}
