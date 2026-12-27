//! Disjoint spectra share no probability mass and must return exact +0.0 entropy similarity across direct scoring and Flow matching (#8931).

use mzlab_lib::prep::{entropy_denoised, Scorer};
use mzlab_lib::scores::{entropy_from_pairs, pair_scores, Spec};

fn spec(mz: &[f64], it: &[f64]) -> Spec {
    Spec {
        mz: mz.to_vec(),
        it: it.to_vec(),
        prec: 300.0,
    }
}

#[test]
fn disjoint_entropy_is_exact_zero() {
    assert_eq!(
        entropy_from_pairs(&[1.0], &[1.0], &[]).to_bits(),
        0.0_f64.to_bits()
    );
    assert_eq!(
        entropy_from_pairs(&[1.0], &[1.0, 1.0], &[]).to_bits(),
        0.0_f64.to_bits()
    );
    assert_eq!(
        entropy_denoised(&[1.0], &[1.0, 1.0], &[]).to_bits(),
        0.0_f64.to_bits()
    );
    // Matched pairs touching only zero-intensity peaks also carry zero shared mass.
    assert_eq!(
        entropy_from_pairs(&[1.0, 0.0], &[1.0, 1.0], &[(1, 0)]).to_bits(),
        0.0_f64.to_bits()
    );
    assert_eq!(
        entropy_from_pairs(&[1.0, 1.0], &[1.0, 0.0], &[(0, 1)]).to_bits(),
        0.0_f64.to_bits()
    );

    let q = spec(&[100.1], &[1.0]);
    let mut scorer = Scorer::new(&q);
    for l in [
        spec(&[140.2], &[1.0]),
        spec(&[180.3, 220.4], &[1.0, 1.0]),
        spec(&[140.2, 180.3, 220.4], &[1.0, 2.0, 3.0]),
    ] {
        let p = pair_scores(&q, &l, 0.02);
        assert_eq!(p.shared, 0);
        assert_eq!(p.entropy.to_bits(), 0.0_f64.to_bits());
        let s = scorer.score(&q, &l, 0.02);
        assert_eq!(s.shared, 0);
        assert_eq!(s.entropy.to_bits(), 0.0_f64.to_bits());
    }
    // Matched spectra keep their exact entropy similarity.
    let hit = pair_scores(&q, &q, 0.02);
    assert_eq!(hit.shared, 1);
    assert!((hit.entropy - 1.0).abs() < 1e-12);
}

#[cfg(feature = "flow")]
#[test]
fn flow_match_disjoint_candidates_respect_ties_and_positive_cutoffs() {
    use mzlab_core::json::{parse, Value};
    use mzlab_lib::flowmatch::{match_text, MatchJob};

    let query = "BEGIN IONS\nTITLE=Q\nNAME=Q\nPEPMASS=300.1234\nCHARGE=1+\nIONMODE=Positive\n100.1234 1.0\nEND IONS\n";
    let cand_a = "BEGIN IONS\nTITLE=A\nNAME=A\nPEPMASS=300.1234\nCHARGE=1+\nIONMODE=Positive\n140.2345 1.0\nEND IONS\n";
    let cand_z = "BEGIN IONS\nTITLE=Z\nNAME=Z\nPEPMASS=300.1234\nCHARGE=1+\nIONMODE=Positive\n180.3456 1.0\n220.4567 1.0\nEND IONS\n";
    let orders = [
        ("A_Z", format!("{cand_a}{cand_z}"), vec!["A", "Z"]),
        ("Z_A", format!("{cand_z}{cand_a}"), vec!["Z", "A"]),
    ];
    let cases = [
        (0.0, 2.0, true, 2),
        (0.0, 1.0, true, 1),
        (1e-17, 2.0, false, 0),
        (1e-15, 2.0, false, 0),
    ];
    for (label, lib, expected_order) in orders {
        for (min_score, top_n, keep_all, take) in cases {
            let params = vec![
                ("min_shared".to_string(), Value::Num(0.0)),
                ("min_score".to_string(), Value::Num(min_score)),
                ("top_n".to_string(), Value::Num(top_n)),
                ("tol_da".to_string(), Value::Num(0.02)),
                ("precursor_ppm".to_string(), Value::Num(10.0)),
            ];
            let job = MatchJob {
                step: "spectra.match",
                algorithm: Some("spectral_entropy"),
                params: &params,
            };
            let text = match_text(
                &job,
                ("q.mgf", query.as_bytes()),
                ("lib.mgf", lib.as_bytes()),
            )
            .unwrap();
            let doc = parse(text.as_bytes()).unwrap();
            let names: Vec<&str> = doc
                .get("hits")
                .unwrap()
                .arr()
                .iter()
                .map(|h| h.get("name").unwrap().str().unwrap())
                .collect();
            let expected: Vec<&str> = if keep_all {
                expected_order[..take].to_vec()
            } else {
                Vec::new()
            };
            assert_eq!(
                names, expected,
                "order={label} min_score={min_score:e} top_n={top_n}"
            );
            for h in doc.get("hits").unwrap().arr() {
                assert_eq!(h.get("shared").unwrap().f64(), Some(0.0));
                assert_eq!(h.get("score").unwrap().f64(), Some(0.0));
                assert_eq!(h.get("entropy_denoised").unwrap().f64(), Some(0.0));
            }
        }
    }
}
