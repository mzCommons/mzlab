//! `sample pair`: the pairing check, its exit codes and its document.

use mzlab_core::json::parse;

/// The call of the contract test of missing inputs: a samples file that is not there.
pub(crate) const MISSING: &[&[&str]] = &[&["sample", "pair", "/nonexistent/s.json", "x.mzML"]];

fn run(args: &[&str]) -> (u8, String, String) {
    let o = crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn samples_file(dir: &std::path::Path, names: &[&str]) -> String {
    let files: Vec<_> = names
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    let path = dir.join("samples.json");
    std::fs::write(
        &path,
        mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files)),
    )
    .unwrap();
    path.to_string_lossy().into_owned()
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_pair_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Exit 0 for files that pair as written: status `complete`, no `pairing`, nothing on stderr.
#[test]
fn files_that_pair_as_written_are_exit_0() {
    let d = dir("a");
    let s = samples_file(&d, &["S_t0.mzML", "S_t10.mzML", "S_std.mzML"]);
    let (code, out, err) = run(&[
        "sample",
        "pair",
        &s,
        "S_t0.mzML",
        "S_t10.mzML",
        "S_std.mzML",
        "--json",
    ]);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let v = parse(out.as_bytes()).unwrap();
    assert_eq!(v.get("status").and_then(|x| x.str()), Some("complete"));
    assert!(v.get("pairing").unwrap().arr().is_empty());
}

/// A standard the series lacks and a dark control it has but the samples do not: exit 1, each choice with its evidence on stdout and stderr.
#[test]
fn the_check_names_what_it_left_out_and_what_it_proposed() {
    let d = dir("c");
    let s = samples_file(&d, &["S_t0.mzML", "S_t10.mzML", "S_std.mzML"]);
    let (code, out, err) = run(&[
        "sample",
        "pair",
        &s,
        "d/S_t0.mzML",
        "d/S_t10.mzML",
        "d/S_darkcontrol.mzML",
        "--json",
    ]);
    assert_eq!(code, 1, "{out}");
    let v = parse(out.as_bytes()).unwrap();
    assert_eq!(v.get("status").and_then(|x| x.str()), Some("adjusted"));
    let got: Vec<_> = v
        .get("pairing")
        .unwrap()
        .arr()
        .iter()
        .map(|n| {
            let t = |k: &str| n.get(k).and_then(|x| x.str()).unwrap().to_string();
            (t("action"), t("file"), t("role"), t("evidence"))
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "left_out".into(),
                "S_std.mzML".into(),
                "std".into(),
                "".into()
            ),
            (
                "proposed".into(),
                "S_darkcontrol.mzML".into(),
                "dark".into(),
                "darkcontrol".into()
            ),
        ]
    );
    assert!(
        err.contains("S_std.mzML")
            && err.contains("S_darkcontrol.mzML")
            && err.contains("darkcontrol"),
        "{err}"
    );
    // without --json the paired samples/1 alone
    let (_, bare, _) = run(&[
        "sample",
        "pair",
        &s,
        "S_t0.mzML",
        "S_t10.mzML",
        "S_darkcontrol.mzML",
    ]);
    assert_eq!(
        parse(bare.as_bytes())
            .unwrap()
            .get("samples")
            .unwrap()
            .arr()
            .len(),
        3
    );
}

/// A short mark (`dk`) that could be a dark control is a `short_tokens` entry and a `short:` line; the role, the status and the exit code stay.
#[test]
fn a_short_mark_is_listed_never_applied() {
    let d = dir("s");
    let s = samples_file(&d, &["S_t0.mzML", "S_dk_t10.mzML"]);
    let (code, out, err) = run(&["sample", "pair", &s, "S_t0.mzML", "S_dk_t10.mzML", "--json"]);
    assert_eq!(code, 0, "{out}");
    let v = parse(out.as_bytes()).unwrap();
    assert_eq!(v.get("status").and_then(|x| x.str()), Some("complete"));
    let t = &v.get("short_tokens").unwrap().arr()[0];
    let f = |k: &str| t.get(k).and_then(|x| x.str()).unwrap().to_string();
    assert_eq!(
        (f("file"), f("token"), f("could_be"), f("role")),
        (
            "S_dk_t10.mzML".into(),
            "dk".into(),
            "dark".into(),
            "sample".into()
        )
    );
    assert_eq!(
        err,
        "short: S_dk_t10.mzML \"dk\" at 2-4 could be dark (role kept: sample)\n"
    );
    let (_, out, _) = run(&["sample", "pair", &s, "S_t0.mzML", "S_dk_t10.mzML"]);
    assert!(out.contains("\"kind\":\"sample\""), "{out}");
}

/// The failure modes keep their codes: usage 2, a samples file that is not a samples/1 (a `sample-import/1` here) 3 with the hint naming the commands, a missing file 4.
#[test]
fn the_failure_modes_have_distinct_pinned_codes() {
    let d = dir("b");
    let s = samples_file(&d, &["S_t0.mzML"]);
    assert_eq!(run(&["sample", "pair", &s]).0, 2);
    assert_eq!(
        run(&["sample", "pair", &s, "x.mzML", "--table", "t.mzfeat"]).0,
        2
    );
    let wrong = d.join("import.json");
    std::fs::write(
        &wrong,
        "{\"schema\":\"sample-import/1\",\"samples\":{},\"report\":{}}",
    )
    .unwrap();
    let (code, out, err) = run(&[
        "sample",
        "pair",
        wrong.to_str().unwrap(),
        "S_t0.mzML",
        "--json",
    ]);
    assert_eq!(code, 3, "{out}");
    assert!(
        err.contains("sample table") && err.contains("sample import"),
        "{err}"
    );
    assert_eq!(
        parse(out.lines().next().unwrap().as_bytes())
            .unwrap()
            .get("error_key")
            .and_then(|x| x.str()),
        Some("error.badSamples")
    );
    assert_eq!(
        run(&["sample", "pair", "/no/such/samples.json", "S_t0.mzML"]).0,
        4
    );
    assert_eq!(
        run(&["sample", "pair", &s, "--table", "/no/such/t.mzfeat"]).0,
        4
    );
}

#[test]
fn discovered_pair_example_runs_with_the_named_series() {
    let (code, out, err) = run(&["commands", "--find", "sample", "table", "--json"]);
    assert_eq!(code, 0, "{err}");
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let pair = doc["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "sample pair")
        .unwrap();
    let sample = samples_file(&dir("example"), &["control.mzML", "sample.mzML"]);
    let example = pair["example"].as_str().unwrap();
    let args: Vec<_> = example
        .strip_prefix("mzlab-cli ")
        .unwrap()
        .split_ascii_whitespace()
        .map(|arg| {
            if arg == "samples.json" {
                sample.as_str()
            } else {
                arg
            }
        })
        .collect();
    let (code, out, err) = run(&args);
    assert_eq!(code, 0, "{err}");
    let result: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(result["schema"], "sample-pair/1");
    assert_eq!(result["status"], "complete");
}
