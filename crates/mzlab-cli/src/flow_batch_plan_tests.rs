//! `flow batch --plan GROUP=FILE`: the plan and the sample list of the user are the ones that run, and what is wrong with them has its exit code.

use std::path::{Path, PathBuf};

use mzlab_core::flow::auto::Options;
use mzlab_core::flow::batch::Batch;
use mzlab_core::flow::plan_json;
use mzlab_core::json::Value;

use super::{args, batch, csv, dir, facts, group, run_with, series, state_of};

/// Writes the automatic plan of `series` with the lines of `edit`, as `flow auto --out` does, and gives the value of `--plan`.
fn plan_file(root: &Path, edit: &[&str], samples: impl Fn(String) -> String) -> String {
    let all = series().iter().map(|(n, b)| facts(n, b)).collect();
    let opts = Options {
        sets: edit.iter().map(|s| s.to_string()).collect(),
        ..Options::default()
    };
    let b = Batch::new(all, opts, crate::flow::steps(), Vec::new()).unwrap();
    let g = b.now(0).unwrap();
    let sub = root.join("mine");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("mzflow.json"), plan_json(&g.plan)).unwrap();
    std::fs::write(sub.join("samples.json"), samples(g.samples_json.clone())).unwrap();
    format!("g1={}", sub.join("mzflow.json").display())
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::str)
}

#[test]
fn the_plan_of_the_user_gives_the_table_of_its_own_values() {
    let root = dir("own");
    let set = ["det.min_height=1000000000"];
    let plan = plan_file(&root, &set, |s| s);
    let (auto_code, auto) = batch(&root, &series(), "auto", &[]);
    let (_, by_set) = batch(&root, &series(), "set", &["--set", set[0]]);
    let (code, own) = batch(&root, &series(), "own", &["--plan", &plan]);
    assert_eq!(auto_code, 0);
    assert_eq!(code, 0, "{own:?}");
    assert!(group(&auto).get("own_plan").is_none() && group(&by_set).get("own_plan").is_none());
    assert_eq!(
        group(&own).get("own_plan").and_then(Value::bool),
        Some(true)
    );
    assert_eq!(csv(&root, "own"), csv(&root, "set"));
    assert_ne!(csv(&root, "own"), csv(&root, "auto"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_sample_list_beside_the_plan_is_the_one_that_runs() {
    let root = dir("own_samples");
    let plan = plan_file(&root, &[], |s| s.replacen("\"blank\"", "\"control\"", 1));
    let (code, doc) = batch(&root, &series(), "out", &["--plan", &plan]);
    assert_eq!(code, 0, "{doc:?}");
    let files = group(&doc).get("files").unwrap().arr();
    assert_eq!(text(&files[0], "role"), Some("control"));
    let ran = std::fs::read(root.join("out/g1/samples.json")).unwrap();
    assert_eq!(ran, std::fs::read(root.join("mine/samples.json")).unwrap());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_the_plan_does_not_read_is_left_out_and_a_corrupt_one_leaves_the_plan() {
    let root = dir("own_files");
    let plan = plan_file(&root, &[], |s| s);
    let mut files = series();
    files[1].1 = vec![7u8; 4000];
    files.push(("s_t60.mzML", series()[1].1.clone()));
    let (code, doc) = batch(&root, &files, "out", &["--plan", &plan]);
    // the plan names the file by its hash too: another file of that name is refused, not run
    assert_eq!((code, text(group(&doc), "state")), (3, Some("invalid")));
    let bare = root.join("mine/mzflow.json");
    let t = std::fs::read_to_string(&bare).unwrap();
    let sha = mzlab_core::budget::sha256_hex(&series()[1].1);
    std::fs::write(&bare, t.replace(&sha, "")).unwrap();
    let (code, doc) = batch(&root, &files, "out2", &["--plan", &plan]);
    let g = group(&doc);
    assert_eq!((code, text(g, "state")), (1, Some("partial")), "{doc:?}");
    assert_eq!(state_of(g, "s_t10.mzML"), "error");
    assert_eq!(state_of(g, "s_t30.mzML"), "done");
    let left = &doc.get("left_out").unwrap().arr()[0];
    assert_eq!(
        (text(left, "file"), text(left, "reason")),
        (Some("s_t60.mzML"), Some("not_in_plan"))
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_wrong_group_a_missing_file_and_a_plan_without_its_inputs_have_their_codes() {
    let root = dir("own_wrong");
    let plan = plan_file(&root, &[], |s| s);
    let run = |value: &str| {
        let all: Vec<(PathBuf, _)> = series()
            .iter()
            .map(|(n, b)| (root.join("data").join(n), facts(n, b)))
            .collect();
        let a = args(&root.join("out"), &["--plan", value, "--dry-run"]);
        run_with(a, all, Vec::new())
    };
    assert_eq!(run(&plan).code, 0);
    let wrong = run(&plan.replacen("g1=", "g7=", 1));
    assert_eq!(wrong.code, 2);
    assert!(wrong.stderr.contains("g1"), "{}", wrong.stderr);
    assert_eq!(run("g1=nowhere.json").code, 4);
    assert!(super::super::args_of(vec!["a".into(), "--plan".into(), "x.json".into()]).is_err());

    let at = root.join("mine/mzflow.json");
    let t = std::fs::read_to_string(&at).unwrap();
    let more = "\"inputs\":[{\"name\":\"list.msp\",\"sha256\":\"\",\"type\":\"library\"},";
    let t = t
        .replacen("\"inputs\":[", more, 1)
        .replacen("\"inputs\": [", more, 1);
    assert!(t.contains("list.msp"));
    std::fs::write(&at, t).unwrap();
    let (code, doc) = batch(&root, &series(), "out", &["--plan", &plan]);
    let problem = group(&doc).get("problem").unwrap();
    assert_eq!(code, 3);
    assert_eq!(text(problem, "error_key"), Some("err.flow.input.missing"));
    let _ = std::fs::remove_dir_all(&root);
}
