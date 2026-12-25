//! `mzlab-cli quant union` through the real binary: the target list equals the engine's (the function of the app route and of the site's `.wasm`), exit codes tell
//! a bad table (3), usage (2), a missing file (4) and an unwritable output (6) apart, and the list feeds `quant targets`: every cell of a series equals the pass of
//! that series alone, and a target that a file does not hold is an explicit `absent` row.

#[path = "shared/cli_at.rs"]
mod cli_at;

use cli_at::cli;
use std::path::{Path, PathBuf};

#[path = "../../mzlab-feat/tests/common_quant/mod.rs"]
#[allow(dead_code)]
mod common_quant;
use common_quant::{mzml, Ion};

const SERIES_A: &str = "id,mz,rt,rt_range:min,rt_range:max,charge\n1,200,5,4.8,5.2,1\n2,300,6,5.8,6.2,1\n3,400.3,2,1.8,2.2,1\n";
const SERIES_B: &str =
    "id,mz,rt,rt_range:min,rt_range:max,charge\n1,200,5.1,4.9,5.3,1\n2,500,7,6.8,7.2,1\n";

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_quant_union_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.csv"), SERIES_A).unwrap();
    std::fs::write(d.join("b.csv"), SERIES_B).unwrap();
    let a = [
        Ion(200.0, 5.0, 50000.0, 0.1),
        Ion(300.0, 6.0, 40000.0, 0.1),
        Ion(400.3, 2.0, 50000.0, 0.1),
    ];
    let b = [Ion(200.0, 5.1, 40000.0, 0.1), Ion(500.0, 7.0, 30000.0, 0.1)];
    std::fs::write(d.join("A.mzML"), mzml(&a, 1)).unwrap();
    std::fs::write(d.join("B.mzML"), mzml(&b, 2)).unwrap();
    d
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn request(d: &Path) -> String {
    let t = |n: &str| {
        format!(
            "{{\"name\":\"{n}\",\"text\":{}}}",
            mzlab_core::jsonb::write(&mzlab_core::json::Value::Str(
                std::fs::read_to_string(d.join(n)).unwrap()
            ))
        )
    };
    format!(
        "{{\"tables\":[{},{}],\"params\":{{\"rt_tol\":\"0.3\"}}}}",
        t("a.csv"),
        t("b.csv")
    )
}

#[test]
fn the_cli_gives_the_bytes_of_the_engine_as_csv_and_as_json() {
    let d = dir("bytes");
    let doc = mzlab_core::series_union::route(&request(&d)).unwrap();
    let v = mzlab_core::json::parse(doc.as_bytes()).unwrap();
    let o = cli(&["quant", "union", "a.csv", "b.csv", "--rt-tol", "0.3"], &d);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    assert_eq!(text(&o.stdout), v.get("csv").unwrap().str().unwrap());
    let j = cli(
        &[
            "quant",
            "union",
            "a.csv",
            "b.csv",
            "--set",
            "rt_tol=0.3",
            "--json",
        ],
        &d,
    );
    let body = text(&j.stdout);
    let head = doc.strip_suffix('}').unwrap();
    assert!(
        body.starts_with(head) && body[head.len()..].starts_with(",\"citation\""),
        "{body}"
    );
    // 5 rows, the 200 of both series is one target
    assert!(
        text(&o.stderr)
            .contains("5 rows of 2 series -> 4 targets (1 of them from more than one series)"),
        "{}",
        text(&o.stderr)
    );
    let out = cli(
        &[
            "quant", "union", "a.csv", "b.csv", "--rt-tol", "0.3", "--out", "u.csv",
        ],
        &d,
    );
    assert!(out.stdout.is_empty());
    assert_eq!(
        std::fs::read_to_string(d.join("u.csv")).unwrap(),
        text(&o.stdout)
    );
}

#[test]
fn exit_codes_tell_the_failures_apart() {
    let d = dir("exits");
    std::fs::write(d.join("bad.csv"), "id,mz,rt\nx,abc,1\n").unwrap();
    let code = |args: &[&str]| cli(args, &d).status.code();
    assert_eq!(code(&["quant", "union", "bad.csv"]), Some(3));
    assert_eq!(code(&["quant", "union", "a.csv", "--da", "9"]), Some(2));
    assert_eq!(code(&["quant", "union", "a.csv", "--bogus"]), Some(2));
    assert_eq!(code(&["quant", "union"]), Some(2));
    assert_eq!(code(&["quant", "union", "missing.csv"]), Some(4));
    assert_eq!(
        code(&["quant", "union", "a.csv", "--out", "no/such/dir/u.csv"]),
        Some(6)
    );
    assert_eq!(
        code(&["quant", "union", "a.csv", "--out", "a.csv"]),
        Some(2),
        "an input is never overwritten"
    );
    let e = text(&cli(&["quant", "union", "bad.csv"], &d).stderr);
    assert!(
        e.contains("Row 2 of the table bad.csv") && e.contains("bad_mz"),
        "{e}"
    );
}

fn rows(csv: &str) -> Vec<Vec<String>> {
    csv.lines()
        .skip(1)
        .map(|l| l.split(',').map(String::from).collect())
        .collect()
}

#[test]
fn the_union_then_quant_targets_gives_the_cells_of_each_series_alone() {
    let d = dir("chain");
    let u = cli(
        &[
            "quant",
            "union",
            "a.csv",
            "b.csv",
            "--rt-tol",
            "0.3",
            "--out",
            "union.csv",
        ],
        &d,
    );
    assert_eq!(u.status.code(), Some(0), "{}", text(&u.stderr));
    // series A alone: its own table as targets (same m/z and window)
    std::fs::write(
        d.join("own.csv"),
        "id,mz,rt_min,rt_max\na1,200,4.8,5.2\na2,300,5.8,6.2\na3,400.3,1.8,2.2\n",
    )
    .unwrap();
    let alone = cli(&["quant", "targets", "--targets", "own.csv", "A.mzML"], &d);
    let all = cli(
        &[
            "quant",
            "targets",
            "--targets",
            "union.csv",
            "A.mzML",
            "B.mzML",
        ],
        &d,
    );
    assert_eq!(
        (alone.status.code(), all.status.code()),
        (Some(0), Some(0)),
        "{}",
        text(&all.stderr)
    );
    let (alone, all) = (rows(&text(&alone.stdout)), rows(&text(&all.stdout)));
    assert_eq!(all.len(), 2 * 4, "every file x every target, none hidden");
    let union = rows(&std::fs::read_to_string(d.join("union.csv")).unwrap());
    let id_of = |mz: &str| union.iter().find(|r| r[1] == mz).unwrap()[0].clone();
    for (a, mz) in alone.iter().zip(["200", "300", "400.3"]) {
        let cell = all
            .iter()
            .find(|r| r[0] == "A.mzML" && r[1] == id_of(mz))
            .unwrap();
        // area, height, sn, rt, flag, state, points, shape: the same numbers (the window start/end columns follow the window)
        assert_eq!(a[2..10], cell[2..10], "{mz}");
    }
    let state = |file: &str, mz: &str| {
        all.iter()
            .find(|r| r[0] == file && r[1] == id_of(mz))
            .unwrap()[7]
            .clone()
    };
    assert_eq!(
        (
            state("A.mzML", "500").as_str(),
            state("B.mzML", "300").as_str()
        ),
        ("absent", "absent")
    );
    assert_eq!(
        (
            state("A.mzML", "200").as_str(),
            state("B.mzML", "200").as_str()
        ),
        ("detected", "detected")
    );
}

#[test]
fn polarity_any_is_the_default_and_a_sign_stamps_the_rows_that_have_none() {
    let d = dir("polarity");
    let base = ["quant", "union", "a.csv", "b.csv"];
    let run = |extra: &[&str]| {
        let mut a = base.to_vec();
        a.extend_from_slice(extra);
        let o = cli(&a, &d);
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
        text(&o.stdout)
    };
    let default = run(&[]);
    assert_eq!(run(&["--polarity", "any"]), default, "--polarity any");
    assert_eq!(
        run(&["--set", "polarity=any"]),
        default,
        "--set polarity=any"
    );
    let plus = run(&["--polarity", "+"]);
    assert_ne!(plus, default, "a sign changes the polarity column");
    assert_eq!(run(&["--set", "polarity=+"]), plus, "--set polarity=+");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn origin_is_opt_in_names_the_input_tables_and_quant_targets_still_reads_the_list() {
    let d = dir("origin");
    let run = |extra: &[&str]| {
        let mut a = vec!["quant", "union", "a.csv", "b.csv", "--rt-tol", "0.3"];
        a.extend_from_slice(extra);
        cli(&a, &d)
    };
    let off = run(&[]);
    assert_eq!(off.status.code(), Some(0), "{}", text(&off.stderr));
    assert_eq!(
        text(&run(&["--origin", "off"]).stdout),
        text(&off.stdout),
        "--origin off is the default"
    );
    assert!(!text(&off.stdout).contains("origin"));
    let on = run(&["--origin", "on"]);
    assert_eq!(on.status.code(), Some(0), "{}", text(&on.stderr));
    let csv = text(&on.stdout);
    assert_eq!(
        text(&run(&["--set", "origin=on"]).stdout),
        csv,
        "--set origin=on"
    );
    assert!(
        csv.starts_with("id,mz,rt_min,rt_max,polarity,role,origin\n"),
        "{csv}"
    );
    // 200 is in both series; 300 and 400.3 only in a.csv, 500 only in b.csv
    let of = |o: &str| {
        csv.lines()
            .filter(|l| l.ends_with(&format!(",{o}")))
            .count()
    };
    assert_eq!(
        (of("a.csv+b.csv"), of("a.csv"), of("b.csv")),
        (1, 2, 1),
        "{csv}"
    );
    // the same list as JSON: the origin of each target and the count per combination
    let j = run(&["--origin", "on", "--json"]);
    let v = mzlab_core::json::parse(&j.stdout).unwrap();
    assert_eq!(v.get("origins").unwrap().arr().len(), 3);
    assert_eq!(
        v.get("csv").and_then(mzlab_core::json::Value::str),
        Some(csv.as_str())
    );
    // the extra column does not disturb the sweep
    std::fs::write(d.join("union.csv"), &csv).unwrap();
    let q = cli(
        &[
            "quant",
            "targets",
            "--targets",
            "union.csv",
            "A.mzML",
            "B.mzML",
        ],
        &d,
    );
    assert_eq!(q.status.code(), Some(0), "{}", text(&q.stderr));
    // a value that is neither is a usage error with its own exit code
    assert_eq!(run(&["--origin", "maybe"]).status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&d);
}

/// An aligned table (one state column per file): each file is a series, the accepted states pick its rows, and the choice is in the document.
#[test]
fn an_aligned_table_is_one_series_per_file_and_logs_its_states() {
    let d = dir("aligned");
    let t = "id,mz,rt,rt_range:min,rt_range:max,datafile:A:feature_state,datafile:B:feature_state\n\
1,200,5,4.8,5.2,DETECTED,DETECTED\n2,300,6,5.8,6.2,TARGETED,UNKNOWN\n3,400,7,6.8,7.2,UNKNOWN,FILLED\n";
    std::fs::write(d.join("al.csv"), t).unwrap();
    let run = |extra: &[&str]| {
        let mut a = vec!["quant", "union", "al.csv", "--json"];
        a.extend_from_slice(extra);
        let o = cli(&a, &d);
        assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
        mzlab_core::json::parse(o.stdout.as_slice()).unwrap()
    };
    let n = |v: &mzlab_core::json::Value, k: &str| {
        v.get("counts").unwrap().get(k).unwrap().f64().unwrap() as usize
    };
    let v = run(&[]);
    assert_eq!(
        (n(&v, "rows_in"), n(&v, "targets")),
        (3, 2),
        "the forced cell stays out by default"
    );
    assert_eq!(
        v.get("params").unwrap().get("states").unwrap().str(),
        Some("detected,filled")
    );
    let v = run(&["--states", "detected,filled,targeted"]);
    assert_eq!(n(&v, "rows_in"), 4);
    assert_eq!(
        cli(&["quant", "union", "al.csv", "--states", "bogus"], &d)
            .status
            .code(),
        Some(2)
    );
}

/// `--blanks` with `--samples` adds the contaminant columns of the inclusion list (`contaminant::flag_list`, the function of the Flow step and of the
/// `interp` `.wasm`), `--json` carries the flagged list as `flagged_csv` beside the unchanged `csv`, `--set blank_fold` is the threshold, the rows still
/// feed `quant targets`, and each failure has its exit code.
#[test]
fn blanks_add_the_contaminant_columns_and_quant_targets_still_reads_the_list() {
    let d = dir("blanks");
    let gold = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mzlab-feat/tests/data/union");
    let (t, s) = (gold.join("blanks.mzfeat"), gold.join("blanks.samples.json"));
    let (t, s) = (t.to_str().unwrap(), s.to_str().unwrap());
    let plain = text(&cli(&["quant", "union", "a.csv", "b.csv", "--rt-tol", "0.3"], &d).stdout);
    let base = [
        "quant",
        "union",
        "a.csv",
        "b.csv",
        "--rt-tol",
        "0.3",
        "--blanks",
        t,
        "--samples",
        s,
    ];
    let o = cli(&base, &d);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let want = mzlab_feat::contaminant::flag_list(
        &plain,
        &std::fs::read(t).unwrap(),
        &std::fs::read(s).unwrap(),
        3.0,
        0.0,
    )
    .unwrap();
    assert_eq!(text(&o.stdout), want);
    assert!(
        want.starts_with(
            "id,mz,rt_min,rt_max,polarity,role,contaminant,blank_fold,blank_value,rule\n"
        ),
        "{want}"
    );
    let j = cli(&[&base[..], &["--json"]].concat(), &d);
    let v = mzlab_core::json::parse(&j.stdout).unwrap();
    assert_eq!(
        v.get("flagged_csv").and_then(|x| x.str()),
        Some(want.as_str())
    );
    assert_eq!(v.get("csv").and_then(|x| x.str()), Some(plain.as_str()));
    let loose = cli(
        &[
            &base[..],
            &["--set", "blank_tol=-1", "--set", "blank_fold=1"],
        ]
        .concat(),
        &d,
    );
    assert!(
        text(&loose.stdout).contains("blank_fold<1 mean blank area +-1 Da"),
        "{}",
        text(&loose.stdout)
    );
    std::fs::write(d.join("flagged.csv"), &want).unwrap();
    let q = cli(
        &[
            "quant",
            "targets",
            "--targets",
            "flagged.csv",
            "A.mzML",
            "B.mzML",
        ],
        &d,
    );
    assert_eq!(q.status.code(), Some(0), "{}", text(&q.stderr));
}

fn golden(n: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mzlab-feat/tests/data/union")
        .join(n);
    p.to_str().unwrap().to_string()
}

/// `--blanks` without `--samples` is usage (2), a missing blank table 4, a samples file that cannot be used 3, a fold under 1 usage (2).
#[test]
fn blanks_failures_have_their_exit_codes() {
    let d = dir("blank_exits");
    let (t, s) = (golden("blanks.mzfeat"), golden("blanks.samples.json"));
    let (t, s) = (t.as_str(), s.as_str());
    let code = |args: &[&str]| {
        cli(&[&["quant", "union", "a.csv"], args].concat(), &d)
            .status
            .code()
    };
    assert_eq!(code(&["--blanks", t]), Some(2), "--blanks needs --samples");
    assert_eq!(code(&["--blanks", "none.mzfeat", "--samples", s]), Some(4));
    assert_eq!(code(&["--blanks", t, "--samples", "a.csv"]), Some(3));
    assert_eq!(
        code(&["--blanks", t, "--samples", s, "--set", "blank_fold=0.5"]),
        Some(2)
    );
}
