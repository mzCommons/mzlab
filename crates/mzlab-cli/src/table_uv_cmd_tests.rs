//! `mzlab-cli table uv` on a synthetic table and the anonymous example that holds a DAD matrix: the keys are those of the schema, the delay and its source are in the
//! answer and on stderr, the blank gives a difference, a missing id or file or option has its exit code. Synthetic data only.

use std::path::PathBuf;

use mzlab_core::json::{parse, Value};
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::core;

use crate::execute;
use crate::tests::{mzml, page_table};

const EXAMPLE: &str = "../../mzlab/web/esempi/FullScan-10min.mzML";

fn example() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(EXAMPLE)
        .to_string_lossy()
        .into_owned()
}

fn run(args: &[&str]) -> (u8, String, String) {
    let all: Vec<String> = ["table", "uv"]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect();
    let o = execute(&all);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn table(tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_uv_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = vec![
        ("s_t0.mzML".to_string(), mzml(0.0)),
        ("s_t10.mzML".to_string(), mzml(10.0)),
    ];
    let (t, _) = page_table(&files, "");
    let path = dir.join("t.mzfeat");
    std::fs::write(&path, t).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_given_delay_is_user_and_the_answer_has_the_schema_keys() {
    let t = table("user");
    let (code, out, err) = run(&[&t, "--id", "1", "--pda", &example(), "--delay", "0.02"]);
    assert_eq!(code, 0, "{err}");
    let v = parse(out.as_bytes()).unwrap();
    assert_eq!(v.get("schema").and_then(Value::str), Some("feature-uv/1"));
    assert_eq!(
        v.get("delay").unwrap().get("source").and_then(Value::str),
        Some("user")
    );
    assert_eq!(
        v.get("delay").unwrap().get("min").and_then(Value::f64),
        Some(0.02)
    );
    for k in [
        "rt_ms",
        "rt_uv",
        "spectrum",
        "diff",
        "lambda_max",
        "peak",
        "coeluting",
        "warnings",
    ] {
        assert!(v.get(k).is_some(), "{k}: {out}");
    }
    assert!(v.get("diff").unwrap().is_null());
    assert!(
        err.contains("note.table.uv.delay: 0.02 min, given (user)"),
        "{err}"
    );
    let schema = &crate::schema_cmd::FILES
        .iter()
        .find(|f| f.0 == "feature_uv-1.json")
        .unwrap()
        .1;
    assert!(schema.contains("\"$id\": \"feature-uv/1\""));
}

#[test]
fn the_estimated_delay_is_logged_as_auto_or_none() {
    let t = table("auto");
    let (code, out, err) = run(&[&t, "--id", "1", "--pda", &example()]);
    assert_eq!(code, 0, "{err}");
    let src = parse(out.as_bytes())
        .unwrap()
        .get("delay")
        .unwrap()
        .get("source")
        .and_then(Value::str)
        .unwrap()
        .to_string();
    assert!(src == "auto" || src == "none", "{src}");
    assert!(err.contains(&format!("({src})")), "{err}");
}

#[test]
fn a_blank_gives_a_difference_and_the_same_run_gives_zero() {
    let t = table("blank");
    let (code, out, err) = run(&[
        &t,
        "--id",
        "1",
        "--pda",
        &example(),
        "--blank",
        &example(),
        "--delay",
        "0",
    ]);
    assert_eq!(code, 0, "{err}");
    let v = parse(out.as_bytes()).unwrap();
    let diff = v.get("diff").unwrap();
    assert!(diff.get("sub").is_some(), "{out}");
    let mau: Vec<f64> = diff
        .get("spectrum")
        .unwrap()
        .get("mau")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::f64)
        .collect();
    assert!(
        !mau.is_empty() && mau.iter().all(|y| y.abs() < 1e-9),
        "{mau:?}"
    );
    assert_eq!(
        v.get("lambda_max")
            .unwrap()
            .get("basis")
            .and_then(Value::str),
        Some("difference")
    );
}

#[test]
fn the_exit_codes_are_pinned() {
    let t = table("exit");
    assert_eq!(run(&[&t, "--id", "1"]).0, 2, "no --pda");
    assert_eq!(run(&[&t, "--pda", &example()]).0, 2, "no --id");
    assert_eq!(
        run(&[&t, "--id", "1", "--pda", &example(), "--delay", "soon"]).0,
        2,
        "bad delay"
    );
    assert_eq!(
        run(&["/no/t.mzfeat", "--id", "1", "--pda", &example()]).0,
        4,
        "no table"
    );
    assert_eq!(
        run(&[&t, "--id", "99999", "--pda", &example(), "--delay", "0"]).0,
        5,
        "no such row"
    );
    let (code, out, _) = run(&[&t, "--id", "1", "--pda", "/no/such.mzML", "--delay", "0"]);
    assert_ne!(code, 0);
    assert!(out.contains("error_key") || out.is_empty(), "{out}");
    assert!(run(&["--help"]).1.contains("feature-uv/1"));
}

#[test]
fn the_catalog_knows_the_command_and_the_slot_names_it() {
    let (_, cat, _) = {
        let o = execute(&[
            "commands".to_string(),
            "--find".to_string(),
            "uv spectrum of one feature".to_string(),
            "--json".to_string(),
        ]);
        (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
    };
    assert!(cat.contains("table uv"), "{cat}");
    let t = std::fs::read(table("slot")).unwrap();
    let samples = core::samples_json("{\"files\":[{\"name\":\"s_t0.mzML\",\"sha256\":\"00\"},{\"name\":\"s_t10.mzML\",\"sha256\":\"00\"}]}").unwrap();
    let slots = core::slots_json(
        &mut Slice(&t),
        t.len() as u64,
        &samples,
        1,
        "t.mzfeat",
        "",
        "",
        "",
    )
    .unwrap();
    assert!(
        slots.contains("\"command\":\"mzlab-cli table uv\""),
        "{slots}"
    );
}
