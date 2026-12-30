//! Hold the candidate and integrated area fixed while changing only the local shape.
use super::*;
use crate::tp_block::VIA_NO_PROMINENCE;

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
        // Redistribute a tiny fraction of the same area over two adjacent
        // scans or a single scan. Only the former has a supporting shoulder.
        let step = scale / 1024.;
        let mut weak = drift.map(|v| v - step);
        weak[4] += 7. * step;
        weak[5] += step;
        let mut spike = drift.map(|v| v - step);
        spike[4] += 8. * step;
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
                (&weak, Support::Coherent, ST_TP),
                (&spike, Support::Uncertain, ST_TP),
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
                assert_eq!(
                    ranked.via[row] & VIA_NO_PROMINENCE != 0,
                    expected == Support::NoProminence
                );
                check_measures(&ranked, row, expected);
                if expected == Support::NoProminence {
                    // A rerun without trace coverage cannot retain a previous veto.
                    ranked.rank_with_traces(&input, &[0], |_, _| None, |_, _, _| {});
                    assert_eq!(ranked.status[row], ST_TP);
                    assert_eq!(ranked.via[row] & VIA_NO_PROMINENCE, 0);
                }
            }
        }
    }
}

/// Only a row of pure background keeps its measures, and they survive the meta of the table.
fn check_measures(ranked: &TpBlock, row: usize, expected: Support) {
    let kept = ranked.background_of(row);
    assert_eq!(kept.is_some(), expected == Support::NoProminence);
    if let Some(b) = kept {
        assert!(b.height <= 0. && b.flank_variation == 0.);
        let meta = mzlab_core::json::parse(ranked.meta_json().as_bytes()).unwrap();
        assert_eq!(TpBlock::from_meta(&meta).background, ranked.background);
    }
}

#[test]
fn full_csv_marks_only_the_row_without_local_prominence() {
    let mut case = panel(1.);
    let n = case.table.len();
    let mut ranked = block(&vec![ST_UNEXPLAINED; n]);
    let mut support = vec![Support::Uncertain; n];
    support[n - 1] = Support::NoProminence;
    case.with_support(&mut ranked, -9., Some(&support));
    let mut best = vec![None; n];
    best[n - 1] =
        mzlab_core::peakq::local_evidence::measure(&[0., 1., 2., 3., 4., 5., 6.], &[5.; 7], 3., 1.);
    ranked.record_background(&best);
    case.table.tp = ranked;
    case.table.state = vec![crate::aligned::CELL_DETECTED; n];
    case.table.height = vec![1.; n];
    let samples = crate::samples::propose(&[("treated.mzML".into(), "a".repeat(64))]);
    let ctx = crate::export::Ctx {
        table: &case.table,
        samples: &samples,
        view: None,
        table_sha256: "",
        polarity: 1,
    };
    let csv = crate::export::csv_full(&ctx, false);
    for sheet in [
        crate::export::csv_semicolon(&ctx),
        crate::export::xlsx_rows(&ctx),
    ] {
        assert_eq!(sheet.matches("tp_review_reason").count(), 1);
        assert_eq!(sheet.matches("no_local_prominence").count(), 1);
    }
    let mut lines = csv.lines();
    let column = lines
        .next()
        .unwrap()
        .split(',')
        .position(|s| s == "tp_review_reason")
        .unwrap();
    let reasons: Vec<_> = lines
        .map(|line| line.split(',').nth(column).unwrap())
        .collect();
    assert_eq!(reasons.len(), n);
    assert!(reasons[..n - 1].iter().all(|s| s.is_empty()));
    assert_eq!(reasons[n - 1], "no_local_prominence");
    let last: Vec<_> = csv.lines().last().unwrap().split(',').collect();
    assert_eq!(&last[column + 1..column + 4], ["0", "0", "1"]);
}
