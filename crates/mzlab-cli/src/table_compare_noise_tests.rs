//! Presence at time 0 judged against the noise (`row-noise/1`): a table without a blank, strong time-0 ions that raise the median of the positive time-0 areas,
//! and the `.mzidx` of the time-0 file. `table compare --index` and the Flow step `table.compare@1` (port `index`) write the same bytes. Invented numbers only.

use std::path::PathBuf;

use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

use crate::execute;

const FILES: [&str; 4] = ["s_t0", "s_t5", "s_t10", "s_t20"];
/// (m/z, RT, areas): three strong ions at time 0, two products that are absent there, one that stays at the noise.
const ROWS: [(f64, f64, [f64; 4]); 6] = [
    (301.1, 5.0, [1e6, 1e6, 1e6, 1e6]),
    (317.1, 6.5, [9e5, 8e5, 7e5, 6e5]),
    (333.1, 7.0, [2e6, 2e6, 2e6, 2e6]),
    (349.1, 8.0, [0.0, 1e5, 2e5, 3e5]),
    (365.1, 9.0, [0.0, 0.0, 1.5e5, 2.5e5]),
    (381.1, 10.0, [0.0, 5e3, 8e3, 6e3]),
];

fn run(args: &[&str]) -> (u8, String, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_noise_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn mzfeat() -> Vec<u8> {
    let mut t = Aligned::with_capacity(FILES.len(), ROWS.len());
    for (mz, rt, areas) in ROWS {
        t.mz.push(mz);
        t.rt.push(rt);
        for a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let origin = Origin {
        inputs: FILES
            .iter()
            .map(|n| (format!("{n}.mzML"), String::new()))
            .collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

/// The `.mzidx` of a unit-resolution time-0 file whose every row ion scatters between about 300 and 2500 counts.
fn index_bytes() -> Vec<u8> {
    let mut seed = 7u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "n".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let n = 140;
    w.open_spectra(n).unwrap();
    for i in 0..n {
        let rt = 0.5 + 0.08 * i as f64;
        let mz: Vec<f64> = ROWS.iter().map(|r| r.0).collect();
        let intensity: Vec<f32> = mz
            .iter()
            .map(|_| (300.0 + 2200.0 * next()) as f32)
            .collect();
        w.spectrum(&Spectrum {
            index: i,
            id: format!("sample=1 period=1 cycle={} experiment=1", i + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: "+ p ESI Q1MS [50.000-400.000]".into(),
            precursor: None,
            mz,
            intensity,
            wide: None,
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let mzml = w.finish().unwrap();
    let size = mzml.len() as u64;
    let mut src = mzml.clone();
    let p = prepare(&mut src, size, "s_t0.mzML").unwrap();
    build_mzml_to_vec(&p.table, &mzml, 64 << 20).unwrap().0
}

fn files(tag: &str) -> (PathBuf, String, String) {
    let d = dir(tag);
    let (t, i) = (d.join("feats.mzfeat"), d.join("s_t0.mzidx"));
    std::fs::write(&t, mzfeat()).unwrap();
    std::fs::write(&i, index_bytes()).unwrap();
    (d, t.to_string_lossy().into(), i.to_string_lossy().into())
}

fn classes(j: &str) -> Vec<String> {
    parse(j.as_bytes())
        .unwrap()
        .get("rows")
        .unwrap()
        .arr()
        .iter()
        .map(|r| r.get("class").unwrap().str().unwrap().to_string())
        .collect()
}

fn pseudocount_choice(j: &str) -> (f64, String) {
    let v = parse(j.as_bytes()).unwrap();
    let c = v
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .find(|c| c.get("key").unwrap().str() == Some("pseudocount"))
        .unwrap()
        .clone();
    (
        c.get("value").unwrap().f64().unwrap(),
        c.get("reason").unwrap().str().unwrap().to_string(),
    )
}

#[test]
fn without_a_blank_and_indexes_a_detected_peak_is_not_noise() {
    let (_d, t, _i) = files("detected");
    // no index: a detected peak is not noise, so the level is the smallest detected value and the products are found (the issue of the time-0 median)
    let (code, plain, _) = run(&["table", "compare", &t, "--ref", "s_t0"]);
    assert_eq!(code, 0);
    assert_eq!(&classes(&plain)[3..5], ["candidate", "candidate"]);
    let (pc1, why1) = pseudocount_choice(&plain);
    assert_eq!(pc1, 5e3, "{why1}");
    assert!(
        why1.contains("smallest detected") && why1.contains("--index"),
        "{why1}"
    );
    // the time-0 median rule on request buries them, and the choice says how to pass the indexes
    let (code, median0, _) = run(&[
        "table",
        "compare",
        &t,
        "--ref",
        "s_t0",
        "--pseudocount",
        "median",
    ]);
    assert_eq!(code, 0);
    assert_eq!(classes(&median0)[3], "no_signal");
    let (pc0, why0) = pseudocount_choice(&median0);
    assert!(pc0 > 1e6 && why0.contains("--index"), "{pc0} {why0}");
}

#[test]
fn without_a_blank_the_noise_of_the_row_window_judges_presence() {
    let (_d, t, i) = files("cli");
    let median_args = [
        "table",
        "compare",
        &t,
        "--ref",
        "s_t0",
        "--pseudocount",
        "median",
    ];
    let (_, median0, _) = run(&median_args);
    // with the index: each row is judged against the noise of its own window
    let (code, noisy, err) = run(&["table", "compare", &t, "--ref", "s_t0", "--index", &i]);
    assert_eq!(code, 0, "{err}");
    let cl = classes(&noisy);
    assert_eq!(
        (cl[3].as_str(), cl[4].as_str()),
        ("candidate", "candidate"),
        "{cl:?}"
    );
    assert_eq!(cl[5], "no_signal", "a row at the noise stays out: {cl:?}");
    let (pc, why) = pseudocount_choice(&noisy);
    assert!((1000.0..1e5).contains(&pc), "{pc}");
    assert!(
        why.contains("noise area")
            && why.contains("rows change class against the rule of the time-0 median"),
        "{why}"
    );
    let params = parse(noisy.as_bytes()).unwrap();
    assert_eq!(
        params
            .get("params")
            .unwrap()
            .get("pseudocount_origin")
            .unwrap()
            .str(),
        Some("noise")
    );
    // the median rule on request gives the bytes of a call without indexes and with the median rule; a number wins over both
    let (_, med, _) = run(&[
        "table",
        "compare",
        &t,
        "--ref",
        "s_t0",
        "--index",
        &i,
        "--pseudocount",
        "median",
    ]);
    assert_eq!(med, median0);
    let (_, given, _) = run(&[
        "table",
        "compare",
        &t,
        "--ref",
        "s_t0",
        "--index",
        &i,
        "--pseudocount",
        "5000",
    ]);
    let (_, given0, _) = run(&[
        "table",
        "compare",
        &t,
        "--ref",
        "s_t0",
        "--pseudocount",
        "5000",
    ]);
    assert_eq!(given, given0);
}

#[test]
fn the_noise_rule_without_an_index_is_an_input_error() {
    let (_d, t, _) = files("noidx");
    let (code, _, err) = run(&[
        "table",
        "compare",
        &t,
        "--ref",
        "s_t0",
        "--pseudocount",
        "noise",
    ]);
    assert_eq!(code, 4, "{err}");
    assert!(err.contains("err.compare.noiseIndex"), "{err}");
}

#[test]
fn a_blank_keeps_the_rule_of_the_blank_even_with_indexes() {
    let (_d, t, i) = files("blank");
    let (_, a, _) = run(&["table", "compare", &t, "--ref", "s_t0", "--blank", "s_t5"]);
    let (_, b, _) = run(&[
        "table", "compare", &t, "--ref", "s_t0", "--blank", "s_t5", "--index", &i,
    ]);
    assert_eq!(a, b);
    // the index is not read for this rule, but a wrong path is still said
    let (code, _, err) = run(&[
        "table",
        "compare",
        &t,
        "--ref",
        "s_t0",
        "--blank",
        "s_t5",
        "--index",
        "/no/x.mzidx",
    ]);
    assert_eq!(code, 4);
    assert!(err.contains("/no/x.mzidx"), "{err}");
}

#[test]
fn the_flow_step_gives_the_bytes_of_the_command() {
    let (d, t, i) = files("flow");
    let (_, cli, _) = run(&["table", "compare", &t, "--ref", "s_t0", "--index", &i]);
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"feats.mzfeat","type":"table"},{"name":"s_t0.mzidx","type":"mzidx"}],"steps":[
        {"id":"c","step":"table.compare@1","in":{"table":"file:feats.mzfeat","index":["file:s_t0.mzidx"]},"params":{"ref":"s_t0"}}]}"#;
    let work = d.join("work");
    std::fs::create_dir_all(&work).unwrap();
    crate::flow::run_plan(plan.as_bytes(), &d, &work, 2, None)
        .unwrap_or_else(|e| panic!("{} {:?}", e.key, e.params));
    let out = std::fs::read_dir(&work)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("c."))
        })
        .expect("the report");
    assert_eq!(std::fs::read_to_string(out).unwrap(), cli.trim_end());
}

fn kinclass(d: &std::path::Path, with_index: bool, work: &str) -> Value {
    let index = if with_index {
        r#","index":["file:s_t0.mzidx"]"#
    } else {
        ""
    };
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"feats.mzfeat","type":"table"}},{{"name":"s_t0.mzidx","type":"mzidx"}}],"steps":[
        {{"id":"k","step":"table.kinetic_class@1","in":{{"table":"file:feats.mzfeat"{index}}},"params":{{}}}}]}}"#
    );
    let w = d.join(work);
    std::fs::create_dir_all(&w).unwrap();
    crate::flow::run_plan(plan.as_bytes(), d, &w, 2, None)
        .unwrap_or_else(|e| panic!("{} {:?}", e.key, e.params));
    let out = std::fs::read_dir(&w)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            p.file_name().is_some_and(|n| {
                n.to_string_lossy().starts_with("k.") && n.to_string_lossy().ends_with(".json")
            })
        })
        .expect("the report");
    parse(std::fs::read(out).unwrap().as_slice()).unwrap()
}

#[test]
fn kinetic_class_takes_the_same_rule_through_the_index_port() {
    let (d, _, _) = files("kin");
    let plain = kinclass(&d, false, "w0");
    let noisy = kinclass(&d, true, "w1");
    let class = |v: &Value, r: usize| {
        v.get("rows").unwrap().arr()[r]
            .get("class")
            .unwrap()
            .str()
            .unwrap()
            .to_string()
    };
    assert_ne!(
        class(&plain, 3),
        "background",
        "a detected peak is not noise: the product is not buried"
    );
    assert_ne!(
        class(&noisy, 3),
        "background",
        "above the noise of its window"
    );
    let why = |v: &Value| {
        v.get("choices")
            .unwrap()
            .arr()
            .iter()
            .find(|c| c.get("key").unwrap().str() == Some("pseudocount"))
            .unwrap()
            .get("reason")
            .unwrap()
            .str()
            .unwrap()
            .to_string()
    };
    assert!(why(&plain).contains("--index"), "{}", why(&plain));
    assert!(why(&noisy).contains("rows change class"), "{}", why(&noisy));
}

#[test]
fn trend_does_not_flatten_a_product_absent_at_time_zero() {
    let (d, _, _) = files("trend");
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"feats.mzfeat","type":"table"}],"steps":[
        {"id":"k","step":"table.trend@1","in":{"table":"file:feats.mzfeat"},"params":{}}]}"#;
    let w = d.join("wt");
    std::fs::create_dir_all(&w).unwrap();
    crate::flow::run_plan(plan.as_bytes(), &d, &w, 2, None)
        .unwrap_or_else(|e| panic!("{} {:?}", e.key, e.params));
    let out = std::fs::read_dir(&w)
        .unwrap()
        .filter_map(|e| e.ok())
        .find(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("k.") && n.ends_with(".json")
        })
        .expect("trend report");
    let doc = parse(&std::fs::read(out.path()).unwrap()).unwrap();
    let params = doc.get("params").unwrap();
    assert_eq!(
        params.get("pseudocount_origin").unwrap().str(),
        Some("detected")
    );
    assert_eq!(params.get("pseudocount").unwrap().f64(), Some(5e3));
    let dir = |r: usize| {
        doc.get("rows").unwrap().arr()[r]
            .get("direction")
            .unwrap()
            .str()
            .unwrap()
            .to_string()
    };
    assert_eq!((dir(3), dir(4)), ("rising".into(), "rising".into()));
}
