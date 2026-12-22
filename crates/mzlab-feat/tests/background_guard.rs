//! `table.background`: what stands in for a blank (an area constant across the files of a series that varies) and the isobaric guard (a row that `annot.level` or the
//! library names shows both names and is not raised by a series or a constant area). Invented rows, placed on ions of the built-in lists.

use mzlab_core::json::{parse, Value};
use mzlab_feat::background::{background_text_ms2, Ms2};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

const LISTS: &[u8] = include_bytes!("../../../mzlab/web/contaminanti.json");
const FILES: usize = 5;

/// The m/z of the `n`-th member of the PEG `[M+Na]+` series, or of diethyl phthalate `[M+H]+` with `n` 0.
fn listed(n: i64) -> f64 {
    if n == 0 {
        223.09649
    } else {
        44.026215 * n as f64 + 18.010565 + 22.989218
    }
}

/// Row ids 1.. in this order: phthalate with the areas `first`, three PEG, then twelve rows that match nothing and grow by `step` from file to file.
fn table(first: [f64; FILES], step: f64) -> Vec<u8> {
    let mut t = Aligned::with_capacity(FILES, 16);
    let mut push = |mz: f64, areas: [f64; FILES]| {
        t.mz.push(mz);
        t.rt.push(2.0 + t.rt.len() as f64 * 0.5);
        for a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    };
    let grow = |b: f64| std::array::from_fn(|k| b * (1.0 + step * k as f64));
    push(listed(0), first);
    for n in [5, 6, 7] {
        push(listed(n), grow(4e5));
    }
    for k in 0..12 {
        push(600.3111 + 7.1 * k as f64, grow(1e6 + 1e4 * k as f64));
    }
    let inputs = (0..FILES)
        .map(|k| (format!("s{k}.mzML"), String::new()))
        .collect();
    let origin = Origin {
        inputs,
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

const FLAT: [f64; FILES] = [1e6, 1.1e6, 0.95e6, 1.05e6, 1e6];

fn row(text: &str, id: f64) -> Value {
    let doc = parse(text.as_bytes()).unwrap();
    let rows = doc.get("rows").unwrap().arr();
    let r = rows
        .iter()
        .find(|r| r.get("id").and_then(Value::f64) == Some(id));
    r.unwrap_or_else(|| panic!("row {id} not listed: {text}"))
        .clone()
}

fn field(r: &Value, k: &str) -> String {
    r.get(k).and_then(Value::str).unwrap_or("-").to_string()
}

fn run(table: &[u8], ms2: Option<Ms2>, levels: &str) -> String {
    background_text_ms2(&[], table, &[], LISTS, ms2, levels.as_bytes()).unwrap()
}

#[test]
fn an_area_constant_across_a_series_that_varies_is_likely() {
    let text = run(&table(FLAT, 1.0), None, "");
    let r = row(&text, 1.0);
    assert_eq!(field(&r, "bg_level"), "mass+blank");
    assert!(field(&r, "bg_reason").contains("constant across 5 files"));
    // missing in one file, or different among the files: not constant
    for other in [[1e6, 1e6, 0.0, 1e6, 1e6], [1e6, 2e6, 4e6, 1e6, 5e5]] {
        let text = run(&table(other, 1.0), None, "");
        assert_eq!(field(&row(&text, 1.0), "bg_level"), "mass");
    }
    // replicates: every row is constant, so it says nothing
    let text = run(&table(FLAT, 0.01), None, "");
    assert_eq!(field(&row(&text, 1.0), "bg_level"), "mass");
    assert!(text.contains("constant across the files is not judged"));
}

#[test]
fn an_identity_shows_both_names_and_is_not_overridden() {
    let levels = r#"{"format":"annot/1","rows":[{"id":"1","level":"2a","name":"Inventol"},{"id":"2","level":"1","name":"Inventone"},{"id":"3","level":"3b","name":"Inventide"},{"id":"4","level":"5","name":""}]}"#;
    let text = run(&table(FLAT, 1.0), None, levels);
    let got: Vec<(String, String)> = (1..=4)
        .map(|i| row(&text, f64::from(i)))
        .map(|r| (field(&r, "bg_identity"), field(&r, "bg_level")))
        .collect();
    let want = [
        ("Inventol", "mass"),
        ("Inventone", "mass"),
        ("Inventide", "mass+series"),
        ("-", "mass+series"),
    ];
    for (g, w) in got.iter().zip(want) {
        assert_eq!((g.0.as_str(), g.1.as_str()), w, "{text}");
    }
    let r = row(&text, 1.0);
    assert!(field(&r, "bg_ion").contains("phthalate"));
    assert_eq!(field(&r, "bg_identity_level"), "2a");
    assert!(!run(&table(FLAT, 1.0), None, "").contains("bg_identity"));
    // another document is refused
    let t = table(FLAT, 1.0);
    let e = background_text_ms2(&[], &t, &[], LISTS, None, b"{\"format\":\"x\"}").unwrap_err();
    assert_eq!(e.key, "error.badStatInput");
}

#[test]
fn a_library_identity_over_the_cut_is_not_overridden_by_a_series() {
    let keys = br#"{"format":"contaminants/1","entries":[["AAAAAAAAAAAAAA",["environment"]]]}"#;
    let hits = br#"{"format":"candidates/1","algorithm":"spectral_entropy","hits":[
        {"query":"2","name":"Inventone","inchikey":"BBBBBBBBBBBBBB-UHFFFAOYSA-N","score":0.9,"shared":6},
        {"query":"3","name":"Inventide","inchikey":"CCCCCCCCCCCCCC-UHFFFAOYSA-N","score":0.3,"shared":1}]}"#;
    let text = run(&table(FLAT, 1.0), Ms2::of(hits, keys).unwrap(), "");
    assert_eq!(field(&row(&text, 2.0), "bg_level"), "mass");
    assert_eq!(field(&row(&text, 2.0), "bg_hit"), "Inventone");
    assert_eq!(field(&row(&text, 3.0), "bg_level"), "mass+series");
}
