//! `mzlab-cli raw log` on the synthetic Thermo `.raw` of the readers' tests (invented numbers, no status log): the TIC answered with the bytes of the reader's
//! own writer, the error of a series the file lacks with the list hint, and the exit codes pinned: 2 usage, 4 missing or unreadable file, 5 unknown series, 6 `--out`.

#[path = "../../mzlab-lettori/tests/common/thermo.rs"]
pub(crate) mod thermo;

use crate::execute;

fn run(args: &[&str]) -> (u8, String, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn raw(dir: &std::path::Path) -> String {
    let p = dir.join("x.raw");
    std::fs::write(&p, thermo::Raw::tsq(63, 10).bytes()).unwrap();
    p.to_str().unwrap().to_string()
}

#[test]
fn the_tic_is_the_readers_chromatogram_json() {
    let d = tempfile::tempdir().unwrap();
    let f = raw(d.path());
    let (code, out, err) = run(&["raw", "log", &f, "--series", "TIC"]);
    assert_eq!(code, 0, "{err}");
    let mut l = super::open(std::path::Path::new(&f)).unwrap();
    let want = mzlab_lettori::json::chromatogram_json(&l.chromatogram(0, "TIC").unwrap());
    assert_eq!(out.trim_end_matches('\n'), want);
    assert!(out.starts_with("{\"id\":\"TIC\",\"kind\":\"Tic\""), "{out}");
    // --json changes nothing on success; --out writes the same bytes
    assert_eq!(run(&["raw", "log", &f, "--series", "TIC", "--json"]).1, out);
    let o = d.path().join("tic.json");
    assert_eq!(
        run(&[
            "raw",
            "log",
            &f,
            "--series",
            "TIC",
            "--out",
            o.to_str().unwrap()
        ])
        .0,
        0
    );
    assert_eq!(
        std::fs::read_to_string(&o).unwrap().trim_end_matches('\n'),
        want
    );
}

#[test]
fn a_series_the_file_lacks_is_a_selector_error_naming_what_it_has() {
    let d = tempfile::tempdir().unwrap();
    let f = raw(d.path());
    let (code, _, err) = run(&[
        "raw",
        "log",
        &f,
        "--series",
        "status:Ion Source/Spray Voltage (kV)",
    ]);
    assert_eq!(code, 5, "{err}");
    assert!(err.contains("err.channel.unknown"), "{err}");
    assert!(
        err.contains("hint: the file has no instrument log series"),
        "{err}"
    );
    let (code, out, _) = run(&["raw", "log", &f, "--series", "trailer:Nothing", "--json"]);
    assert_eq!(code, 5);
    let v = mzlab_core::json::parse(out.as_bytes()).unwrap();
    assert_eq!(
        v.get("error_key").and_then(|k| k.str()),
        Some("err.channel.unknown"),
        "{out}"
    );
}

#[test]
fn the_exit_codes_are_pinned() {
    let d = tempfile::tempdir().unwrap();
    let f = raw(d.path());
    assert_eq!(run(&["raw", "log", &f]).0, 2, "no --series");
    assert_eq!(
        run(&["raw", "log", &f, &f, "--series", "TIC"]).0,
        2,
        "two files"
    );
    assert_eq!(
        run(&["raw", "log", &f, "--series", "TIC", "--bad"]).0,
        2,
        "unknown option"
    );
    assert_eq!(
        run(&["raw", "log", "/nonexistent/x.raw", "--series", "TIC"]).0,
        4
    );
    let bad = d.path().join("no").join("dir").join("o.json");
    assert_eq!(
        run(&[
            "raw",
            "log",
            &f,
            "--series",
            "TIC",
            "--out",
            bad.to_str().unwrap()
        ])
        .0,
        6
    );
    let junk = d.path().join("junk.raw");
    std::fs::write(&junk, b"not a raw file at all, only text").unwrap();
    let (code, _, err) = run(&["raw", "log", junk.to_str().unwrap(), "--series", "TIC"]);
    assert_eq!(code, 4, "{err}");
    assert!(err.contains("err.file.notThisFormat"), "{err}");
    let help = run(&["raw", "log", "--help"]);
    assert_eq!(help.0, 0);
    assert!(help.1.contains("--series ID"));
}

/// An open format has no instrument log: the message names the command that reads its chromatograms, with the path ready for a shell.
#[test]
fn an_open_format_is_sent_to_trace_chrom() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("my run.mzML");
    std::fs::write(&f, "<mzML/>").unwrap();
    let (code, _, err) = run(&["raw", "log", f.to_str().unwrap(), "--series", "TIC"]);
    assert_eq!(code, 2, "{err}");
    let want = format!("mzlab-cli trace chrom '{}' --id tic", f.display());
    assert!(err.contains(&want), "{err}");
}
