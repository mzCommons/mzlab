//! `mzlab-cli search peptides` on the invented run of `tests/data/pepsearch`: the bytes of the route, the CSV, what is refused and with which code.
use crate::execute;

fn data(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/pepsearch/");
    format!("{dir}{name}")
}

fn run(args: &[&str]) -> crate::Outcome {
    let words = ["search", "peptides"].iter().chain(args);
    execute(&words.map(|s| (*s).to_string()).collect::<Vec<_>>())
}

#[test]
fn finds_the_peptides_and_does_not_depend_on_the_threads() {
    let (file, fasta) = (data("run.mzML"), data("proteins.fasta"));
    let one = run(&[&file, "--fasta", &fasta, "--threads", "1"]);
    assert_eq!(one.code, 0, "{}", one.stderr);
    assert_eq!(one.stdout, run(&[&file, "--fasta", &fasta]).stdout);
    let d = mzlab_core::json::parse(&one.stdout).unwrap();
    let member = |k: &str| d.get(k).unwrap();
    assert_eq!(member("schema").str(), Some("peptide-search/1"));
    assert_eq!(member("matches").arr().len(), 120);
    let name = member("fasta").get("name").unwrap();
    assert_eq!(name.str(), Some("proteins.fasta"));
    let table = ["--format", "csv", "--set", "table=peptides"];
    let csv = run(&[&[file.as_str(), "--fasta", fasta.as_str()][..], &table].concat());
    let lines = String::from_utf8(csv.stdout).unwrap();
    assert_eq!(lines.lines().count(), 121);
}

#[test]
fn what_cannot_be_searched_has_its_code() {
    let (file, fasta) = (data("run.mzML"), data("proteins.fasta"));
    let (file, fasta) = (file.as_str(), fasta.as_str());
    for (args, code) in [
        (&[][..], 2),
        (&[file][..], 2),
        (&[file, "--fasta", fasta, "--set", "colour=red"], 2),
        (&[file, "--fasta", fasta, "--set", "q=2"], 2),
        (&[file, "--fasta", fasta, "--threads", "0"], 2),
        (
            &[
                file,
                "--fasta",
                fasta,
                "--set",
                "length=100-100",
                "--set",
                "missed=0",
            ],
            1,
        ),
        (&[file, "--fasta", "/nonexistent/p.fasta"], 4),
        (&["/nonexistent/r.mzML", "--fasta", fasta], 4),
    ] {
        let o = run(args);
        assert_eq!(o.code, code, "{args:?}: {}", o.stderr);
    }
}
