//! `mzlab-cli sample`: the answers are the ones of `samples::route` on the same names.

use mzlab_core::samples::route_all as route;

use crate::execute;

fn run(args: &[&str]) -> (u8, String, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn names_file(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("mzlab-cli-{}-nomi-{tag}.txt", std::process::id()));
    std::fs::write(
        &p,
        "MQ_H2O2_T00\r\nMQ_H2O2_T05\n\nTW_H2O2_T00\nTW_H2O2_T05\n",
    )
    .unwrap();
    p
}

const BODY: &str = r#"{"files":[{"name":"MQ_H2O2_T00"},{"name":"MQ_H2O2_T05"},{"name":"TW_H2O2_T00"},{"name":"TW_H2O2_T05"}]"#;

#[test]
fn variables_is_the_route_answer() {
    let f = names_file("a");
    let (code, out, err) = run(&["sample", "vars", "--names", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        route("variables", &format!("{BODY}}}")).unwrap() + "\n"
    );
    assert!(out.contains("\"id\":\"matrix\""));
    let (_, out, _) = run(&[
        "sample",
        "vars",
        "--names",
        f.to_str().unwrap(),
        "--pos",
        "-1",
        "--sep",
        "_",
    ]);
    let want = route(
        "variables",
        &format!("{BODY},\"manual\":{{\"pos\":-1,\"sep\":\"_\"}}}}"),
    )
    .unwrap();
    assert_eq!(out, want + "\n");
    let (_, out, _) = run(&[
        "sample",
        "vars",
        "--names",
        f.to_str().unwrap(),
        "--has",
        "O2, N2",
        "--substring",
    ]);
    let want = route(
        "variables",
        &format!("{BODY},\"manual\":{{\"has\":[\"O2\",\"N2\"],\"substring\":true}}}}"),
    )
    .unwrap();
    assert_eq!(out, want + "\n");
    // the manual variable really is in the answer (a rule the engine ignored would give the same bytes on both sides)
    assert!(out.contains("\"manual\":{"), "{out}");
    std::fs::remove_file(f).unwrap();
}

/// The generic labels of the time points (t0, 3h, 8h, a replicate two ways, names that only look like a time).
const TIME_NAMES: [&str; 9] = [
    "RET t0 (2)",
    "RET 3h_2",
    "RET 8h (2)",
    "PERM t0",
    "PERM 3h",
    "PERM 8h",
    "H20 demi",
    "blk 90-10",
    "S 1 h 30",
];

#[test]
fn table_is_the_route_answer_with_the_time_points() {
    let p = std::env::temp_dir().join(format!("mzlab-cli-{}-names-time.txt", std::process::id()));
    std::fs::write(&p, TIME_NAMES.join("\n")).unwrap();
    let (code, out, err) = run(&["sample", "table", "--names", p.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let files: Vec<String> = TIME_NAMES
        .iter()
        .map(|n| format!("{{\"name\":\"{n}\",\"sha256\":\"\",\"kind\":\"\"}}"))
        .collect();
    let want = route("propose", &format!("{{\"files\":[{}]}}", files.join(","))).unwrap();
    assert_eq!(out, want + "\n");
    // the minutes of every name, in the order of the names (null: no time point)
    let minutes: Vec<String> = out
        .split("\"time_min\":")
        .skip(1)
        .map(|r| r.split([',', '}']).next().unwrap().to_string())
        .collect();
    assert_eq!(
        minutes,
        ["0", "180", "480", "0", "180", "480", "null", "null", "90"]
    );
    std::fs::remove_file(p).unwrap();
}

#[test]
fn group_name_is_the_route_answer() {
    let (code, out, _) = run(&["sample", "group", "MQ_H2O2_T00", "MQ_H2O2_T01"]);
    assert_eq!((code, out.as_str()), (0, "{\"name\":\"MQ_H2O2\"}\n"));
    let (_, out, _) = run(&["sample", "group"]);
    assert_eq!(out, "{\"name\":\"\"}\n");
}

#[test]
fn bad_use_is_an_error_of_use() {
    for a in [
        vec!["sample", "nope"],
        vec![
            "sample",
            "vars",
            "--names",
            "/nonexistent/x.txt",
            "--substring",
        ],
        vec!["sample", "vars", "--pos", "x"],
    ] {
        assert_eq!(run(&a).0, 2, "{a:?}");
    }
    assert_eq!(
        run(&["sample", "vars", "--names", "/nonexistent/x.txt"]).0,
        4
    );
    assert_eq!(run(&["sample", "--help"]).0, 0);
}

/// The Italian command and subcommand names are gone: usage errors (exit 2); the help has no old-names line.
#[test]
fn the_italian_names_are_refused() {
    let f = names_file("alias");
    let n = f.to_str().unwrap();
    assert_eq!(run(&["sample", "vars", "--names", n]).0, 0);
    assert_eq!(run(&["sample", "group", "A_B", "A_C"]).0, 0);
    for bad in [
        vec!["campioni", "vars", "--names", n],
        vec!["sample", "variabili", "--names", n],
        vec!["sample", "nome-gruppo", "A_B", "A_C"],
    ] {
        assert_eq!(run(&bad).0, 2, "{bad:?}");
    }
    assert!(!run(&["sample", "--help"])
        .1
        .contains("old names still accepted"));
}

/// The synthetic pairs of tools/wiff_riferimento.py (python3 is part of the test: it fails without it).
fn pairs(tag: &str) -> std::path::PathBuf {
    let out = std::env::temp_dir().join(format!("mzlab-cli-{}-list-{tag}", std::process::id()));
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/wiff_riferimento.py");
    let made = std::process::Command::new("python3")
        .arg(script)
        .arg(&out)
        .output()
        .expect("python3 is required");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    out
}

#[test]
fn list_gives_data_on_stdout_progress_on_stderr_and_exit_codes() {
    let d = pairs("a");
    let at = |n: &str| d.join(format!("{n}.wiff")).to_str().unwrap().to_string();
    let (code, out, err) = run(&["sample", "list", &at("totale"), "--json"]);
    assert_eq!((code, out.lines().count()), (0, 1), "{err}");
    assert!(
        out.starts_with(
            r#"{"schema":"sample-list/1","files":[{"schema":"samples_list/1","format":"SciexWiff""#
        ),
        "{out}"
    );
    // several files are ONE document, in the order given, never one document per line
    let (code, out, _) = run(&["sample", "list", &at("totale"), &at("rifiutato"), "--json"]);
    assert_eq!((code, out.lines().count()), (1, 1), "{out}");
    let doc = mzlab_core::json::parse(out.as_bytes()).unwrap();
    assert_eq!(doc.get("files").unwrap().arr().len(), 2);
    assert!(err.contains("listing "), "{err}");
    // a refused sample is listed with its reason and the exit code says it
    let (code, out, _) = run(&["sample", "list", &at("rifiutato"), "--json"]);
    assert_eq!(code, 1);
    assert!(out.contains(r#""why":"refused""#), "{out}");
    // the probe adds what the `.wiff.scan` is
    let (code, out, _) = run(&["sample", "list", &at("totale"), "--json", "--probe"]);
    assert_eq!(code, 0);
    assert!(
        out.contains(r#""probe":{"scan_bytes":"#) && out.contains(r#""status":"ok""#),
        "{out}"
    );
    // a missing file is 4 and an error line, no usage is 2
    let (code, out, _) = run(&["sample", "list", &at("nothing"), "--json"]);
    assert_eq!(code, 4);
    assert!(out.starts_with(r#"{"schema":"error/1""#), "{out}");
    assert!(
        out.contains(r#""error_key":"err.session.fileNotFound""#),
        "{out}"
    );
    // an mzML has its own key, not "type not accepted"; the refusal is a verdict: the listing stays, the error takes the file's place
    let mzml = d.join("x.mzML");
    std::fs::write(&mzml, b"<mzML/>").unwrap();
    let (code, out, _) = run(&["sample", "list", mzml.to_str().unwrap(), "--json"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.starts_with(r#"{"schema":"sample-list/1","files":[{"schema":"error/1""#),
        "{out}"
    );
    assert!(
        out.contains("err.file.alreadyMzml") && !out.contains("notAccepted"),
        "{out}"
    );
    assert_eq!(run(&["sample", "list", "--json"]).0, 2);
    assert_eq!(run(&["sample", "list", &at("totale"), "--bogus"]).0, 2);
    let _ = std::fs::remove_dir_all(&d);
}

/// The type text of a sample is the engine's `types`: the JSON carries the list, the table the same labels joined by a comma (what the page dialog shows).
#[test]
fn list_shows_the_scan_types_as_the_engine_words_them() {
    let d = pairs("types");
    let file = d.join("epi3200.wiff").to_str().unwrap().to_string();
    let (code, out, err) = run(&["sample", "list", &file, "--json"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains(r#""kinds":["ms","ms2"],"types":["Full scan","Enhanced product ion"]"#),
        "{out}"
    );
    let (code, table, err) = run(&["sample", "list", &file]);
    assert_eq!(code, 0, "{err}");
    assert!(table.contains("Full scan, Enhanced product ion"), "{table}");
    let _ = std::fs::remove_dir_all(&d);
}

/// Every key of a JSON document, whatever its depth.
fn keys_of(v: &mzlab_core::json::Value, out: &mut std::collections::BTreeSet<String>) {
    use mzlab_core::json::Value;
    match v {
        Value::Obj(o) => {
            for (k, x) in o {
                out.insert(k.clone());
                keys_of(x, out);
            }
        }
        Value::Arr(a) => a.iter().for_each(|x| keys_of(x, out)),
        _ => {}
    }
}

/// The names the `properties` of a JSON Schema declare, at any depth.
fn schema_keys(file: &str) -> std::collections::BTreeSet<String> {
    let path = format!("{}/../../docs/schemi/{file}", env!("CARGO_MANIFEST_DIR"));
    let doc = mzlab_core::json::parse(&std::fs::read(path).unwrap()).unwrap();
    let mut all = std::collections::BTreeSet::new();
    keys_of(&doc, &mut all);
    let mut declared = std::collections::BTreeSet::new();
    fn walk(v: &mzlab_core::json::Value, d: &mut std::collections::BTreeSet<String>) {
        use mzlab_core::json::Value;
        match v {
            Value::Obj(o) => {
                for (k, x) in o {
                    if let (true, Value::Obj(p)) = (k == "properties", x) {
                        p.iter().for_each(|(n, _)| {
                            d.insert(n.clone());
                        });
                    }
                    walk(x, d);
                }
            }
            Value::Arr(a) => a.iter().for_each(|x| walk(x, d)),
            _ => {}
        }
    }
    walk(&doc, &mut declared);
    declared
}

/// The JSON of `vars`, `table` and `group` has no key outside the English schema: `table` only the keys of `samples-1.json`, `vars` and `group` only the
/// ones of `sample-vars/1` (saved formats are English only).
#[test]
fn the_json_has_only_the_keys_of_the_english_schema() {
    let vars: std::collections::BTreeSet<String> = [
        "schema",
        "common",
        "files",
        "name",
        "tokens",
        "class",
        "start",
        "end",
        "text",
        "variables",
        "id",
        "kind",
        "coverage",
        "score",
        "values",
        "key",
        "label",
        "without",
        "manual",
        "multiple",
    ]
    .iter()
    .map(|k| k.to_string())
    .collect();
    let table = schema_keys("samples-1.json");
    let group: std::collections::BTreeSet<String> = ["name".to_string()].into();
    let f = names_file("it");
    let names = f.to_str().unwrap();
    for (args, allowed) in [
        (vec!["sample", "vars", "--names", names], &vars),
        (
            vec!["sample", "vars", "--names", names, "--pos", "1"],
            &vars,
        ),
        (vec!["sample", "table", "--names", names], &table),
        (
            vec!["sample", "group", "MQ_H2O2_T00", "MQ_H2O2_T01"],
            &group,
        ),
    ] {
        let (code, out, err) = run(&args);
        assert_eq!(code, 0, "{err}");
        let mut got = std::collections::BTreeSet::new();
        keys_of(&mzlab_core::json::parse(out.as_bytes()).unwrap(), &mut got);
        let extra: Vec<_> = got.difference(allowed).collect();
        assert!(
            extra.is_empty(),
            "{args:?}: keys outside the schema: {extra:?}"
        );
    }
    std::fs::remove_file(f).unwrap();
}

const ROLE_NAMES: &str =
    "MQ_H2O2_T00\nMQ_H2O2_T30\nMQ_H2O2D_T00\nTW_BLKD_T00\nMQ_STD05\nQC_MQ\nMQ_BLK_1\nMQ_Wash_1\n";

fn roles_file(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("mzlab-cli-{}-roles-{tag}.txt", std::process::id()));
    std::fs::write(&p, ROLE_NAMES).unwrap();
    p
}

#[test]
fn table_json_is_the_route_answer_and_every_role_is_logged_on_stderr() {
    let f = roles_file("json");
    let (code, out, err) = run(&["sample", "table", "--names", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let files: Vec<String> = ROLE_NAMES
        .lines()
        .map(|n| format!("{{\"name\":\"{n}\",\"sha256\":\"\",\"kind\":\"\"}}"))
        .collect();
    let want = route("propose", &format!("{{\"files\":[{}]}}", files.join(","))).unwrap();
    assert_eq!(out, want + "\n");
    // the roles are in the JSON under `kind` (and `blank_kind` for a wash): a dark control and a dark matrix blank are not t0
    for (name, kind) in [
        ("MQ_H2O2_T00", "t0"),
        ("MQ_H2O2D_T00", "dark"),
        ("TW_BLKD_T00", "dark"),
        ("MQ_STD05", "std"),
        ("QC_MQ", "qc"),
        ("MQ_BLK_1", "blank"),
    ] {
        let line = err
            .lines()
            .find(|l| l.starts_with(&format!("auto: {name} ")))
            .unwrap_or_else(|| panic!("{name}: {err}"));
        assert!(line.contains(&format!("kind={kind} ")), "{line}");
    }
    assert!(out.contains("\"kind\":\"dark\"") && out.contains("\"blank_kind\":\"wash\""));
    assert!(
        err.contains("auto: MQ_Wash_1 blank_kind=wash \"Wash\""),
        "{err}"
    );
    // one line per file, and the warning of the level with two readings (`STD05`: 5 or 0.5)
    assert!(err.contains("warning: MQ_STD05:"), "{err}");
    assert_eq!(err.lines().count(), ROLE_NAMES.lines().count() + 1);
}

#[test]
fn table_text_shows_the_role_of_each_file() {
    let f = roles_file("text");
    let (code, out, _) = run(&["sample", "table", "--names", f.to_str().unwrap(), "--text"]);
    assert_eq!(code, 0);
    let rows: Vec<Vec<&str>> = out.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(
        rows[0],
        [
            "file",
            "role",
            "time_min",
            "series",
            "replicate",
            "time_confirmed"
        ]
    );
    let role = |n: &str| rows.iter().find(|r| r[0] == n).map(|r| r[1]).unwrap();
    assert_eq!(role("MQ_H2O2_T00"), "t0");
    assert_eq!(role("MQ_H2O2_T30"), "sample");
    assert_eq!(role("MQ_H2O2D_T00"), "dark");
    assert_eq!(role("TW_BLKD_T00"), "dark");
    assert_eq!(role("MQ_Wash_1"), "blank/wash");
    assert_eq!(role("QC_MQ"), "qc");
}

#[test]
fn table_exit_codes_a_bad_option_is_2_and_a_missing_names_file_gives_no_table() {
    let (code, out, err) = run(&["sample", "table", "--bogus"]);
    assert_eq!(code, 2, "{err}");
    assert!(!out.contains("samples/1"));
    let (code, out, _) = run(&["sample", "table", "--names", "/nonexistent/names.txt"]);
    assert_ne!(code, 0);
    assert!(!out.contains("samples/1"));
}

/// `sample vars NAME...` (its usage) takes the names as words, the same answer as --names; `--json` is accepted by vars and group (JSON already).
#[test]
fn vars_takes_names_as_words_and_vars_group_accept_json() {
    let f = names_file("w");
    let (code, by_file, err) = run(&["sample", "vars", "--names", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let words = ["MQ_H2O2_T00", "MQ_H2O2_T05", "TW_H2O2_T00", "TW_H2O2_T05"];
    let mut a = vec!["sample", "vars"];
    a.extend(words);
    let (code, by_words, err) = run(&a);
    assert_eq!((code, &by_words), (0, &by_file), "{err}");
    a.push("--json");
    let (code, out, err) = run(&a);
    assert_eq!((code, &out), (0, &by_file), "{err}");
    let (code, _, _) = run(&["sample", "vars", "A_1", "--names", f.to_str().unwrap()]);
    assert_eq!(code, 2);
    let (code, plain, _) = run(&["sample", "group", "MQ_H2O2_T00", "MQ_H2O2_T05"]);
    let (code2, json, err) = run(&["sample", "group", "MQ_H2O2_T00", "MQ_H2O2_T05", "--json"]);
    assert_eq!((code, code2, &json), (0, 0, &plain), "{err}");
    let _ = std::fs::remove_file(f);
}

/// A file the reader refuses keeps `sample list --json` one JSON line (its error/1 inside, no newline in the middle).
#[test]
fn sample_list_with_a_refused_file_is_one_json_line() {
    let p = std::env::temp_dir().join(format!("mzlab-cli-{}-list.txt", std::process::id()));
    std::fs::write(&p, "not a run").unwrap();
    let (code, out, _) = run(&["sample", "list", p.to_str().unwrap(), "--json"]);
    assert_ne!(code, 0);
    assert_eq!(out.matches('\n').count(), 1, "{out}");
    assert!(
        out.ends_with("]}\n") && out.contains("\"error_key\""),
        "{out}"
    );
    let _ = std::fs::remove_file(p);
}

/// The entry point is findable from the steps that read the roles: the help of `sample table` names them with an example.
#[test]
fn the_help_of_sample_table_names_the_steps_that_read_its_roles() {
    let help = crate::samples_cmd::HELP;
    assert!(
        help.contains("example: mzlab-cli sample table") && help.contains("tp.dig_lr"),
        "{help}"
    );
}

#[path = "samples_check_tests.rs"]
mod check_tests;

/// The folder of a maker is one sample of the table, like a file.
#[test]
fn table_takes_the_folder_of_a_maker() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("STD_1.d");
    std::fs::create_dir(&f).unwrap();
    let (code, out, err) = run(&["sample", "table", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"kind\":\"std\""), "{out}");
}

/// Only the `.wiff` reader measures its own files: the listing of any other format must not say 0 bytes.
#[test]
fn list_gives_the_size_of_a_file_whose_reader_does_not_measure_it() {
    let raw = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/thermo_uv/uv_field.raw"
    );
    let size = std::fs::metadata(raw).unwrap().len();
    let (code, out, err) = run(&["sample", "list", raw, "--json"]);
    assert_eq!(code, 0, "{err}");
    let want = format!("\"format\":\"ThermoRaw\",\"bytes\":{size},\"samples\"");
    assert!(out.contains(&want), "{out}");
}

#[test]
fn photocatalysis_matches_the_core_report() {
    let input = r#"{"observations":[{"id":"a","reactor":"R","phase":"initial","measured":100,"unit":"mg/L"}]}"#;
    let path = std::env::temp_dir().join(format!("mzlab-photo-{}.json", std::process::id()));
    std::fs::write(&path, input).unwrap();
    let (code, out, err) = run(&["sample", "removal", path.to_str().unwrap(), "--json"]);
    std::fs::remove_file(path).unwrap();
    assert_eq!(code, 0, "{err}");
    let report = mzlab_core::samples::photocatalysis::report_json(input).unwrap();
    assert_eq!(out, report + "\n");
}
