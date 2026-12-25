//! A plan of the page on a maker's file, run from the command line on the file itself (an invented `.wiff` of `tools/wiff_grande.py`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn p(x: &Path) -> &str {
    x.to_str().unwrap()
}

fn cli(args: &[&str]) -> crate::Outcome {
    crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// A folder with `in/b.wiff`, whose samples are called `names`.
fn folder(tag: &str, names: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_made_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let made = Command::new("python3")
        .arg(tools.join("wiff_grande.py"))
        .arg(dir.join("in"))
        .args([
            "--name",
            "b",
            "--scans",
            "12",
            "--points",
            "40",
            "--samples",
            &names.len().to_string(),
            "--names",
            &names.join(","),
        ])
        .output()
        .expect("python3 is needed by this test");
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    dir
}

/// `flow run` of a plan of the page whose input is `name` with the SHA-256 `sha`, on what `given` names; the output goes to `out`.
fn run(dir: &Path, name: &str, sha: &str, given: &Path, out: &str) -> crate::Outcome {
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"{name}","sha256":"{sha}","type":"mzml"}}],"steps":[
        {{"id":"cen","step":"spectra.centroid@1","in":{{"source":["file:{name}"]}}}},{{"id":"idx","step":"index.mzidx@1","in":{{"source":"cen.mzml"}}}}]}}"#
    );
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    cli(&[
        "flow",
        "run",
        p(&dir.join("plan.json")),
        "--in",
        p(given),
        "--out",
        p(&dir.join(out)),
    ])
}

#[test]
fn a_plan_of_the_page_runs_on_the_makers_file_it_stands_for() {
    let dir = folder("one", &["Blank_1", "Std 0.5"]);
    let wiff = dir.join("in/b.wiff");
    let info = cli(&["file", "info", p(&wiff), "--json"]);
    let info = String::from_utf8(info.stdout).unwrap();
    let made = cli(&["file", "convert", p(&wiff), "--out", p(&dir.join("mz"))]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    let own =
        |f: &str| mzlab_core::budget::sha256_hex(&std::fs::read(dir.join("mz").join(f)).unwrap());

    // the site names the input by the identity `file info` gives, the app by the mzML, an open plan by nothing
    let site = crate::flow_set::identity(&wiff, 2).unwrap();
    assert!(
        info.contains(&crate::flow_set::identity(&wiff, 1).unwrap()),
        "{info}"
    );
    let mut plans = Vec::new();
    for (k, sha) in [site.as_str(), &own("b-2.mzML"), ""].iter().enumerate() {
        let out = format!("out{k}");
        let o = run(&dir, "Std 0.5.mzML", sha, &dir.join("in"), &out);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            own("b-2.mzML"),
            mzlab_core::budget::sha256_hex(
                &std::fs::read(dir.join(&out).join("inputs/Std 0.5.mzML")).unwrap()
            )
        );
        // the mzML alone, with no copy of the conversion beside it
        let kept = std::fs::read_dir(dir.join(&out).join("inputs")).unwrap();
        assert_eq!(kept.count(), 1);
        plans.push(std::fs::read(dir.join(&out).join("plan.json")).unwrap());
    }
    assert!(plans.iter().all(|x| *x == plans[0]));

    // a dry run shows the maker's file: its own mzML is gone when the text is read
    let plan = dir.join("dry.json");
    std::fs::write(&plan, &plans[0]).unwrap();
    let o = cli(&[
        "flow",
        "run",
        p(&plan),
        "--in",
        p(&wiff),
        "--dry-run",
        "--json",
    ]);
    let text = String::from_utf8(o.stdout).unwrap();
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(text.contains("b.wiff\""), "{text}");
    assert!(!text.contains("mzlab_made"), "{text}");

    // the file itself instead of its folder, and the other sample
    let o = run(&dir, "Blank_1.mzML", "", &wiff, "out3");
    assert_eq!(o.code, 0, "{}", o.stderr);

    // the hash of another file, and a sample that is in no file
    let o = run(
        &dir,
        "Blank_1.mzML",
        &"0".repeat(64),
        &dir.join("in"),
        "out4",
    );
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("err.flow.input.sha"), "{}", o.stderr);
    let o = run(&dir, "b.mzML", "", &dir.join("in"), "out5");
    assert_eq!(o.code, 4, "{}", o.stderr);
    assert!(o.stderr.contains("b.mzML not found"), "{}", o.stderr);

    // an mzML of that name is the input, whatever maker's file is near
    std::fs::copy(dir.join("mz/b-1.mzML"), dir.join("in/Blank_1.mzML")).unwrap();
    let o = run(
        &dir,
        "Blank_1.mzML",
        &own("b-1.mzML"),
        &dir.join("in"),
        "out6",
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!dir.join("out6/inputs").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_lone_sample_goes_by_the_name_of_its_file_too_and_a_doubt_is_said() {
    let dir = folder("two", &["Mix"]);
    let o = run(&dir, "b.mzML", "", &dir.join("in"), "out");
    assert_eq!(o.code, 0, "{}", o.stderr);
    // a dry run checks the plan and leaves nothing behind
    let plan = dir.join("plan.json");
    let o = cli(&[
        "flow",
        "run",
        p(&plan),
        "--in",
        p(&dir.join("in")),
        "--dry-run",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(!dir.join("in/inputs").exists());
    // the same sample name in two files: the plan does not say which
    for ext in ["wiff", "wiff.scan"] {
        let from = dir.join(format!("in/b.{ext}"));
        std::fs::copy(from, dir.join(format!("in/c.{ext}"))).unwrap();
    }
    let o = run(&dir, "Mix.mzML", "", &dir.join("in"), "out2");
    assert!(o.stderr.contains("found more than once"), "{}", o.stderr);
    std::fs::remove_dir_all(&dir).unwrap();
}
