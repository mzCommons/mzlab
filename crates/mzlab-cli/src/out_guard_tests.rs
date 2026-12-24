//! `--out` never overwrites an input (exit 2, `err.cli.out.input`, nothing written), `--out -` is refused (`err.cli.out.dash`), and a file is
//! written whole through a rename; `--report`, `--notes` and `--full` get the same refusal (`err.cli.out.flagInput`) and the same whole write.

use crate::extract::tests::{dir, mzml_file, run};

fn refused(o: &crate::Outcome, key: &str) {
    assert_eq!(o.code, crate::exit::USAGE, "{}", o.stderr);
    assert!(o.stderr.contains("--out"), "{}", o.stderr);
    assert_eq!(
        o.error.as_ref().map(|e| e.key.clone()),
        Some(key.to_string())
    );
}

#[test]
fn trace_features_and_spectrum_list_leave_the_input_as_it_was() {
    let (d, f) = mzml_file("out_guard");
    let before = std::fs::read(&f).unwrap();
    let cases: [&[&str]; 3] = [
        &[
            "trace", "xic", &f, "--mz", "300", "--da", "0.5", "--out", &f,
        ],
        &["features", &f, "--out", &f],
        &["spectrum", "list", &f, "--out", &f],
    ];
    for args in cases {
        refused(&run(args), "err.cli.out.input");
        assert_eq!(std::fs::read(&f).unwrap(), before, "{args:?}");
    }
    // the `--out=PATH` spelling and a path that reaches the file through `..`
    let sneaky = format!(
        "{}/../{}/a.mzML",
        f.trim_end_matches("/a.mzML"),
        d.file_name().unwrap().to_string_lossy()
    );
    for out in [format!("--out={f}"), format!("--out={sneaky}")] {
        refused(&run(&["spectrum", "list", &f, &out]), "err.cli.out.input");
    }
    assert_eq!(std::fs::read(&f).unwrap(), before);
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn a_symlink_to_the_input_is_refused_too() {
    let (d, f) = mzml_file("out_guard_link");
    let before = std::fs::read(&f).unwrap();
    let link = d.join("link.csv");
    std::os::unix::fs::symlink(&f, &link).unwrap();
    let l = link.to_string_lossy().into_owned();
    refused(
        &run(&["spectrum", "list", &f, "--out", &l]),
        "err.cli.out.input",
    );
    assert_eq!(std::fs::read(&f).unwrap(), before);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_member_of_an_input_dataset_is_refused() {
    let d = dir("out_guard_set");
    let acq = d.join("run.D");
    std::fs::create_dir_all(acq.join("AcqData")).unwrap();
    let inside = acq.join("AcqData").join("answer.json");
    let a = acq.to_string_lossy().into_owned();
    let o = inside.to_string_lossy().into_owned();
    refused(
        &run(&["spectrum", "list", &a, "--out", &o]),
        "err.cli.out.input",
    );
    assert!(!inside.exists());
    // the half of a SCIEX pair is a member of the dataset the other half names
    let (wiff, scan) = (d.join("s.wiff"), d.join("s.wiff.scan"));
    std::fs::write(&wiff, b"w").unwrap();
    std::fs::write(&scan, b"s").unwrap();
    let (w, s) = (
        wiff.to_string_lossy().into_owned(),
        scan.to_string_lossy().into_owned(),
    );
    refused(
        &run(&["spectrum", "list", &w, "--out", &s]),
        "err.cli.out.input",
    );
    assert_eq!(std::fs::read(&scan).unwrap(), b"s");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn out_dash_is_refused_and_writes_no_file() {
    let (d, f) = mzml_file("out_guard_dash");
    let dash = d.join("-");
    let o = run(&["spectrum", "list", &f, "--out", "-"]);
    refused(&o, "err.cli.out.dash");
    assert!(!std::path::Path::new("-").exists() && !dash.exists());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn another_path_is_written_whole_and_leaves_no_temporary_file() {
    let (d, f) = mzml_file("out_guard_ok");
    let out = d.join("list.json");
    std::fs::write(&out, b"old").unwrap();
    let o = run(&["spectrum", "list", &f, "--out", &out.to_string_lossy()]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("scanlist/1"), "{text}");
    let left: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(left.iter().all(|n| !n.ends_with(".part")), "{left:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_failed_write_leaves_the_old_file_and_no_part() {
    let d = dir("out_guard_fail");
    let old = d.join("keep.json");
    std::fs::write(&old, b"old").unwrap();
    // the folder of the output is missing: nothing is created, exit 6
    let missing = d.join("no_such").join("x.json");
    let o = crate::emit(b"new".to_vec(), &Some(missing));
    assert_eq!(o.code, crate::exit::OUTPUT);
    assert_eq!(std::fs::read(&old).unwrap(), b"old");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(d);
}

/// `--report`, `--notes` and `--full` that name an input: exit 2, `err.cli.out.flagInput` naming the flag, the input's SHA-256 unchanged.
fn refused_flag(args: &[&str], flag: &str, f: &str, before: &str) {
    let o = run(args);
    assert_eq!(o.code, crate::exit::USAGE, "{args:?}: {}", o.stderr);
    assert!(o.stderr.contains(flag), "{}", o.stderr);
    let e = o.error.as_ref().unwrap();
    assert_eq!(e.key, "err.cli.out.flagInput", "{args:?}");
    let sha = mzlab_core::budget::sha256_hex(&std::fs::read(f).unwrap());
    assert_eq!(sha, before, "{args:?}");
}

#[test]
fn report_notes_and_full_never_overwrite_an_input() {
    let (d, f) = mzml_file("out_guard_flags");
    let before = mzlab_core::budget::sha256_hex(&std::fs::read(&f).unwrap());
    for flag in ["--report", "--notes"] {
        refused_flag(&["features", &f, flag, &f], flag, &f, &before);
        let eq = format!("{flag}={f}");
        refused_flag(&["features", &f, &eq], flag, &f, &before);
    }
    refused_flag(
        &["raw", "scan", &f, "--rt", "2.9,3.1", "--full", &f],
        "--full",
        &f,
        &before,
    );
    #[cfg(unix)]
    {
        let link = d.join("link.json");
        std::os::unix::fs::symlink(&f, &link).unwrap();
        let l = link.to_string_lossy().into_owned();
        refused_flag(&["features", &f, "--report", &l], "--report", &f, &before);
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_figure_a_log_and_a_conversion_report_never_overwrite_an_input() {
    let (d, f) = mzml_file("out_guard_more");
    let before = mzlab_core::budget::sha256_hex(&std::fs::read(&f).unwrap());
    let targets = d.join("targets.csv").to_string_lossy().into_owned();
    let rows = "id,mz,rt_min,rt_max\nA,300,1,3\n";
    std::fs::write(&targets, rows).unwrap();
    let xic = ["--mz", "300", "--rt", "1,3"];
    let lines: [(Vec<&str>, &str); 5] = [
        ([&["raw", "isotopes", &f][..], &xic].concat(), "--figure"),
        (
            [&["raw", "profile", &f, "--samples", &targets][..], &xic].concat(),
            "--figure",
        ),
        (vec!["trace", "cascade", &f], "--figure"),
        (vec!["quant", "targets", "--targets", &targets, &f], "--log"),
        (
            vec!["file", "convert", &f, "--out", "converted"],
            "--report",
        ),
    ];
    for (mut args, flag) in lines {
        args.extend([flag, f.as_str()]);
        refused_flag(&args, flag, &f, &before);
    }
    // the targets table is an input too
    let log = [
        "quant",
        "targets",
        "--targets",
        &targets,
        &f,
        "--log",
        &targets,
    ];
    let table = mzlab_core::budget::sha256_hex(rows.as_bytes());
    refused_flag(&log, "--log", &targets, &table);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_folder_value_is_refused_when_the_file_it_would_write_there_is_an_input() {
    let d = dir("out_guard_member");
    let dd = d.to_string_lossy().into_owned();
    for (name, args) in [
        (
            "raw-scan.csv",
            vec!["raw", "scan", "IN", "--rt", "2.9,3.1", "--full", &dd],
        ),
        (
            "features-report.json",
            vec!["features", "IN", "--report", &dd],
        ),
    ] {
        let input = d.join(name);
        std::fs::write(&input, crate::tests::mzml(10.0)).unwrap();
        let i = input.to_string_lossy().into_owned();
        let before = mzlab_core::budget::sha256_hex(&std::fs::read(&input).unwrap());
        let args: Vec<&str> = args
            .iter()
            .map(|a| if *a == "IN" { &i } else { *a })
            .collect();
        let flag = args[args.len() - 2];
        refused_flag(&args, flag, &i, &before);
    }
    // a member of an input dataset given to `--report`
    let acq = d.join("run.D");
    std::fs::create_dir_all(&acq).unwrap();
    let inside = acq.join("report.json");
    let (a, o) = (
        acq.to_string_lossy().into_owned(),
        inside.to_string_lossy().into_owned(),
    );
    let refusal = run(&["features", &a, "--report", &o]);
    assert_eq!(
        refusal.error.map(|e| e.key),
        Some("err.cli.out.flagInput".into())
    );
    assert!(!inside.exists());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_report_and_notes_of_features_are_written_whole() {
    let (d, f) = mzml_file("out_guard_feat_ok");
    let (rep, notes, csv) = (d.join("r.json"), d.join("n.json"), d.join("t.csv"));
    for p in [&rep, &notes] {
        std::fs::write(p, b"old").unwrap();
    }
    let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let (r, n, c) = (s(&rep), s(&notes), s(&csv));
    let o = run(&["features", &f, "--out", &c, "--report", &r, "--notes", &n]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(std::fs::read_to_string(&rep)
        .unwrap()
        .contains("features-report/1"));
    assert!(std::fs::read_to_string(&notes)
        .unwrap()
        .contains("features-notes/1"));
    let left: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(left.iter().all(|n| !n.ends_with(".part")), "{left:?}");
    let _ = std::fs::remove_dir_all(d);
}
