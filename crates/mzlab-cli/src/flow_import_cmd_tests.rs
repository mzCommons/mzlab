//! `flow import` on the synthetic tables of `tests/data/untargeted`: the package opens and saves again to the same bytes with names, external ids and all
//! that was read; the report comes first (`--dry-run`), nothing is replaced without `--force`.

use std::path::{Path, PathBuf};

use mzlab_core::json::{parse, Value};

use crate::{execute, Outcome};

fn cli(args: &[&str]) -> Outcome {
    execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn ok(args: &[&str]) -> String {
    let o = cli(args);
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

fn data(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/untargeted");
    root.join(name).display().to_string()
}

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab_flow_import_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The table of every program goes in, opens as a run folder and is saved again with the same bytes.
#[test]
fn a_table_of_each_program_goes_out_and_back() {
    let quant = [
        "mzmine/fbmn_quant.csv",
        "mzmine/fbmn.mgf",
        "mzmine/fbmn_edges.csv",
    ];
    let gnps = [&quant[..], &["gnps/biblioteca.tsv", "gnps/rete.tsv"]].concat();
    let full = vec!["mzmine/tabella_pos.csv", "mzmine/annotazioni_pos.csv"];
    let cases = [
        ("dial", vec!["msdial/allineamento.txt"]),
        ("full", full),
        ("gnps", gnps),
        ("mztab", vec!["mztab/invented.mztab"]),
    ];
    for (tag, files) in cases {
        let dir = folder(tag);
        let at = |n: &str| dir.join(n).display().to_string();
        let (a, b, run) = (at("a.flowpkg"), at("b.flowpkg"), at("run"));
        let files: Vec<String> = files.into_iter().map(data).collect();
        let mut args = vec![
            "flow",
            "import",
            "--out",
            &a,
            "--polarity",
            "positive",
            "--json",
        ];
        args.extend(files.iter().map(String::as_str));
        let report = ok(&args);
        ok(&["flow", "open", &a, "--out", &run]);
        ok(&["flow", "save", &run, "--out", &b]);
        assert_eq!(
            std::fs::read(&a).unwrap(),
            std::fs::read(&b).unwrap(),
            "{tag}"
        );

        let whole = std::fs::read_to_string(dir.join("run/import.json")).unwrap();
        assert!(
            whole.starts_with(report.trim_end().trim_end_matches('}')),
            "{tag}"
        );
        let v = parse(whole.as_bytes()).unwrap();
        let table = v.get("table").unwrap();
        // every feature of the reader is in the document, and every row says which one it is
        let ids = |v: &Value, list: &str, key: &str| {
            let all = v.get(list).unwrap().arr().iter();
            let mut ids: Vec<String> = all
                .map(|r| r.get(key).and_then(Value::str).unwrap().to_string())
                .collect();
            ids.sort();
            ids
        };
        assert_eq!(
            ids(&v, "rows", "external_id"),
            ids(table, "features", "id"),
            "{tag}"
        );
        let names = ok(&["table", "long", &a, "--kind", "candidates"]);
        assert!(names.contains("Testamine"), "{tag}: {names}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_losses_are_shown_before_anything_is_written() {
    let dir = folder("dry");
    let (out, file) = (dir.join("x.flowpkg"), data("msdial/allineamento.txt"));
    let out_text = out.display().to_string();
    let text = ok(&["flow", "import", &file, "--dry-run"]);
    assert!(
        text.contains("lost:") && text.contains("--polarity"),
        "{text}"
    );
    ok(&["flow", "import", &file, "--out", &out_text, "--dry-run"]);
    assert!(!out.exists());
    ok(&["flow", "import", &file, "--out", &out_text]);
    assert_eq!(cli(&["flow", "import", &file, "--out", &out_text]).code, 6);
    ok(&["flow", "import", &file, "--out", &out_text, "--force"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_wrong_call_has_its_exit_code() {
    let mgf = data("mzmine/fbmn.mgf");
    for (args, code) in [
        (vec!["flow", "import", &mgf[..]], 2),
        (
            vec![
                "flow",
                "import",
                &mgf[..],
                "--dry-run",
                "--polarity",
                "both",
            ],
            2,
        ),
        (vec!["flow", "import", &mgf[..], &mgf[..], "--dry-run"], 3),
        (vec!["flow", "import", &mgf[..], "--dry-run"], 4),
        (vec!["flow", "import", "no-such-file.csv", "--dry-run"], 4),
    ] {
        assert_eq!(cli(&args).code, code, "{args:?}");
    }
}
