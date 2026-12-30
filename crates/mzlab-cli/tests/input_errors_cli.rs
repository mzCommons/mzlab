//! An input that is not there is named in the answer, whatever the command, and `flow results` reads a run made without `samples.json`.

use std::path::Path;
use std::process::{Command, Stdio};

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

#[test]
fn a_missing_input_is_named() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("graph.json"), "{}").unwrap();
    let gone = "gone.mzML";
    let calls: &[&[&str]] = &[
        &["file", "info", gone],
        &["file", "channels", gone],
        &["file", "method", gone],
        &["file", "info", "gone.raw"],
        &["file", "channels", "gone.wiff"],
        &["spectrum", "list", "gone.raw"],
        &["msn", "graph", "gone.raw"],
        &["file", "inventory", "gone.wiff"],
        &["file", "verify", "gone.wiff", "--against", "gone.wiff"],
        &["spectrum", "list", gone],
        &["spectrum", "injections", gone],
        &["trace", "tic-ion", gone, "--rt", "1"],
        &["msn", "graph", gone],
        &["msn", "compare", "gone.json", "graph.json"],
        &["msn", "lib", "build", "gone.tsv"],
        &["msn", "lib", "export", "gone.json"],
    ];
    for args in calls {
        let (code, out) = run(d.path(), &[args, &["--json"][..]].concat());
        assert_eq!(code, 4, "{args:?}: {out}");
        assert!(
            out.contains("\"error_key\":\"err.cli.file\"") && out.contains("gone."),
            "{args:?}: {out}"
        );
    }
}

#[test]
fn file_info_declares_the_exit_of_a_partly_read_batch() {
    let d = tempfile::tempdir().unwrap();
    for command in ["info", "index"] {
        let (_, out) = run(d.path(), &["commands", "--json", "file", command]);
        assert!(out.contains("\"exit_codes\":[0,1,"), "{out}");
    }
}

#[test]
fn flow_results_reads_a_run_without_samples() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let d = tempfile::tempdir().unwrap();
    let files = ["FullScan-0min.mzML", "FullScan-5min.mzML"];
    for f in files {
        std::fs::copy(examples.join(f), d.path().join(f)).unwrap();
    }
    assert_eq!(
        run(
            d.path(),
            &["flow", "auto", files[0], files[1], "--out", "auto"]
        )
        .0,
        0
    );
    std::fs::copy(
        d.path().join("auto/g1/samples.json"),
        d.path().join("samples.json"),
    )
    .unwrap();
    assert_eq!(
        run(
            d.path(),
            &[
                "flow",
                "run",
                "auto/g1/mzflow.json",
                "--in",
                ".",
                "--out",
                "out"
            ]
        )
        .0,
        0
    );
    assert!(!d.path().join("out/samples.json").exists());
    let (code, csv) = run(d.path(), &["flow", "results", "out"]);
    assert_eq!(code, 0, "{csv}");
    assert!(
        csv.lines()
            .next()
            .unwrap()
            .contains("datafile:FullScan-5min:area"),
        "{csv}"
    );
}
