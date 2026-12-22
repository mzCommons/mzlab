//! `table.background` with library hits (#6141): invented candidates of `table.match` (query = row id) and an invented contaminant set decide the spectrum evidence of the
//! rows matched by mass. A matching spectrum of a listed contaminant is `mass+spectrum`; a different one keeps the level and shows its numbers; an identity outside the set
//! is shown first; a row with no hit says so; hits without the set (or the reverse) are refused; the same bytes come out twice and without hits nothing changes.

use mzlab_core::json::{parse, Value};
use mzlab_feat::background::{background_text, background_text_ms2, Ms2};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const LISTS: &[u8] = include_bytes!("../../../mzlab/web/contaminanti.json");

/// The m/z of an ion of the built-in lists, by list, ion id, adduct and repeat count.
fn ion(list: &str, id: &str, adduct: &str, n: Option<i64>) -> f64 {
    let doc = parse(LISTS).unwrap();
    let mut l = doc.get("lists").unwrap().arr().iter();
    let l = l
        .find(|l| l.get("id").and_then(Value::str) == Some(list))
        .unwrap();
    let items = l.get("items").unwrap().arr().iter();
    let mut found = items.filter(|i| {
        i.get("id").and_then(Value::str) == Some(id)
            && i.get("adduct").and_then(Value::str) == Some(adduct)
            && n.is_none_or(|n| {
                i.get("series")
                    .and_then(|s| s.get("n"))
                    .and_then(Value::f64)
                    == Some(n as f64)
            })
    });
    found
        .next()
        .and_then(|i| i.get("mz").and_then(Value::f64))
        .unwrap()
}

/// Four rows on listed ions (caffeine, diethyl phthalate, PEG 5 and 6) and one that matches nothing; one file, positive mode.
fn table() -> Vec<u8> {
    let mut mz = [
        ion("environment", "caffeine", "[M+H]+", None),
        ion("additives", "dep", "[M+H]+", None),
        ion("keller", "peg", "[M+Na]+", Some(5)),
        ion("keller", "peg", "[M+Na]+", Some(6)),
        301.1234,
    ];
    mz.sort_by(f64::total_cmp);
    let mut t = Aligned::with_capacity(1, mz.len());
    for (i, m) in mz.iter().enumerate() {
        t.mz.push(*m);
        t.rt.push(2.0 + i as f64);
        t.area.push(1e6);
        t.height.push(1e5);
        t.apex_rt.push(5.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let origin = Origin {
        inputs: vec![("a.mzML".into(), String::new())],
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn rows_of(text: &str) -> Vec<Value> {
    parse(text.as_bytes())
        .unwrap()
        .get("rows")
        .unwrap()
        .arr()
        .to_vec()
}

/// The row whose ion starts with `name`.
fn row<'a>(rows: &'a [Value], name: &str) -> &'a Value {
    let starts = |r: &&Value| {
        r.get("bg_ion")
            .and_then(Value::str)
            .is_some_and(|s| s.starts_with(name))
    };
    rows.iter()
        .find(starts)
        .unwrap_or_else(|| panic!("{name} not listed"))
}

fn id_of(rows: &[Value], name: &str) -> i64 {
    row(rows, name).get("id").and_then(Value::f64).unwrap() as i64
}

/// A `candidates/1` text: (row id, name, InChIKey, score, shared peaks).
fn hits(alg: &str, list: &[(i64, &str, &str, f64, u32)]) -> String {
    let items: Vec<String> = list
        .iter()
        .map(|(q, n, k, s, p)| {
            format!(r#"{{"query":"{q}","name":"{n}","inchikey":"{k}","score":{s},"shared":{p}}}"#)
        })
        .collect();
    format!(
        r#"{{"format":"candidates/1","algorithm":"{alg}","hits":[{}]}}"#,
        items.join(",")
    )
}

const KEYS: &str = r#"{"format":"contaminants/1","entries":[["AAAAAAAAAAAAAA",["environment"]],["BBBBBBBBBBBBBB",["additives"]]]}"#;

fn run(candidates: &str) -> String {
    let ms2 = Ms2::of(candidates.as_bytes(), KEYS.as_bytes()).unwrap();
    background_text_ms2(&[], &table(), &[], LISTS, ms2, &[]).unwrap()
}

#[test]
fn a_matching_spectrum_of_a_listed_contaminant_gives_mass_plus_spectrum() {
    let plain = background_text(&[], &table(), &[], LISTS).unwrap();
    let rows = rows_of(&plain);
    assert_eq!(rows.len(), 4, "{plain}");
    let (caf, dep, p5) = (
        id_of(&rows, "caffeine"),
        id_of(&rows, "diethyl phthalate"),
        id_of(&rows, "PEG"),
    );
    let c = hits(
        "spectral_entropy",
        &[
            (caf, "Caffeine", "AAAAAAAAAAAAAA-UHFFFAOYSA-N", 0.91, 5),
            (
                caf,
                "Caffeine isomer",
                "CCCCCCCCCCCCCC-UHFFFAOYSA-N",
                0.50,
                4,
            ),
            (
                dep,
                "Diethyl phthalate",
                "BBBBBBBBBBBBBB-UHFFFAOYSA-N",
                0.41,
                2,
            ),
            (p5, "Some drug", "DDDDDDDDDDDDDD-UHFFFAOYSA-N", 0.88, 6),
        ],
    );
    let text = run(&c);
    let rows = rows_of(&text);
    let caf = row(&rows, "caffeine");
    assert_eq!(
        caf.get("bg_level").and_then(Value::str),
        Some("mass+spectrum"),
        "{text}"
    );
    assert_eq!(caf.get("bg_ms2").and_then(Value::str), Some("matches"));
    assert!(caf
        .get("bg_reason")
        .and_then(Value::str)
        .unwrap()
        .contains("spectrum matches Caffeine: entropy 0.91, 5 peaks"));
    // a different spectrum keeps the level of the mass and shows its numbers
    let dep = row(&rows, "diethyl phthalate");
    assert_eq!(dep.get("bg_level").and_then(Value::str), Some("mass"));
    assert_eq!(dep.get("bg_ms2").and_then(Value::str), Some("differs"));
    assert!(dep
        .get("bg_reason")
        .and_then(Value::str)
        .unwrap()
        .contains("spectrum differs: entropy 0.41, 2 peaks"));
    // an identity outside the set is shown first and the mass match stays
    let peg = rows
        .iter()
        .find(|r| r.get("id").and_then(Value::f64) == Some(p5 as f64))
        .unwrap();
    assert_eq!(peg.get("bg_ms2").and_then(Value::str), Some("identity"));
    assert_eq!(peg.get("bg_level").and_then(Value::str), Some("mass"));
    let why = peg.get("bg_reason").and_then(Value::str).unwrap();
    assert!(
        why.contains("library identity Some drug") && why.contains("also matches"),
        "{why}"
    );
    // the row with no hit says so; the numbers of the summary add up
    let none = rows
        .iter()
        .find(|r| r.get("bg_ms2").and_then(Value::str) == Some("none"))
        .unwrap();
    assert!(none
        .get("bg_reason")
        .and_then(Value::str)
        .unwrap()
        .contains("no library hit"));
    assert!(text.contains("\"mass+spectrum\":1"), "{text}");
    assert_eq!(text, run(&c), "same bytes twice");
}

#[test]
fn hits_not_scored_by_entropy_give_no_spectrum_level() {
    let rows = rows_of(&background_text(&[], &table(), &[], LISTS).unwrap());
    let caf = id_of(&rows, "caffeine");
    let text = run(&hits(
        "cosine",
        &[(caf, "Caffeine", "AAAAAAAAAAAAAA-UHFFFAOYSA-N", 0.99, 9)],
    ));
    let rows = rows_of(&text);
    assert_eq!(
        row(&rows, "caffeine").get("bg_ms2").and_then(Value::str),
        Some("unrated")
    );
    assert_eq!(
        row(&rows, "caffeine").get("bg_level").and_then(Value::str),
        Some("mass"),
        "{text}"
    );
}

#[test]
fn the_hits_and_the_set_come_together_or_not_at_all() {
    assert!(Ms2::of(&[], &[]).unwrap().is_none());
    assert_eq!(
        Ms2::of(b"{}", &[]).err().unwrap().key,
        "err.flow.port.missing"
    );
    assert_eq!(
        Ms2::of(&[], b"{}").err().unwrap().key,
        "err.flow.port.missing"
    );
    // files of another format are refused
    let bad = Ms2::of(b"{\"hits\":[]}", b"{\"format\":\"other\"}").unwrap();
    assert_eq!(
        background_text_ms2(&[], &table(), &[], LISTS, bad, &[])
            .unwrap_err()
            .key,
        "error.badStatInput"
    );
}

#[test]
fn without_hits_the_text_has_no_spectrum_member() {
    let text = background_text(&[], &table(), &[], LISTS).unwrap();
    assert!(
        !text.contains("bg_ms2") && !text.contains("mass+spectrum"),
        "{text}"
    );
}
