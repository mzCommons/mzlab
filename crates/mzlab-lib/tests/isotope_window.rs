//! A scan that isolated M+1 against a library spectrum of M (`isofold.rs`): the `libmatch/1` document and, with the feature `flow`, the text of `spectra.match`.
//! Invented spectra.
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::libmatch_req::match_text;
use mzlab_lib::libset::LibSet;
use mzlab_lib::read::{Library, CACHE_BYTES};
use mzlab_lib::spec::{Meta, Spectrum};
use serde_json::{json, Value};

const PREC: f64 = 301.1;
/// The library spectrum of M.
const M: [(f64, f64); 4] = [
    (80.05, 40.0),
    (120.08, 100.0),
    (180.02, 60.0),
    (240.08, 90.0),
];
const STEP: f64 = 1.003355;

/// M as the scan of M+1 shows it: each fragment keeps the heavy atom in proportion to its mass.
fn m1() -> (Vec<f64>, Vec<f64>) {
    let mut p = Vec::new();
    for (m, i) in M {
        let kept = m / PREC;
        p.push((m, i * (1.0 - kept)));
        p.push((m + STEP, i * kept));
    }
    p.into_iter().unzip()
}

fn library() -> Vec<u8> {
    let (mz, it) = M.iter().copied().unzip();
    let entry = Spectrum {
        prec: PREC,
        pol: 1,
        mz,
        it,
        meta: Meta {
            name: "Alpha".into(),
            adduct: "[M+H]+".into(),
            ..Meta::default()
        },
        ..Spectrum::default()
    };
    build_in_memory(&[entry], BuildOpts::default()).unwrap().0
}

fn ask(extra: Value) -> Value {
    let (mz, it) = m1();
    let mut req = json!({"prec": PREC, "pol": 1, "mz": mz, "it": it, "charge": 1});
    for (k, v) in extra.as_object().unwrap() {
        req[k] = v.clone();
    }
    let lib = Library::open(library(), CACHE_BYTES).unwrap();
    let set = LibSet::new(vec![lib]).unwrap();
    serde_json::from_str(&match_text(&set, &req.to_string()).unwrap()).unwrap()
}

fn best(doc: &Value) -> &Value {
    &doc["compounds"][0]["spectra"][0]
}

fn dda(lo: f64, hi: f64) -> Value {
    json!({"acquisition": "DDA", "window_lo": PREC + lo, "window_hi": PREC + hi})
}

#[test]
fn a_scan_of_m1_matches_like_one_of_m_and_keeps_its_own_score() {
    let plain = ask(json!({}));
    let low = best(&plain)["score"].as_f64().unwrap();
    assert!(low < 0.85, "{low}");
    assert!(plain.get("isotopes").is_none() && best(&plain).get("measured").is_none());

    let doc = ask(dda(0.25, 1.75));
    let hit = best(&doc);
    assert!(hit["score"].as_f64().unwrap() > 0.9999, "{hit}");
    assert_eq!(
        hit["measured"]["entropy"],
        plain["compounds"][0]["spectra"][0]["score"]
    );
    assert_eq!(hit["measured"]["cosine"], best(&plain)["cosine"]);
    assert_eq!(hit["measured"]["matched"], 4);
    assert_eq!(doc["isotopes"]["isolated"], 1);
    assert_eq!(doc["isotopes"]["monoisotopic"], false);
    assert!(doc["isotopes"]["joined"].as_f64().unwrap() > 0.5);
    assert_eq!(doc["query"]["mz"], json!(M.map(|p| p.0)));
}

#[test]
fn a_window_on_m_changes_nothing() {
    let mut plain = ask(json!({}));
    let doc = ask(dda(-0.75, 0.75));
    plain["isolation"] = doc["isolation"].clone();
    assert_eq!(doc, plain);
}

#[test]
fn an_analogue_has_both_scores_too() {
    let extra = |mut v: Value| {
        // the same fragments under a precursor 14 Da heavier
        v["prec"] = json!(PREC + 14.01565);
        v["mode"] = json!("analog");
        v
    };
    let plain = ask(extra(json!({})));
    let w = json!({"acquisition": "DDA", "window_lo": PREC + 14.27, "window_hi": PREC + 15.77});
    let doc = ask(extra(w));
    let hit = best(&doc);
    assert_eq!(hit["measured"]["cosine"], best(&plain)["score"]);
    assert!(hit["measured"]["entropy"].is_null());
    assert!(hit["score"].as_f64() > best(&plain)["score"].as_f64());
}

#[cfg(feature = "flow")]
#[test]
fn the_flow_reads_the_window_of_the_mgf() {
    let (mz, it) = m1();
    let peaks: String = (mz.iter().zip(&it))
        .map(|(m, i)| format!("{m:.5} {i:.1}\n"))
        .collect();
    let run = |line: &str| -> Value {
        let mgf = format!(
            "BEGIN IONS\nTITLE=a\nPEPMASS={PREC}\nCHARGE=1+\nIONMODE=Positive\n{line}{peaks}END IONS\n"
        );
        let params =
            r#"{"precursor_ppm":10,"tol_da":0.02,"top_n":5,"min_score":0.1,"min_shared":1}"#;
        let text = mzlab_lib::flowmatch::match_json(
            "spectra.match",
            "",
            params,
            ("q.mgf", mgf.as_bytes()),
            ("l.mzlib", &library()),
        );
        serde_json::from_str(&text.unwrap()).unwrap()
    };
    let (plain, doc) = (run(""), run("ISOLATION_WINDOW=301.3500 302.8500\n"));
    let (a, b) = (&plain["hits"][0], &doc["hits"][0]);
    assert!(a.get("score_measured").is_none());
    assert_eq!(b["score_measured"], a["score"]);
    assert!(b["score"].as_f64().unwrap() > 0.999, "{b}");
    assert_eq!(run("ISOLATION_WINDOW=300.3500 301.8500\n"), plain);
    assert_eq!(run("ISOLATION_WINDOW=x\n"), plain);
}
