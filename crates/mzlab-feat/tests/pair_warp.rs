//! `features.pair@1` with the RT map (`rt_warp`) on two synthetic `.mzfeat` tables whose RT axes differ (negative = 1.02 t + 0.3 min of the positive,
//! invented neutral masses) plus a decoy at the mass of one species, 0.05 min from its positive ion on the raw axes: without the map only the decoy
//! pairs, with it every species pairs and the decoy does not. The committed tables and texts are the golden of the engine, the CLI and the `flowtab`
//! `.wasm` (`tests/test_flowtab_pair_wasm.py`); `MZLAB_UPDATE_PAIR=1 cargo test -p mzlab-feat --test pair_warp` rewrites them.
#[path = "shared/pair_table.rs"]
mod pair_table;

mod version_free;
use pair_table::table;
use version_free::version_free;

use mzlab_core::json::{parse, Value};
use mzlab_feat::pair::pair_text;

const H: f64 = 1.007276;

fn mass(k: usize) -> f64 {
    150.05 + 20.1 * k as f64
}

fn tables() -> [(&'static str, Vec<u8>); 2] {
    let pos: Vec<(f64, f64)> = (1..=9).map(|k| (mass(k) + H, k as f64)).collect();
    let mut neg: Vec<(f64, f64)> = (1..=9)
        .map(|k| (mass(k) - H, 1.02 * k as f64 + 0.3))
        .collect();
    neg.push((mass(5) - H, 5.05));
    [
        ("pos-shift.mzfeat", table(&pos)),
        ("neg-shift.mzfeat", table(&neg)),
    ]
}

fn pair(params: &[(&str, &str)]) -> mzlab_feat::pair::Made {
    let t = tables();
    let p: Vec<(String, Value)> = params
        .iter()
        .map(|(k, v)| (k.to_string(), Value::Str(v.to_string())))
        .collect();
    pair_text(&p, (t[0].0, &t[0].1), (t[1].0, &t[1].1)).unwrap()
}

fn count(m: &mzlab_feat::pair::Made, k: &str) -> f64 {
    let v = parse(m.doc.as_bytes()).unwrap();
    v.get("counts")
        .unwrap()
        .get(k)
        .and_then(Value::f64)
        .unwrap()
}

#[test]
fn the_map_finds_the_species_and_drops_the_decoy() {
    let off = pair(&[]);
    assert_eq!(count(&off, "pairs"), 1.0);
    let on = pair(&[("rt_warp", "piecewise")]);
    assert_eq!(count(&on, "pairs"), 9.0);
    assert_eq!(count(&on, "neg_unmatched"), 1.0);
    assert_eq!(on.doc, pair(&[("rt_warp", "piecewise")]).doc);
}

#[test]
fn the_golden_text_is_the_engine_text() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/pair");
    let m = pair(&[("rt_warp", "piecewise")]);
    if std::env::var_os("MZLAB_UPDATE_PAIR").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        for (n, b) in tables() {
            std::fs::write(dir.join(n), version_free(&b)).unwrap();
        }
        std::fs::write(dir.join("pair-warp.csv"), &m.csv).unwrap();
        std::fs::write(dir.join("pair-warp.json"), &m.doc).unwrap();
    }
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    for (n, b) in tables() {
        assert_eq!(
            read(n),
            version_free(&b),
            "the committed tables are the synthetic ones of this test"
        );
    }
    assert_eq!(
        m.csv.as_bytes(),
        read("pair-warp.csv"),
        "MZLAB_UPDATE_PAIR=1 rewrites it"
    );
    assert_eq!(m.doc.as_bytes(), read("pair-warp.json"));
}
