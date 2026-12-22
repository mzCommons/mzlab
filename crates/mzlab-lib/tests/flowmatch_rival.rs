//! `rival` of a `candidates/1` hit: the best hit of another compound that `top_n` cut away, so that `annot.level` does not call a match distinct. Invented values.
#![cfg(feature = "flow")]

use mzlab_core::json::{parse, Value};
use mzlab_lib::flowmatch::match_json;

fn entry(name: &str, key: char, first: f64) -> String {
    let key = key.to_string().repeat(14);
    format!("Name: {name}\nInChIKey: {key}-UHFFFAOYSA-N\nPrecursorMZ: 201.1\nIon_mode: P\nNum Peaks: 4\n80.05 {first}\n95.06 40\n110.07 100\n125.08 60\n\n")
}

fn hits(library: &str, algorithm: &str, top: usize) -> Vec<Value> {
    let query = "BEGIN IONS\nTITLE=q\nPEPMASS=201.1\nIONMODE=Positive\n80.05 20\n95.06 40\n110.07 100\n125.08 60\nEND IONS\n";
    let params = format!(
        r#"{{"precursor_ppm":10,"exact_ppm":10,"analog_window_da":0,"tol_da":0.02,"top_n":{top},"min_score":0,"min_shared":1}}"#
    );
    let text = match_json(
        "spectra.match",
        algorithm,
        &params,
        ("q.mgf", query.as_bytes()),
        ("l.msp", library.as_bytes()),
    )
    .unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    doc.get("hits").unwrap().arr().to_vec()
}

#[test]
fn the_first_hit_names_the_compound_that_the_cut_hides() {
    let mut lib: String = (0..6)
        .map(|i| entry("Alpha", 'A', 20.0 + f64::from(i) * 0.01))
        .collect();
    lib += &entry("Beta", 'B', 24.0);
    for algorithm in ["spectral_entropy", "cosine", "modified_cosine"] {
        let h = hits(&lib, algorithm, 5);
        assert_eq!(h.len(), 5, "{algorithm}");
        let r = h[0].get("rival").expect(algorithm);
        assert_eq!(r.get("name").and_then(Value::str), Some("Beta"));
        let score = |v: &Value| v.get("score").and_then(Value::f64).unwrap();
        assert!(score(r) > 0.95 && score(r) <= score(&h[4]), "{algorithm}");
        assert!(h[1..].iter().all(|x| x.get("rival").is_none()));
        // listed among the hits, it is not said twice
        assert!(hits(&lib, algorithm, 7)
            .iter()
            .all(|x| x.get("rival").is_none()));
    }
    // no other compound in the window: nothing is added
    let alone = entry("Alpha", 'A', 20.0) + &entry("Alpha", 'A', 20.1);
    assert!(hits(&alone, "spectral_entropy", 1)[0]
        .get("rival")
        .is_none());
}
