//! `table long`: the bytes of the engine, tabs on request, the table of a package by name, the exit codes. The document has invented values.

use mzlab_ops::flowpkg::long;

use crate::execute;

const DOC: &str = r#"{"schema":"attrib/1","files":[{"file":"a.mzML","file_uid":"f1"}],
"rows":[{"id":1,"row_uid":"r1","level":"L2","name":"+sum","alternatives":[],"mz":200.5,"rt":3.25,"adduct":null}],
"measures":[{"id":1,"cells":[{"state":"targeted","area":0,"height":0,"apex":3.2,"width":0.1,"snr":null}]}],
"review":[],"decisions":{"schema":"attrib-decisions/1","decisions":[]},"keys":{"schema":"attrib-keys/1","rows":[{"id":1,"row_uid":"r1"}]}}"#;

fn run(args: &[&str]) -> (u8, Vec<u8>) {
    let all = ["table", "long"].iter().chain(args);
    let o = execute(&all.map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, o.stdout)
}

#[test]
fn the_command_writes_the_bytes_of_the_engine() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_long_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (doc, out) = (dir.join("a.json"), dir.join("a.tsv"));
    std::fs::write(&doc, DOC).unwrap();
    let (doc, out) = (doc.to_str().unwrap(), out.to_str().unwrap());
    for kind in long::KINDS {
        let want = long::write(DOC.as_bytes(), kind, false).unwrap();
        assert_eq!(run(&[doc, "--kind", kind]), (0, want.into_bytes()));
    }
    let made = run(&[doc, "--kind", "areas", "--tsv", "--out", out]);
    assert_eq!(made, (0, Vec::new()));
    let tabs = std::fs::read_to_string(out).unwrap();
    assert_eq!(tabs, long::write(DOC.as_bytes(), "areas", true).unwrap());
    assert!(tabs.contains("\t'+sum\t0\n"), "{tabs}");

    assert_eq!(run(&[doc, "--kind", "peaks"]).0, 3);
    assert_eq!(run(&[doc]).0, 2);
    assert_eq!(run(&["/no/a.json", "--kind", "areas"]).0, 4);
}

#[test]
fn a_file_that_is_not_an_attribution_is_named_with_the_way_to_make_one() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("areas.csv");
    std::fs::write(&f, "id,mz\n1,200.5\n").unwrap();
    let args = ["table", "long", f.to_str().unwrap(), "--kind", "areas"];
    let o = execute(&args.map(String::from));
    assert_eq!(o.code, 3);
    assert!(o.stderr.contains("areas.csv is not"), "{}", o.stderr);
    assert!(
        o.stderr.contains("hint: make it with `table attrib"),
        "{}",
        o.stderr
    );
}
