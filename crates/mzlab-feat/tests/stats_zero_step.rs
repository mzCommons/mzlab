//! `table.stats@1` on a table with one row that no file detects (5 control files against 10 treated, default options: the pseudocount is the floor 1000, for which
//! the mean of 10 equal logs misses the value by one rounding step): the row has t 0 and p 1, no F, and the
//! other rows keep their statistics. The committed table, samples, design and `stat/1` text are the shared golden of the engine, the `flowtab` `.wasm`
//! (`tests/test_flowstat_zero_wasm.py`) and the CLI.
mod version_free;
use version_free::version_free;

use mzlab_core::design::{self, Condition, Design, DesignComparison};
use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{self as core_samples, Sample};
use mzlab_feat::flow_stat::stats_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

const FILES: usize = 15;

fn name(i: usize) -> String {
    format!("f{:02}.mzML", i + 1)
}

/// Row 0 absent everywhere; row 1 up in the treatment; row 2 absent in the control and varying in the treatment; row 3 flat with noise.
fn rows() -> Vec<Vec<f64>> {
    let up = |i: usize| {
        if i < 5 {
            100.0 + 3.0 * i as f64
        } else {
            900.0 + 40.0 * (i - 5) as f64
        }
    };
    vec![
        vec![0.0; FILES],
        (0..FILES).map(up).collect(),
        (0..FILES)
            .map(|i| if i < 5 { 0.0 } else { 20.0 * (i - 4) as f64 })
            .collect(),
        (0..FILES)
            .map(|i| 200.0 + 17.0 * ((i * 7) % 5) as f64)
            .collect(),
    ]
}

fn table() -> Vec<u8> {
    let rows = rows();
    let mut t = Aligned::with_capacity(FILES, rows.len());
    for (r, areas) in rows.iter().enumerate() {
        t.mz.push(200.0 + 10.0 * r as f64);
        t.rt.push(5.0 + r as f64);
        for &a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let origin = Origin {
        inputs: (0..FILES).map(|i| (name(i), String::new())).collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn samples() -> Vec<u8> {
    let list: Vec<Sample> = (0..FILES)
        .map(|i| {
            let mut s = Sample::new(&name(i), &format!("{i:064x}"), i as u32 + 1);
            s.series = if i < 5 { "ctl" } else { "trt" }.into();
            s
        })
        .collect();
    core_samples::to_json(&list).into_bytes()
}

fn design_json() -> Vec<u8> {
    let condition = |n: &str, replicates| Condition {
        name: n.into(),
        replicates,
        levels: Vec::new(),
    };
    let d = Design {
        conditions: vec![condition("ctl", 5), condition("trt", 10)],
        reference: Some("ctl".into()),
        comparisons: vec![DesignComparison::VsReference],
        factors: Vec::new(),
        batches: Vec::new(),
    };
    design::to_json(&d).into_bytes()
}

fn field<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or_else(|| panic!("no {k}"))
}

#[test]
fn the_absent_row_has_t_0_and_p_1_and_no_f() {
    let text = stats_text(&[], &table(), &samples(), &design_json()).unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    let rows = field(field(&doc, "comparisons").at(0).unwrap(), "rows");
    let r0 = rows.at(0).unwrap();
    assert_eq!(field(r0, "t").f64(), Some(0.0), "{text}");
    assert_eq!(field(r0, "p").f64(), Some(1.0), "{text}");
    let f0 = field(field(&doc, "anova"), "rows").at(0).unwrap();
    assert!(field(f0, "f").f64().is_none(), "{text}");
    // the rows with a spread are present and finite
    assert!(field(rows.at(1).unwrap(), "p").f64().unwrap() < 0.001);
}

/// The committed files: `MZLAB_UPDATE_STATS_ZERO=1 cargo test -p mzlab-feat --test stats_zero_step` rewrites them.
#[test]
fn the_golden_text_is_the_engine_text() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/stats_zero");
    let text = stats_text(&[], &table(), &samples(), &design_json()).unwrap();
    if std::env::var_os("MZLAB_UPDATE_STATS_ZERO").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("table.mzfeat"), version_free(&table())).unwrap();
        std::fs::write(dir.join("samples.json"), samples()).unwrap();
        std::fs::write(dir.join("design.json"), design_json()).unwrap();
        std::fs::write(dir.join("stats.json"), &text).unwrap();
    }
    let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
    assert_eq!(
        read("table.mzfeat"),
        version_free(&table()),
        "the committed table is the synthetic one"
    );
    assert_eq!(read("samples.json"), samples());
    assert_eq!(read("design.json"), design_json());
    let got = stats_text(
        &[],
        &read("table.mzfeat"),
        &read("samples.json"),
        &read("design.json"),
    )
    .unwrap();
    assert_eq!(
        got.as_bytes(),
        read("stats.json"),
        "MZLAB_UPDATE_STATS_ZERO=1 rewrites it"
    );
}
