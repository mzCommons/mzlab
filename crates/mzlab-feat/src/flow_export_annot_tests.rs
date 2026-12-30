//! Tests of `export.annotations`: invented fixtures (4 features, a library, an in silico file, a screen, formulas and an `annot/1`), the exact CSV and its variants.

use super::*;
use crate::aligned::{Aligned, CELL_DETECTED};
use crate::recipe::Recipe;
use crate::store::{write_table, Origin};

fn table() -> Vec<u8> {
    let mut t = Aligned::with_capacity(1, 4);
    for (mz, rt) in [(200.1, 1.5), (250.2, 2.5), (300.3, 3.5), (350.4, 4.5)] {
        t.mz.push(mz);
        t.rt.push(rt);
        t.area.push(1e6);
        t.height.push(1e5);
        t.apex_rt.push(rt as f32);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    write_table(&t, &Recipe::default(), &Origin::default())
}

fn hit(q: &str, name: &str, score: f64, silico: bool) -> String {
    let (source, alg, ion) = if silico {
        ("insilico", "fragmenter", "\"ion\":\"[M+Na]+\"")
    } else {
        let scan = "\"spectrum\":{\"ref\":\"a.mzML:scan=1\",\"mz\":47.0491,\"adduct\":\"[M+H]+\"}";
        ("library", "spectral_entropy", scan)
    };
    format!("{{\"query\":\"{q}\",{ion},\"id\":\"L\",\"name\":\"{name}\",\"inchikey\":\"AAAAAAAAAAAAAA-BBBBBBBBBB-N\",\"smiles\":\"C\",\"formula\":\"C2H6\",\"score\":{score},\"shared\":5,\"mass_ppm\":1.25,\"precursor_delta\":0,\"source\":\"{source}\",\"algorithm\":\"{alg}\"}}")
}

fn library() -> String {
    let mut hits: Vec<String> = (0..3)
        .map(|k| hit("1", &format!("lib1-{k}"), 0.9 - 0.1 * k as f64, false))
        .collect();
    hits.push(hit("4", "lib4", 0.65, false));
    hits.extend((0..12).map(|k| hit("2", &format!("lib2-{k:02}"), 0.99 - 0.01 * k as f64, false)));
    format!("{{\"format\":\"candidates/1\",\"step\":\"spectra.match@1\",\"algorithm\":\"spectral_entropy\",\"hits\":[{}]}}", hits.join(","))
}

fn silico() -> String {
    let hits = [hit("1", "sil-a", 0.4, true), hit("1", "sil-b", 0.5, true)];
    format!("{{\"format\":\"candidates/1\",\"step\":\"spectra.insilico@1\",\"algorithm\":\"fragmenter\",\"hits\":[{}]}}", hits.join(","))
}

fn screen() -> String {
    let cand = |name: &str, ik: &str, m: u32, lists: &str| {
        format!("{{\"skeleton\":\"\",\"inchikey\":\"{ik}\",\"name\":\"{name}\",\"smiles\":\"C\",\"neutral_mass\":100,\"rt_diff_min\":0.1,\"fragments_listed\":3,\"fragments_matched\":{m},\"fragment_mz\":[],\"files\":[0],\"memberships\":[{lists}]}}")
    };
    let member =
        "{\"list\":\"eu-pfas\",\"entry_ref\":\"1\",\"form\":\"x\",\"group\":false,\"attr\":\"\"}";
    format!("{{\"format\":\"screen/1\",\"hits\":[{{\"feature\":3,\"mz\":300.3,\"adduct\":\"[M+H]+\",\"delta_ppm\":-0.5,\"formula\":\"C3H8O\",\"level\":5,\"candidates\":[{},{}]}}]}}", cand("iso-a", "CCCCCCCCCCCCCC-DDDDDDDDDD-N", 1, ""), cand("iso-b", "EEEEEEEEEEEEEE-FFFFFFFFFF-N", 2, member))
}

fn formulas() -> String {
    let f = |id: u32, neutral: &str| {
        format!("{{\"id\":\"{id}\",\"mz\":1,\"rt\":1,\"file\":\"f\",\"ion\":\"[M+H]+\",\"scan\":1,\"result\":{{\"candidates\":[{{\"formula\":\"C2H7+\",\"neutral\":\"{neutral}\",\"mz_calc\":1,\"error_ppm\":0.75,\"rdb\":0,\"score\":0.8,\"confidence\":0.5}}]}}}}")
    };
    format!(
        "{{\"format\":\"formulas/1\",\"step\":\"formula.ms1@1\",\"features\":[{},{},{}]}}",
        f(1, "C2H6"),
        f(2, "C3H8"),
        f(3, "C3H8O")
    )
}

fn annot() -> String {
    let row = |id: u32, level: &str, why: &str| {
        format!("{{\"id\":\"{id}\",\"level\":\"{level}\",\"why\":\"{why}\",\"gates\":[]}}")
    };
    let std = "{\"id\":\"1\",\"level\":\"1\",\"why\":\"standard\",\"name\":\"Std\",\"entry\":\"ZZZZZZZZZZZZZZ-YYYYYYYYYY-N\",\"standard\":{\"name\":\"Std\",\"rt\":1.5,\"adduct\":\"[M+H]+\",\"ran\":true,\"gates\":[{\"id\":\"stdrt\",\"ok\":true,\"value\":0.05,\"threshold\":0.2},{\"id\":\"stdscore\",\"ok\":true,\"value\":0.95,\"threshold\":0.7},{\"id\":\"stdppm\",\"ok\":true,\"value\":1.1,\"threshold\":5}]},\"gates\":[]}";
    format!(
        "{{\"format\":\"annot/1\",\"rows\":[{},{},{},{}]}}",
        std,
        row(2, "2a", "2a"),
        row(3, "3a", "suspect_fragments"),
        row(4, "5", "none")
    )
}

fn run(p: &Params, with_annot: bool, extra: &str) -> Made {
    let (l, s, f, a, e) = (library(), silico(), screen(), formulas(), annot());
    let tab = table();
    let cands = [
        ("match.json", l.as_bytes()),
        ("insilico.json", s.as_bytes()),
        ("extra.json", extra.as_bytes()),
    ];
    let inputs = Inputs {
        table: &tab,
        candidates: if extra.is_empty() {
            &cands[..2]
        } else {
            &cands
        },
        screen: &[("screen.json", f.as_bytes())],
        formulas: &[("formulas.json", a.as_bytes())],
        annot: with_annot.then_some(("annot.json", e.as_bytes())),
    };
    export_made(p, &inputs).unwrap()
}

fn params(top: usize, min: &str, sep: char) -> Params {
    Params {
        top_per_method: top,
        min_level: min.into(),
        separator: sep,
    }
}

#[test]
fn the_csv_is_exact() {
    let made = run(&params(10, "", ','), true, "");
    assert_eq!(made.unjoined, 0);
    assert_eq!(
        made.csv,
        include_str!("../tests/golden/export_annotations.csv")
    );
}

#[test]
fn a_feature_keeps_at_most_top_per_method_rows_of_a_method() {
    let rows = |top| {
        run(&params(top, "", ','), true, "")
            .csv
            .lines()
            .filter(|l| l.starts_with("2,") && l.contains(",library,"))
            .count()
    };
    assert_eq!(rows(10), 10);
    assert_eq!(rows(3), 3);
}

#[test]
fn min_level_drops_the_features_below_it() {
    let csv = run(&params(10, "3a", ','), true, "").csv;
    assert!(csv.lines().skip(1).all(|l| !l.starts_with("4,")));
    assert!(csv.lines().any(|l| l.starts_with("3,")));
}

#[test]
fn a_bad_min_level_is_an_error() {
    let tab = table();
    let inputs = Inputs {
        table: &tab,
        ..Inputs::default()
    };
    assert_eq!(
        export_made(&params(10, "9z", ','), &inputs)
            .err()
            .unwrap()
            .key,
        "err.flow.annotations.level"
    );
}

#[test]
fn the_semicolon_only_changes_the_separator() {
    let comma = run(&params(10, "", ','), true, "").csv;
    let semi = run(&params(10, "", ';'), true, "").csv;
    assert_eq!(comma.replace(',', ";"), semi);
}

#[test]
fn without_annot_the_level_columns_are_empty() {
    let csv = run(&params(10, "", ','), false, "").csv;
    for l in csv.lines().skip(1) {
        let c: Vec<&str> = l.split(',').collect();
        assert_eq!((c[3], c[4]), ("", ""), "{l}");
    }
    assert!(csv.lines().count() > 1);
}

#[test]
fn a_query_that_cannot_be_joined_keeps_an_empty_feature_id_and_is_counted() {
    let extra = format!("{{\"format\":\"candidates/1\",\"step\":\"spectra.match@1\",\"algorithm\":\"cosine\",\"hits\":[{}]}}", hit("sample.12", "orphan", 0.7, false));
    let made = run(&params(10, "", ','), true, &extra);
    assert_eq!(made.unjoined, 1);
    let last = made.csv.lines().last().unwrap();
    assert!(last.starts_with(",,,,,library,1,orphan,"), "{last}");
    assert!(last.ends_with(",extra.json:sample.12,,,"), "{last}");
}

#[test]
fn the_scope_of_a_hit_and_the_label_of_tied_lipids_are_on_their_rows() {
    let annot = r#"{"format":"annot/1","rows":[{"id":"1","level":"2a","why":"2a","name":"PC 16:0/18:1","common_label":"PC 16:0_18:1"}]}"#;
    let hits = r#"{"format":"candidates/1","step":"spectra.match@1","algorithm":"cosine","hits":[{"query":"1","name":"PC 16:0/18:1","inchikey":"AAAAAAAAAAAAAA-BBBBBBBBBB-N","score":0.9,"evidence_scope":{"supported_resolution":"candidate","stereochemistry":"unconfirmed","basis":"exact_ms2"}}]}"#;
    let tab = table();
    let inputs = Inputs {
        table: &tab,
        candidates: &[("hits.json", hits.as_bytes())],
        annot: Some(("annot.json", annot.as_bytes())),
        ..Inputs::default()
    };
    let csv = export_made(&params(10, "", ','), &inputs).unwrap().csv;
    let row = csv.lines().nth(1).unwrap();
    assert!(
        row.ends_with(",hits.json,candidate,unconfirmed,PC 16:0_18:1"),
        "{row}"
    );
}

#[test]
fn the_packed_text_is_the_same_text() {
    let (l, a) = (library(), annot());
    let manifest = format!("[{{\"port\":\"candidates\",\"name\":\"match.json\",\"len\":{}}},{{\"port\":\"annot\",\"name\":\"annot.json\",\"len\":{}}}]", l.len(), a.len());
    let blob = [l.as_bytes(), a.as_bytes()].concat();
    let packed = export_text_packed("{}", &table(), &manifest, &blob).unwrap();
    let inputs = Inputs {
        table: &table(),
        candidates: &[("match.json", l.as_bytes())],
        annot: Some(("annot.json", a.as_bytes())),
        ..Inputs::default()
    };
    assert_eq!(
        packed,
        export_made(&Params::from_params(&[]), &inputs).unwrap().csv
    );
}

#[test]
fn the_lists_of_a_name_are_on_the_rows_of_that_name_only() {
    let member =
        |l: &str| format!("{{\"match\":\"InChIKey\",\"membership\":{{\"list\":\"{l}\"}}}}");
    let with = |entry: &str| {
        let row = format!(
            "{{\"id\":\"1\",\"level\":\"2a\",\"why\":\"2a\",\"entry\":\"{entry}\",\"regulatory\":[{},{},{}]}}",
            member("L1"),
            member("L2"),
            member("L1")
        );
        let (table, lib, sil) = (table(), library(), silico());
        let annot = format!("{{\"format\":\"annot/1\",\"rows\":[{row}]}}");
        let inp = Inputs {
            table: &table,
            candidates: &[("lib.json", lib.as_bytes()), ("sil.json", sil.as_bytes())],
            screen: &[],
            formulas: &[],
            annot: Some(("reg.json", annot.as_bytes())),
        };
        export_made(&params(1, "", ','), &inp).unwrap().csv
    };
    let listed = |csv: &str| csv.lines().filter(|l| l.contains(",L1|L2,")).count();
    // the best library hit and the best in silico one of feature 1 have the key of the name
    assert_eq!(listed(&with("AAAAAAAAAAAAAA-BBBBBBBBBB-N")), 2);
    assert_eq!(listed(&with("CCCCCCCCCCCCCC-DDDDDDDDDD-N")), 0);
}

#[test]
fn standard_row_prefers_standard_inchikey_and_rejects_non_inchikey_entry() {
    let tab = table();
    let annot_non_ik = r#"{"format":"annot/1","rows":[{"id":"1","level":"1","why":"standard","entry":"ACC-123","standard":{"name":"StdA","adduct":"[M+H]+","gates":[]}}]}"#;
    let csv_non_ik = export_made(
        &params(10, "", ','),
        &Inputs {
            table: &tab,
            annot: Some(("annot.json", annot_non_ik.as_bytes())),
            ..Inputs::default()
        },
    )
    .unwrap()
    .csv;
    let row = csv_non_ik.lines().nth(1).unwrap();
    assert!(row.contains(",standard,1,StdA,,"), "{row}");

    let annot_std_ik = r#"{"format":"annot/1","rows":[{"id":"1","level":"1","why":"standard","entry":"ACC-123","standard":{"name":"StdB","inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","adduct":"[M+H]+","gates":[]}}]}"#;
    let csv_std_ik = export_made(
        &params(10, "", ','),
        &Inputs {
            table: &tab,
            annot: Some(("annot.json", annot_std_ik.as_bytes())),
            ..Inputs::default()
        },
    )
    .unwrap()
    .csv;
    let row_b = csv_std_ik.lines().nth(1).unwrap();
    assert!(
        row_b.contains(",standard,1,StdB,ABCDEFGHIJKLMN-RRRRRRRRRR-N,"),
        "{row_b}"
    );
}

#[test]
fn candidate_falls_back_to_reference_inchikey_and_scopes_listed_in() {
    let tab = table();
    let cands = concat!(
        r#"{"format":"candidates/1","step":"spectra.match@1","algorithm":"cosine","hits":["#,
        r#"{"query":"1","name":"IsoR","inchikey":"","score":0.95,"reference":{"inchikey":"ABCDEFGHIJKLMN-RRRRRRRRRR-N"}}, "#,
        r#"{"query":"1","name":"IsoS","inchikey":"ABCDEFGHIJKLMN-SSSSSSSSSS-N","score":0.90},"#,
        r#"{"query":"1","name":"ConnOnly","inchikey":"ABCDEFGHIJKLMN","score":0.85},"#,
        r#"{"query":"1","name":"RawBad","inchikey":"NOT-A-KEY-123","score":0.80}"#,
        r#"]}"#,
    );
    let annot_ik = r#"{"format":"annot/1","rows":[{"id":"1","level":"2a","why":"2a","entry":"ABCDEFGHIJKLMN-RRRRRRRRRR-N","regulatory":[{"match":"InChIKey","membership":{"list":"REG1"}}]}]}"#;
    let csv = export_made(
        &params(10, "", ','),
        &Inputs {
            table: &tab,
            candidates: &[("lib.json", cands.as_bytes())],
            annot: Some(("annot.json", annot_ik.as_bytes())),
            ..Inputs::default()
        },
    )
    .unwrap()
    .csv;
    let lines: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(lines.len(), 4, "{csv}");
    assert!(
        lines[0].contains(",IsoR,ABCDEFGHIJKLMN-RRRRRRRRRR-N,") && lines[0].contains(",REG1,"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains(",IsoS,ABCDEFGHIJKLMN-SSSSSSSSSS-N,") && !lines[1].contains(",REG1,"),
        "{}",
        lines[1]
    );
    assert!(
        lines[2].contains(",ConnOnly,ABCDEFGHIJKLMN,") && !lines[2].contains(",REG1,"),
        "{}",
        lines[2]
    );
    assert!(
        lines[3].contains(",RawBad,NOT-A-KEY-123,") && !lines[3].contains(",REG1,"),
        "{}",
        lines[3]
    );

    // A non-InChIKey entry must never attach regulatory lists even if a candidate shares the text.
    let cands_acc = r#"{"format":"candidates/1","step":"spectra.match@1","algorithm":"cosine","hits":[{"query":"1","name":"Acc","inchikey":"ACC-1","score":0.9}]}"#;
    let annot_acc = r#"{"format":"annot/1","rows":[{"id":"1","level":"2a","why":"2a","entry":"ACC-1","regulatory":[{"match":"name","membership":{"list":"REG1"}}]}]}"#;
    let csv_acc = export_made(
        &params(10, "", ','),
        &Inputs {
            table: &tab,
            candidates: &[("lib.json", cands_acc.as_bytes())],
            annot: Some(("annot.json", annot_acc.as_bytes())),
            ..Inputs::default()
        },
    )
    .unwrap()
    .csv;
    assert!(!csv_acc.contains(",REG1,"), "{csv_acc}");
}

#[test]
fn only_level_one_standards_export_rt_alternatives_without_reranking() {
    let tab = table();
    let export = |level: &str, items: &str, sep| {
        let annot = r#"{"format":"annot/1","rows":[{"id":"1","level":"LEVEL","standard":{"name":"Chosen","isomers":ITEMS}},{"id":"2","level":"1","standard":{"name":"Other"}}]}"#
            .replace("LEVEL", level).replace("ITEMS", items);
        export_made(
            &params(10, "", sep),
            &Inputs {
                table: &tab,
                annot: Some(("annot.json", annot.as_bytes())),
                ..Inputs::default()
            },
        )
        .unwrap()
        .csv
    };
    let items = r#"[{"name":"A, B; C","inchikey":"KEY-A","rt":1.5},{"name":"D","inchikey":"KEY-D","rt":1.6}]"#;
    for sep in [',', ';'] {
        let original = export("1", "[]", sep);
        assert!(!original.contains("standard_isomers"));
        assert_eq!(export("2a", items, sep), export("2a", "[]", sep));
        let expected = original
            .lines()
            .zip(["standard_isomers", &quote(items, sep), ""])
            .map(|(line, extra)| format!("{line}{sep}{extra}\n"))
            .collect::<String>();
        assert_eq!(export("1", items, sep), expected);
    }
}
