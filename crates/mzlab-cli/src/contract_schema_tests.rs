//! Every `--json` answer names its schema under the key `schema`. A sweep over the commands that run on one synthetic mzML (the gaps, on the public example); the few answers that
//! once lacked it (`dad delay`, `peak table --auto`) are in the sweep too.

use super::{run, text};

const COMMANDS: &[&str] = &[
    "file info {F} --json",
    "dad delay {E} --json",
    "peak table {F} --auto",
    "file items {F}",
    "file functions {F}",
    "file channels {F} --json",
    "file validate {F} --json",
    "raw info {F} --json",
    "raw masscal {F} --json",
    "trace chrom {F} --id tic",
    "trace xic {F} --mz 241.3 --da 0.3",
    "sample list {F} --json",
    "estimate {F} --json",
    "ion mz C6H12O6 --json",
    "ion formula 241.3 --json",
    "ion pattern C6H12O6 [M+H]+",
    "commands --json",
    "schema --json",
    "flow steps --json --id features.detect",
    "version --json",
];

fn answer(cmd: &str, file: &str, example: &str) -> Option<serde_json::Value> {
    let a: Vec<String> = cmd
        .split(' ')
        .map(|w| w.replace("{F}", file).replace("{E}", example))
        .collect();
    let o = run(&a.iter().map(String::as_str).collect::<Vec<_>>());
    serde_json::from_str(&text(&o)).ok()
}

#[test]
fn every_json_answer_carries_a_schema_key() {
    let d = std::env::temp_dir().join(format!("mzlab_cli_schema_keys_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("s.mzML");
    std::fs::write(&f, crate::tests::mzml(2.0)).unwrap();
    let f = f.display().to_string();
    // the public example has a DAD matrix and chromatographic peaks
    let e = format!(
        "{}/../../mzlab/web/esempi/FullScan-0min.mzML",
        env!("CARGO_MANIFEST_DIR")
    );
    for c in COMMANDS {
        let v = answer(c, &f, &e).unwrap_or_else(|| panic!("{c}: no JSON object on stdout"));
        assert!(v.get("schema").is_some(), "{c}: no `schema` key");
    }
    // `raw masscal` keeps `format` beside `schema`
    let m = answer("raw masscal {F} --json", &f, &e).unwrap();
    assert_eq!(m["schema"], m["format"]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn positional_commands_reject_unknown_options() {
    for a in [
        vec!["sample", "group", "a.mzML", "--bogus"],
        vec!["db", "normative", "bogus"],
        vec!["db", "normative", "pack", "a", "b", "--bogus"],
        vec!["flow", "command", "plan.json", "--bogus"],
    ] {
        let o = run(&a);
        assert_eq!(o.code, 2, "{a:?}: {}", o.stderr);
        assert!(o.stdout.is_empty() || a[0] == "sample", "{a:?}");
    }
}
