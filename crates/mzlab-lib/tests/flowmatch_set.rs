//! `table.match` against several libraries (`flowmatch::match_json_set`): a spectrum found in more than one file is one candidate that names its file and the others,
//! one file gives the bytes of `match_json`, and the set holds at most 16 files. The libraries are small MSP texts made here.
#![cfg(feature = "flow")]

use mzlab_core::json::{parse, Value};
use mzlab_lib::flowmatch::{match_json, match_json_set};

const PARAMS: &str = r#"{"precursor_ppm":10,"tol_da":0.02,"tol_ppm":0,"top_n":5,"min_score":0,"min_shared":1,"rt_tol":0,"decoys":"none"}"#;

const KEY_A: &str = "AAAAAAAAAAAAAA-UHFFFAOYSA-N";
const KEY_B: &str = "BBBBBBBBBBBBBB-UHFFFAOYSA-N";
const KEY_C: &str = "CCCCCCCCCCCCCC-UHFFFAOYSA-N";

const PEAKS_A: [(f64, f64); 6] = [
    (60.05, 900.0),
    (71.10, 400.0),
    (83.20, 700.0),
    (95.15, 300.0),
    (110.30, 1000.0),
    (120.25, 250.0),
];
const PEAKS_B: [(f64, f64); 6] = [
    (55.10, 500.0),
    (77.30, 900.0),
    (89.15, 350.0),
    (101.40, 800.0),
    (130.20, 1000.0),
    (141.10, 200.0),
];
const PEAKS_C: [(f64, f64); 6] = [
    (58.20, 800.0),
    (66.05, 300.0),
    (92.30, 1000.0),
    (105.10, 450.0),
    (115.20, 600.0),
    (150.35, 350.0),
];

fn entry(name: &str, key: &str, prec: f64, peaks: &[(f64, f64)]) -> String {
    let mut s = format!(
        "Name: {name}\nInChIKey: {key}\nPrecursorMZ: {prec}\nIon_mode: Positive\nNum Peaks: {}\n",
        peaks.len()
    );
    for (m, i) in peaks {
        s += &format!("{m} {i}\n");
    }
    s + "\n"
}

fn query(title: &str, prec: f64, peaks: &[(f64, f64)]) -> String {
    let mut s = format!("BEGIN IONS\nTITLE={title}\nPEPMASS={prec}\nCHARGE=1+\nIONMODE=Positive\n");
    for (m, i) in peaks {
        s += &format!("{m} {i}\n");
    }
    s + "END IONS\n"
}

/// File one holds A and C, file two holds A (the same spectrum) and B.
fn files() -> (String, String) {
    let one = entry("alpha", KEY_A, 250.1, &PEAKS_A) + &entry("gamma", KEY_C, 310.2, &PEAKS_C);
    let two = entry("alpha again", KEY_A, 250.1, &PEAKS_A) + &entry("beta", KEY_B, 280.3, &PEAKS_B);
    (one, two)
}

fn hits(text: &str) -> Vec<Value> {
    parse(text.as_bytes())
        .unwrap()
        .get("hits")
        .unwrap()
        .arr()
        .to_vec()
}

fn text_of<'a>(h: &'a Value, key: &str) -> &'a str {
    h.get(key).and_then(|v| v.str()).unwrap_or("")
}

fn also(h: &Value) -> Vec<&str> {
    h.get("also_in")
        .unwrap()
        .arr()
        .iter()
        .filter_map(|v| v.str())
        .collect()
}

fn run(libs: &[(&str, &str)], q: &str, params: &str) -> String {
    let files: Vec<(&str, &[u8])> = libs.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
    match_json_set(
        "table.match",
        "spectral_entropy",
        params,
        ("rows.mgf", q.as_bytes()),
        &files,
    )
    .unwrap()
}

#[test]
fn a_spectrum_in_two_files_is_one_candidate_that_names_both() {
    let (one, two) = files();
    let q = query("7", 250.1, &PEAKS_A);
    let out = run(&[("one.msp", &one), ("two.msp", &two)], &q, PARAMS);
    let h = hits(&out);
    let alpha: Vec<_> = h
        .iter()
        .filter(|x| text_of(x, "inchikey") == KEY_A)
        .collect();
    assert_eq!(alpha.len(), 1, "{out}");
    assert_eq!(text_of(alpha[0], "query"), "q0");
    assert_eq!(text_of(alpha[0], "library_file"), "one.msp");
    assert_eq!(also(alpha[0]), ["two.msp"]);
}

#[test]
fn the_first_file_names_the_candidate_and_the_order_decides_it() {
    let (one, two) = files();
    let q = query("1", 250.1, &PEAKS_A);
    let out = run(&[("two.msp", &two), ("one.msp", &one)], &q, PARAMS);
    let h = hits(&out);
    assert_eq!(h.len(), 1, "{out}");
    assert_eq!(text_of(&h[0], "library_file"), "two.msp");
    assert_eq!(also(&h[0]), ["one.msp"]);
}

/// The same spectrum is marked Orbitrap in one file and QTOF in the other: the filter picks the copy that passes, whatever the order of the files.
#[test]
fn the_instrument_filter_does_not_depend_on_the_order_of_the_files() {
    let mark = |t: &str, inst: &str| {
        t.replacen("Ion_mode", &format!("Instrument_type: {inst}\nIon_mode"), 1)
    };
    let a = mark(&entry("alpha", KEY_A, 250.1, &PEAKS_A), "Orbitrap");
    let b = mark(&entry("alpha", KEY_A, 250.1, &PEAKS_A), "QTOF");
    let q = query("1", 250.1, &PEAKS_A);
    let params = PARAMS.replace("\"top_n\"", "\"instrument_contains\":\"qtof\",\"top_n\"");
    for libs in [
        [("a.msp", a.as_str()), ("b.msp", b.as_str())],
        [("b.msp", b.as_str()), ("a.msp", a.as_str())],
    ] {
        let out = run(&libs, &q, &params);
        let h = hits(&out);
        assert_eq!(h.len(), 1, "{libs:?} {out}");
        assert_eq!(text_of(&h[0], "library_file"), "b.msp", "{out}");
    }
    let only = run(&[("b.msp", b.as_str())], &q, &params);
    assert_eq!(hits(&only).len(), 1);
    let none = run(
        &[("a.msp", a.as_str()), ("b.msp", b.as_str())],
        &q,
        &params.replace("qtof", "ion trap"),
    );
    assert!(hits(&none).is_empty(), "{none}");
}

#[test]
fn a_spectrum_in_one_file_has_no_other_file() {
    let (one, two) = files();
    let q = query("1", 280.3, &PEAKS_B) + &query("2", 310.2, &PEAKS_C);
    let out = run(&[("one.msp", &one), ("two.msp", &two)], &q, PARAMS);
    let h = hits(&out);
    let beta = h.iter().find(|x| text_of(x, "inchikey") == KEY_B).unwrap();
    assert_eq!(
        (text_of(beta, "library_file"), also(beta)),
        ("two.msp", vec![])
    );
    let gamma = h.iter().find(|x| text_of(x, "inchikey") == KEY_C).unwrap();
    assert_eq!(
        (text_of(gamma, "library_file"), also(gamma)),
        ("one.msp", vec![])
    );
}

/// The same compound with another spectrum (not the same six highest peaks) is not a duplicate: both stay, each in its own file.
#[test]
fn another_spectrum_of_the_same_compound_stays_apart() {
    let (one, _) = files();
    let mut peaks = PEAKS_A.to_vec();
    peaks.push((130.0, 2000.0));
    let other = entry("alpha other energy", KEY_A, 250.1, &peaks);
    let q = query("1", 250.1, &PEAKS_A);
    let out = run(&[("one.msp", &one), ("other.msp", &other)], &q, PARAMS);
    let h = hits(&out);
    assert_eq!(
        h.iter().filter(|x| text_of(x, "inchikey") == KEY_A).count(),
        2,
        "{out}"
    );
    assert!(h.iter().all(|x| also(x).is_empty()), "{out}");
}

#[test]
fn one_file_gives_the_bytes_of_match_json_and_no_file_field() {
    let (one, _) = files();
    let q = query("1", 250.1, &PEAKS_A);
    let single = run(&[("one.msp", &one)], &q, PARAMS);
    let plain = match_json(
        "table.match",
        "spectral_entropy",
        PARAMS,
        ("rows.mgf", q.as_bytes()),
        ("one.msp", one.as_bytes()),
    )
    .unwrap();
    assert_eq!(single, plain);
    assert!(!single.contains("library_file") && !single.contains("also_in"));
}

#[test]
fn the_decoy_counts_run_over_all_the_files() {
    let (one, two) = files();
    let q = query("1", 250.1, &PEAKS_A) + &query("2", 280.3, &PEAKS_B);
    let params = PARAMS.replace(r#""decoys":"none""#, r#""decoys":"spectrum""#);
    let out = run(&[("one.msp", &one), ("two.msp", &two)], &q, &params);
    let h = hits(&out);
    assert!(
        h.iter().all(|x| !text_of(x, "id").starts_with("DECOY:")),
        "{out}"
    );
    assert!(
        h.iter()
            .any(|x| x.get("decoy_q").is_some_and(|q| q.f64().is_some())),
        "{out}"
    );
}

#[test]
fn more_than_sixteen_files_are_refused_and_none_too() {
    let (one, _) = files();
    let libs: Vec<(&str, &str)> = (0..17).map(|_| ("one.msp", one.as_str())).collect();
    let files: Vec<(&str, &[u8])> = libs.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
    let err = match_json_set(
        "table.match",
        "spectral_entropy",
        PARAMS,
        ("q.mgf", b""),
        &files,
    )
    .unwrap_err();
    assert!(err.contains("err.flow.match.libraries"), "{err}");
    let err = match_json_set(
        "table.match",
        "spectral_entropy",
        PARAMS,
        ("q.mgf", b""),
        &[],
    )
    .unwrap_err();
    assert!(err.contains("err.flow.match.library"), "{err}");
}
