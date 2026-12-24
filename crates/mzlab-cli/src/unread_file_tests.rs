//! Several files with one that cannot be read: each command says which one it is and why.

fn run(args: &[&str]) -> crate::Outcome {
    crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// A file that is no data of an instrument, refused by every reader.
fn unreadable(dir: &std::path::Path) -> String {
    let p = dir.join("broken.mzML");
    std::fs::write(&p, "not a run").unwrap();
    p.display().to_string()
}

#[test]
fn a_file_of_several_that_cannot_be_read_is_named_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    let bad = unreadable(dir.path());
    let good = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../mzlab/web/esempi/HRMS-0min.mzML"
    );

    let o = run(&["estimate", good, &bad]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    assert!(
        o.stderr.contains(&format!("warning: {bad}: ")),
        "{}",
        o.stderr
    );
    let o = run(&["estimate", &bad]);
    assert!(
        o.stderr
            .starts_with("error: nothing could be measured: no file could be read"),
        "{}",
        o.stderr
    );

    for args in [
        vec!["features", good, &bad],
        vec!["raw", "info", good, &bad],
        vec!["sample", "list", good, &bad],
    ] {
        let o = run(&args);
        assert_ne!(o.code, 0, "{args:?}");
        let said = o
            .stderr
            .lines()
            .any(|l| l.starts_with("error: ") && l.contains("broken.mzML"));
        assert!(said, "{args:?}: {}", o.stderr);
    }
}
