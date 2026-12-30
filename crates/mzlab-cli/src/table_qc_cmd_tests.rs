//! `mzlab-cli table qc` on a synthetic table: the bytes of the engine function the app and the site call, with samples given or proposed and with a view, the
//! exit codes, the keys of the schema, and the task words that find the command.

use mzlab_core::json::{parse, Value};
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core;

use crate::execute;
use crate::tests::{mzml, page_table};

struct Case {
    dir: std::path::PathBuf,
    table: Vec<u8>,
    samples: String,
}

impl Case {
    /// A blank after a sample, with the same ions.
    fn new(tag: &str) -> Case {
        let dir = std::env::temp_dir().join(format!("mzlab_cli_qc_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let files = vec![
            ("s1.mzML".to_string(), mzml(0.0)),
            ("s2_blank.mzML".to_string(), mzml(10.0)),
        ];
        let (table, inputs) = page_table(&files, "");
        let list: Vec<_> = inputs
            .into_iter()
            .map(|(n, s)| (n, s, String::new()))
            .collect();
        let mut sheet = mzlab_core::samples::propose(&list);
        sheet[0].kind = "sample".into();
        sheet[1].kind = "blank".into();
        (sheet[0].order, sheet[1].order) = (1, 2);
        let samples = mzlab_core::samples::to_json(&sheet);
        std::fs::write(dir.join("t.mzfeat"), &table).unwrap();
        std::fs::write(dir.join("samples.json"), &samples).unwrap();
        Case {
            dir,
            table,
            samples,
        }
    }

    fn path(&self, f: &str) -> String {
        self.dir.join(f).to_string_lossy().into_owned()
    }

    fn engine(&self, spec: &str) -> String {
        let size = self.table.len() as u64;
        core::qc_json(&mut Slice(&self.table), size, &self.samples, spec).unwrap() + "\n"
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn run(args: &[&str]) -> (u8, String, String) {
    let all: Vec<String> = ["table", "qc"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect();
    let o = execute(&all);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

#[test]
fn the_report_is_the_bytes_of_the_engine_with_and_without_a_view() {
    let c = Case::new("bytes");
    let (t, s) = (c.path("t.mzfeat"), c.path("samples.json"));
    let (code, out, err) = run(&[&t, "--samples", &s]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, c.engine(""));
    let doc = parse(out.as_bytes()).unwrap();
    let peak = doc.get("blank_peaks").unwrap().at(0).unwrap();
    let num = |k: &str| peak.get(k).and_then(Value::f64);
    assert_eq!(
        (num("column"), num("previous_column")),
        (Some(1.0), Some(0.0))
    );

    let spec = r#"{"filter":[{"rule":"min_area","value":1e300}]}"#;
    std::fs::write(c.path("spec.json"), spec).unwrap();
    let (code, none, err) = run(&[&t, "--samples", &s, "--view", &c.path("spec.json")]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(none, c.engine(spec));
    assert!(none.contains("\"blank_peaks\":[]"), "{none}");

    // the file `table.filter` writes gives the same view; of another table it is refused
    let view = |sha: &str| {
        let text = mzlab_core::jsonb::write(&mzlab_core::jsonb::text(spec));
        format!("{{\"schema\":\"view/1\",\"origin\":{{\"table\":\"{sha}\",\"spec\":{text}}}}}")
    };
    let f = c.path("view.json");
    std::fs::write(&f, view(&mzlab_core::budget::sha256_hex(&c.table))).unwrap();
    assert_eq!(run(&[&t, "--samples", &s, "--view", &f]).1, none);
    std::fs::write(&f, view(&"0".repeat(64))).unwrap();
    assert_eq!(run(&[&t, "--samples", &s, "--view", &f]).0, 3);
}

#[test]
fn the_exit_codes_and_the_note_of_proposed_samples() {
    let c = Case::new("exit");
    let t = c.path("t.mzfeat");
    let (code, _, err) = run(&[&t]);
    assert_eq!(code, 0, "{err}");
    assert!(err.starts_with("note.table.qc.samples:"), "{err}");
    assert_eq!(run(&[]).0, 2);
    assert_eq!(run(&[&t, &t]).0, 2);
    assert_eq!(run(&[&c.path("none.mzfeat")]).0, 4);
    assert_eq!(run(&[&t, "--view", &c.path("none.json")]).0, 4);
    assert_eq!(run(&[&t, "--out", &c.path("no/such/out.json")]).0, 6);
    std::fs::write(c.path("bad.json"), "{").unwrap();
    for flag in ["--view", "--samples"] {
        let (code, out, _) = run(&[&t, flag, &c.path("bad.json")]);
        assert_eq!(code, 3, "{flag}: {out}");
    }
}

#[test]
fn the_keys_are_those_of_the_schema() {
    let c = Case::new("schema");
    let keys = |v: &Value| v.entries().iter().map(|e| e.0.clone()).collect::<Vec<_>>();
    let doc = parse(c.engine("").as_bytes()).unwrap();
    let schema = parse(include_str!("../../../docs/schemi/qc-2.json").as_bytes()).unwrap();
    let props = schema.get("properties").unwrap();
    assert_eq!(keys(&doc), keys(props));
    for list in ["file", "blank_peaks"] {
        let item = props.get(list).unwrap().get("items").unwrap();
        let made = doc.get(list).unwrap().at(0).unwrap();
        assert_eq!(keys(made), keys(item.get("properties").unwrap()), "{list}");
    }
}

#[test]
fn the_task_words_find_the_command() {
    let q = "quality control report of a feature table";
    let o = execute(&["commands", "--find", q, "--json"].map(String::from));
    let v = parse(&o.stdout).unwrap();
    let found = v.get("matches").unwrap().arr();
    let mut first = found.iter().take(3).filter_map(|m| m.get("name")?.str());
    assert!(first.any(|n| n == "table qc"));
}

#[test]
fn the_series_summary_is_the_bytes_of_the_engine_with_the_keys_of_its_schema() {
    let c = Case::new("series");
    let (t, s) = (c.path("t.mzfeat"), c.path("samples.json"));
    let size = c.table.len() as u64;
    let made = |asked: &str| {
        core::series_qc_json(&mut Slice(&c.table), size, &c.samples, "", asked).unwrap() + "\n"
    };
    let (code, out, err) = run(&[&t, "--series", "--samples", &s]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, made(""));
    let more = ["--control", "1", "--control-change", "0.25"];
    let (code, out, _) = run(&[&[&t, "--series", "--samples", &s], &more[..]].concat());
    assert_eq!(code, 0);
    assert_eq!(out, made(r#"{"control":1,"control_change":0.25}"#));
    let keys = |v: &Value| {
        let mut k: Vec<_> = v.entries().iter().map(|e| e.0.clone()).collect();
        k.sort();
        k
    };
    let doc = parse(out.as_bytes()).unwrap();
    let schema = include_str!("../../../docs/schemi/series-qc-1.json");
    let schema = parse(schema.as_bytes()).unwrap();
    let props = schema.get("properties").unwrap();
    assert_eq!(keys(&doc), keys(props));
    let item = props.get("files").unwrap().get("items").unwrap();
    let first = doc.get("files").unwrap().at(0).unwrap();
    assert_eq!(keys(first), keys(item.get("properties").unwrap()));
    for wrong in [
        &[&t, "--control", "1"][..],
        &[&t, "--series", "--control-change", "0"],
    ] {
        assert_eq!(run(wrong).0, 2, "{wrong:?}");
    }
    let none = [&t, "--series", "--samples", &s, "--control", "999999"];
    assert_eq!(run(&none).0, 3);
}
