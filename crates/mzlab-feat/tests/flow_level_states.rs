//! `annot.level@1` keeps the match, the level and the reason apart: the states of a row with no name, the clue of a unit-resolution match, and the cases that must never be promoted
//! (isomers, a mixed spectrum, a decoy-like hit, a level 2b). Synthetic data only.

use mzlab_core::json::{self, Value};
use mzlab_feat::flow_level::{level_text_with, Inputs, Params};

fn hit(q: &str, name: &str, ik: &str, score: f64, shared: u32, explained: f64) -> String {
    format!(
        "{{\"query\":\"{q}\",\"name\":\"{name}\",\"inchikey\":\"{ik}\",\"algorithm\":\"spectral_entropy\",\"score\":{score},\"shared\":{shared},\"library_peaks\":12,\"mass_ppm\":1.0,\"explained_share\":{explained}}}"
    )
}

fn cands(extra: &str, hits: &[String]) -> String {
    format!(
        "{{\"format\":\"candidates/1\",\"step\":\"spectra.match@1\"{extra},\"hits\":[{}]}}",
        hits.join(",")
    )
}

fn formulas(ids: &[&str]) -> String {
    let rows: Vec<String> = ids
        .iter()
        .map(|i| format!("{{\"id\":\"{i}\",\"candidates\":[{{\"formula\":\"C8H10N4O2\"}},{{\"formula\":\"C7H6N6O\"}}]}}"))
        .collect();
    format!(
        "{{\"format\":\"formulas/1\",\"features\":[{}]}}",
        rows.join(",")
    )
}

fn run(
    p: &Params,
    hits: &str,
    ids: &[&str],
    mgf: Option<&str>,
) -> Vec<(String, String, String, Option<String>)> {
    let f = formulas(ids);
    let inputs = Inputs {
        hits: &[hits.as_bytes()],
        formulas: &[f.as_bytes()],
        spectra: mgf.map(str::as_bytes),
        ..Inputs::default()
    };
    let doc = json::parse(level_text_with(p, &inputs).unwrap().as_bytes()).unwrap();
    let s = |r: &Value, k: &str| r.get(k).and_then(Value::str).map(String::from);
    doc.get("rows")
        .unwrap()
        .arr()
        .iter()
        .map(|r| {
            (
                s(r, "id").unwrap(),
                s(r, "level").unwrap(),
                s(r, "why").unwrap(),
                s(r, "state"),
            )
        })
        .collect()
}

const A: &str = "AAAAAAAAAAAAAA-UHFFFAOYSA-N";
const B: &str = "BBBBBBBBBBBBBB-UHFFFAOYSA-N";

fn unit() -> Params {
    Params {
        unit: true,
        ..Params::default()
    }
}

#[test]
fn a_row_without_a_name_says_why() {
    let p = Params::default();
    let mgf = "BEGIN IONS\nFEATURE_ID=q1\nRTINSECONDS=60\n100 10\nEND IONS\n";
    // searched, the spectrum exists, nothing found
    let r = run(
        &p,
        &cands("", &[hit("other", "X", A, 0.9, 8, 0.9)]),
        &["q1"],
        Some(mgf),
    );
    let q1 = r.iter().find(|x| x.0 == "q1").unwrap();
    assert_eq!(
        (q1.1.as_str(), q1.3.as_deref()),
        ("5", Some("no_candidate"))
    );
    // the query is not in the MGF: no spectrum, whatever the search said
    let r = run(
        &p,
        &cands("", &[hit("other", "X", A, 0.9, 8, 0.9)]),
        &["q2"],
        Some(mgf),
    );
    assert_eq!(
        r.iter().find(|x| x.0 == "q2").unwrap().3.as_deref(),
        Some("no_spectrum")
    );
    // the file declares what happened
    let r = run(&p, &cands(",\"status\":\"failed\"", &[]), &["q1"], None);
    assert_eq!(r[0].3.as_deref(), Some("search_failed"));
    let r = run(&p, &cands(",\"status\":\"no_library\"", &[]), &["q1"], None);
    assert_eq!(r[0].3.as_deref(), Some("no_library"));
}

#[test]
fn a_named_row_has_no_state() {
    let h = cands("", &[hit("q1", "Caffeine", A, 0.9, 9, 0.95)]);
    let r = run(&Params::default(), &h, &["q1"], None);
    assert_eq!((r[0].1.as_str(), r[0].3.as_deref()), ("2a", None));
}

#[test]
fn a_nominal_match_is_a_clue_and_gives_no_level() {
    let h = cands("", &[hit("q1", "Caffeine", A, 0.95, 9, 0.95)]);
    let r = run(&unit(), &h, &["q1"], None);
    assert_eq!(
        (r[0].1.as_str(), r[0].2.as_str(), r[0].3.as_deref()),
        ("0", "clue", Some("clue"))
    );
    // the same hit at high resolution is a library match
    assert_eq!(run(&Params::default(), &h, &["q1"], None)[0].1, "2a");
}

#[test]
fn isomers_with_the_same_score_are_never_2a() {
    let h = cands(
        "",
        &[
            hit("q1", "Isomer one", A, 0.9, 9, 0.9),
            hit("q1", "Isomer two", B, 0.9, 9, 0.9),
        ],
    );
    let r = run(&Params::default(), &h, &["q1"], None);
    assert_ne!(r[0].1, "2a", "{r:?}");
    assert_ne!(r[0].1, "2b");
}

#[test]
fn a_mixed_spectrum_or_a_decoy_like_hit_is_not_promoted() {
    // few shared peaks and a low score, as a decoy or a chimeric spectrum gives
    let h = cands("", &[hit("q1", "Decoy-like", A, 0.35, 2, 0.2)]);
    let r = run(&Params::default(), &h, &["q1"], None);
    assert!(!["1", "2a", "2b"].contains(&r[0].1.as_str()), "{r:?}");
    // a good score on a spectrum where the hit explains little of the intensity
    let h = cands("", &[hit("q1", "Partial", A, 0.8, 3, 0.15)]);
    let r = run(&Params::default(), &h, &["q1"], None);
    assert!(!["1", "2a", "2b"].contains(&r[0].1.as_str()), "{r:?}");
}

#[test]
fn a_spectrum_without_rt_is_still_a_spectrum() {
    let mgf = "BEGIN IONS\nFEATURE_ID=q1\n100 10\nEND IONS\n";
    let r = run(&Params::default(), &cands("", &[]), &["q1"], Some(mgf));
    assert_eq!(r[0].3.as_deref(), Some("no_candidate"));
}

#[test]
fn candidates_the_rule_cannot_rate_are_not_told_as_no_candidate() {
    let of = |algorithm: &str, score: f64, delta: f64| {
        let h = format!(
            "{{\"query\":\"q1\",\"name\":\"X\",\"inchikey\":\"{A}\",\"algorithm\":\"{algorithm}\",\"score\":{score},\"precursor_delta\":{delta},\"shared\":8}}"
        );
        run(&Params::default(), &cands("", &[h]), &["q1"], None)[0].clone()
    };
    for r in [of("cosine", 0.9, 0.0), of("modified_cosine", 0.2, 14.0)] {
        assert_eq!((r.1.as_str(), r.3.as_deref()), ("5", Some("unrated")));
    }
}

#[test]
fn one_library_that_was_searched_is_enough() {
    let none = cands(",\"status\":\"no_library\"", &[]);
    let searched = cands("", &[]);
    let f = formulas(&["q1"]);
    for hits in [
        [none.as_bytes(), searched.as_bytes()],
        [searched.as_bytes(), none.as_bytes()],
    ] {
        let inputs = Inputs {
            hits: &hits,
            formulas: &[f.as_bytes()],
            ..Inputs::default()
        };
        let text = level_text_with(&Params::default(), &inputs).unwrap();
        assert!(text.contains("\"state\":\"no_candidate\""), "{text}");
    }
}

#[test]
fn the_order_of_the_standards_does_not_change_the_level() {
    let h = cands("", &[hit("q1", "Alpha", A, 0.9, 9, 0.95)]);
    let mgf = "BEGIN IONS\nFEATURE_ID=q1\nRTINSECONDS=300\n100 10\nEND IONS\n";
    let rows = [format!("Alpha,{A},2.0"), format!("Alpha,{A},5.0")];
    let text = |a: &str, b: &str| {
        let std = format!("name,inchikey,rt\n{a}\n{b}\n");
        let inputs = Inputs {
            hits: &[h.as_bytes()],
            standards: Some(std.as_bytes()),
            spectra: Some(mgf.as_bytes()),
            ..Inputs::default()
        };
        level_text_with(&Params::default(), &inputs).unwrap()
    };
    let one = text(&rows[0], &rows[1]);
    assert!(one.contains("\"level\":\"1\""), "{one}");
    assert_eq!(one, text(&rows[1], &rows[0]));
}

#[test]
fn the_rival_that_the_cut_of_the_search_hides_takes_away_2a() {
    let best = hit("1", "Alpha", "AAAAAAAAAAAAAA-X", 0.95, 9, 0.9);
    let level = |h: String| {
        run(&Params::default(), &cands("", &[h]), &["1"], None)[0]
            .1
            .clone()
    };
    assert_eq!(level(best.clone()), "2a");
    let with = |name: &str, key: &str, score: f64| {
        let r = format!(
            ",\"rival\":{{\"name\":\"{name}\",\"inchikey\":\"{key}\",\"score\":{score}}}}}"
        );
        level(format!("{}{r}", &best[..best.len() - 1]))
    };
    assert_eq!(with("Beta", "BBBBBBBBBBBBBB-X", 0.93), "3a");
    assert_eq!(with("Beta", "BBBBBBBBBBBBBB-X", 0.5), "2a");
}

#[test]
fn a_row_lists_its_rivals_and_why_each_is_not_the_name() {
    let h = cands(
        "",
        &[
            hit("q1", "Caffeine", A, 0.95, 9, 0.95),
            hit("q1", "Weak rival", B, 0.4, 2, 0.2),
            hit(
                "q1",
                "Near rival",
                "CCCCCCCCCCCCCC-UHFFFAOYSA-N",
                0.9,
                9,
                0.9,
            ),
        ],
    );
    let f = formulas(&["q1"]);
    let inputs = Inputs {
        hits: &[h.as_bytes()],
        formulas: &[f.as_bytes()],
        ..Inputs::default()
    };
    let doc = json::parse(
        level_text_with(&Params::default(), &inputs)
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let row = &doc.get("rows").unwrap().arr()[0];
    let rivals = row.get("rivals").unwrap().arr();
    let why = |name: &str| {
        rivals
            .iter()
            .find(|r| r.get("name").and_then(Value::str) == Some(name))
            .and_then(|r| r.get("why").and_then(Value::str))
    };
    assert_eq!(why("Near rival"), Some("lower_score"));
    assert_eq!(why("Weak rival"), Some("gates"));
    // a row with one compound has no rivals member
    let h = cands("", &[hit("q1", "Caffeine", A, 0.95, 9, 0.95)]);
    let inputs = Inputs {
        hits: &[h.as_bytes()],
        formulas: &[f.as_bytes()],
        ..Inputs::default()
    };
    let doc = json::parse(
        level_text_with(&Params::default(), &inputs)
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    assert!(doc.get("rows").unwrap().arr()[0].get("rivals").is_none());
}

#[test]
fn positional_rivals_use_the_unrounded_score_in_either_order() {
    let a = "PC 16:0/18:1";
    let b = "PC 18:1/16:0";
    for (first, second) in [(a, b), (b, a)] {
        for (score, why) in [(0.95, "tie"), (0.94999, "lower_score")] {
            let h = cands(
                "",
                &[
                    hit("q", first, A, 0.95, 9, 0.95),
                    hit("q", second, A, score, 9, 0.95),
                ],
            );
            let text = mzlab_feat::flow_level::level_text(&[h.as_bytes()], &[]).unwrap();
            let doc = json::parse(text.as_bytes()).unwrap();
            let row = &doc.get("rows").unwrap().arr()[0];
            let rival = &row.get("rivals").unwrap().arr()[0];
            assert_eq!(rival.get("name").and_then(Value::str), Some(second));
            assert_eq!(rival.get("why").and_then(Value::str), Some(why));
        }
    }
}
