//! `mzlab-cli raw events` on synthetic files (invented numbers): the entries are the bytes of `method/1.log` of the reader, a file with no log answers `n` 0, the
//! mzML written from the `.raw` gives the same entries, and the exit codes are pinned: 2 usage, 4 missing or unreadable, 5 unknown sample, 6 `--out`.

use crate::execute;
use crate::raw_cmd::log::tests::thermo;

fn run(args: &[&str]) -> (u8, String, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn raw(dir: &std::path::Path, errors: &[(f32, &str)]) -> String {
    let p = dir.join("x.raw");
    let mut r = thermo::Raw::tsq(63, 10);
    r.errors = errors.iter().map(|(t, s)| (*t, s.to_string())).collect();
    std::fs::write(&p, r.bytes()).unwrap();
    p.to_str().unwrap().to_string()
}

const TWO: [(f32, &str); 2] = [(0.1, "Warning: spray unstable"), (0.5, "Vial 1 at 40 °C")];

#[test]
fn the_entries_are_the_bytes_of_the_method_document() {
    let d = tempfile::tempdir().unwrap();
    let f = raw(d.path(), &TWO);
    let (code, out, err) = run(&["raw", "events", &f, "--json"]);
    assert_eq!(code, 0, "{err}");
    let mut l = super::super::log::open(std::path::Path::new(&f)).unwrap();
    let doc = l.method(0).unwrap();
    let at = doc.find("\"log\":[").unwrap() + 6;
    let log = &doc[at..=at + doc[at..].find("}]").unwrap() + 1];
    assert!(log.contains("\"t_min\":0.5,"), "{log}");
    assert_eq!(
        out,
        format!("{{\"schema\":\"raw-events/1\",\"file\":\"x.raw\",\"sample\":null,\"format\":\"thermo-raw\",\"n\":2,\"events\":{log}}}\n")
    );
    assert_eq!(run(&["raw", "events", &f]).1, out, "--json changes nothing");
    let o = d.path().join("e.json");
    let to = ["raw", "events", &f, "--out", o.to_str().unwrap()];
    assert_eq!(run(&to).0, 0);
    assert_eq!(std::fs::read_to_string(&o).unwrap(), out);

    // the mzML mzLab writes carries the document
    let to = d.path().join("out");
    let (code, _, err) = run(&["file", "convert", &f, "--out", to.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let (code, from_mzml, err) = run(&["raw", "events", to.join("x.mzML").to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert!(
        from_mzml.ends_with(&format!("\"n\":2,\"events\":{log}}}\n")),
        "{from_mzml}"
    );
}

#[test]
fn a_file_with_no_log_answers_an_empty_list() {
    let d = tempfile::tempdir().unwrap();
    let (code, out, err) = run(&["raw", "events", &raw(d.path(), &[])]);
    assert_eq!(code, 0, "{err}");
    assert!(out.ends_with("\"n\":0,\"events\":[]}\n"), "{out}");
}

#[test]
fn the_exit_codes_are_pinned() {
    let d = tempfile::tempdir().unwrap();
    let f = raw(d.path(), &TWO);
    let code = |a: &[&str]| run(&[&["raw", "events"], a].concat()).0;
    assert_eq!(code(&[]), 2, "no file");
    assert_eq!(code(&[&f, &f]), 2, "two files");
    assert_eq!(code(&[&f, "--bad"]), 2, "unknown option");
    assert_eq!(code(&["/nonexistent/x.raw"]), 4);
    assert_eq!(code(&[&f, "--sample", "7"]), 5);
    let bad = d.path().join("no").join("dir").join("o.json");
    assert_eq!(code(&[&f, "--out", bad.to_str().unwrap()]), 6);
    let junk = d.path().join("junk.raw");
    std::fs::write(&junk, b"not a raw file at all, only text").unwrap();
    assert_eq!(code(&[junk.to_str().unwrap()]), 4);
}
