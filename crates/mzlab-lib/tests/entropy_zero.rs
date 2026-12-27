//! Disjoint spectra share no probability mass and must return exact +0.0 entropy similarity across direct scoring and Flow matching, while weak true matches stay strictly positive in both operand orders (#8931).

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

#[test]
fn weak_true_match_stays_positive_in_both_orders() {
    let q = spec(&[100.1], &[1.0]);
    let w = spec(&[100.1, 260.5], &[1.0, 1.0e6]);
    let ab = pair_scores(&q, &w, 0.02);
    let ba = pair_scores(&w, &q, 0.02);
    assert_eq!(ab.shared, 1);
    assert_eq!(ba.shared, 1);
    assert!(ab.entropy > 0.0 && ab.entropy < 0.2);
    assert_eq!(ab.entropy.to_bits(), ba.entropy.to_bits());

    // Ultra-weak shared peak (~1e-6) must not be suppressed by any hidden epsilon.
    let tiny_a = [1.0, 1.0e24];
    let tiny_b = [1.0, 1.0e24];
    let t_ab = entropy_from_pairs(&tiny_a, &tiny_b, &[(0, 0)]);
    let t_ba = entropy_from_pairs(&tiny_b, &tiny_a, &[(0, 0)]);
    assert!(t_ab > 0.0 && t_ab < 1.0e-5, "got {t_ab:e}");
    assert_eq!(t_ab.to_bits(), t_ba.to_bits());
}

#[cfg(feature = "flow")]
fn run_match(query: &str, lib: &str, min_score: f64, top_n: f64) -> Vec<(String, f64, f64, f64)> {
    use mzlab_core::json::{parse, Value};
    use mzlab_lib::flowmatch::{match_text, MatchJob};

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
    doc.get("hits")
        .unwrap()
        .arr()
        .iter()
        .map(|h| {
            (
                h.get("name").unwrap().str().unwrap().to_string(),
                h.get("shared").unwrap().f64().unwrap(),
                h.get("score").unwrap().f64().unwrap(),
                h.get("entropy_denoised").unwrap().f64().unwrap(),
            )
        })
        .collect()
}

#[cfg(feature = "flow")]
#[test]
fn flow_match_disjoint_candidates_respect_ties_and_positive_cutoffs() {
    let query = "BEGIN IONS\nTITLE=Q\nNAME=Q\nPEPMASS=300.1234\nCHARGE=1+\nIONMODE=Positive\n100.1234 1.0\nEND IONS\n";
    let cand_a = "BEGIN IONS\nTITLE=A\nNAME=A\nPEPMASS=300.1234\nCHARGE=1+\nIONMODE=Positive\n140.2345 1.0\nEND IONS\n";
    let cand_z = "BEGIN IONS\nTITLE=Z\nNAME=Z\nPEPMASS=300.1234\nCHARGE=1+\nIONMODE=Positive\n180.3456 1.0\n220.4567 1.0\nEND IONS\n";
    let orders = [
        ("A_Z", format!("{cand_a}{cand_z}"), vec!["A", "Z"]),
        ("Z_A", format!("{cand_z}{cand_a}"), vec!["Z", "A"]),
    ];
    let cases = [
        (0.0, 2.0, 2),
        (0.0, 1.0, 1),
        (1e-17, 2.0, 0),
        (1e-15, 2.0, 0),
    ];
    for (label, lib, expected_order) in orders {
        for (min_score, top_n, take) in cases {
            let hits = run_match(query, &lib, min_score, top_n);
            let names: Vec<&str> = hits.iter().map(|h| h.0.as_str()).collect();
            assert_eq!(
                names,
                &expected_order[..take],
                "order={label} min_score={min_score:e} top_n={top_n}"
            );
            for (_, shared, score, denoised) in hits {
                assert_eq!(shared, 0.0);
                assert_eq!(score, 0.0);
                assert_eq!(denoised, 0.0);
            }
        }
    }
}

#[cfg(feature = "flow")]
fn mgf_record(label: &str, peaks: &[(f64, f64)]) -> String {
    let mut s = format!(
        "BEGIN IONS\nTITLE={label}\nNAME={label}\nPEPMASS=300.1234\nCHARGE=1+\nIONMODE=Positive\n"
    );
    for (mz, it) in peaks {
        s.push_str(&format!("{mz:.4} {it:.1}\n"));
    }
    s.push_str("END IONS\n");
    s
}

#[cfg(feature = "flow")]
#[test]
fn flow_match_keeps_weak_true_match_over_disjoint_controls_in_both_orders() {
    // 20 equal-intensity peaks survive Flow's 1% cleaning gate; one shared peak scores 0.05 both ways.
    let mut q_peaks = vec![(100.1234, 1.0)];
    let mut w_peaks = vec![(100.1234, 1.0)];
    for i in 0..19 {
        q_peaks.push((102.1234 + f64::from(i) * 4.0, 1.0));
        w_peaks.push((180.2345 + f64::from(i) * 4.0, 1.0));
    }
    let q_rec = mgf_record("Q", &q_peaks);
    let w_rec = mgf_record("W", &w_peaks);
    let cand_a = mgf_record("A", &[(260.3456, 1.0)]);
    let cand_z = mgf_record("Z", &[(270.4567, 1.0), (280.5678, 1.0)]);

    let mut scores = Vec::new();
    for (dir_label, query, target_name, target) in [
        ("Q_vs_W", q_rec.as_str(), "W", w_rec.as_str()),
        ("W_vs_Q", w_rec.as_str(), "Q", q_rec.as_str()),
    ] {
        for (order_label, lib, first_disjoint) in [
            ("A_Z_T", format!("{cand_a}{cand_z}{target}"), "A"),
            ("Z_A_T", format!("{cand_z}{cand_a}{target}"), "Z"),
            ("T_A_Z", format!("{target}{cand_a}{cand_z}"), "A"),
        ] {
            for (min_score, top_n, expected) in [
                (0.0, 1.0, vec![target_name]),
                (0.0, 2.0, vec![target_name, first_disjoint]),
                (1e-17, 2.0, vec![target_name]),
                (1e-15, 2.0, vec![target_name]),
            ] {
                let hits = run_match(query, &lib, min_score, top_n);
                let names: Vec<&str> = hits.iter().map(|h| h.0.as_str()).collect();
                assert_eq!(
                    names, expected,
                    "{dir_label} order={order_label} min_score={min_score:e} top_n={top_n}"
                );
                assert_eq!(hits[0].1, 1.0);
                assert_eq!(hits[0].2, 0.05);
                scores.push(hits[0].2);
                for h in &hits[1..] {
                    assert_eq!((h.1, h.2, h.3), (0.0, 0.0, 0.0));
                }
            }
        }
    }
    assert!(scores.windows(2).all(|w| w[0].to_bits() == w[1].to_bits()));
}
