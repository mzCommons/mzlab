//! `mzlab-cli search glycopeptides` on the invented run of `tests/data/glycopepsearch`: the lists of compositions, what is refused and with which code.
use crate::execute;

fn data(name: &str) -> String {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/glycopepsearch/"
    );
    format!("{dir}{name}")
}

fn run(args: &[&str]) -> crate::Outcome {
    let (file, fasta) = (data("run.mzML"), data("proteins.fasta"));
    let words = ["search", "glycopeptides", &file, "--fasta", &fasta];
    let words = words.iter().chain(args);
    execute(&words.map(|s| (*s).to_string()).collect::<Vec<_>>())
}

#[test]
fn a_set_a_list_and_the_threads() {
    let one = run(&["--threads", "1"]);
    assert_eq!(one.code, 0, "{}", one.stderr);
    assert_eq!(one.stdout, run(&["--glycans", "human"]).stdout);
    let d = mzlab_core::json::parse(&one.stdout).unwrap();
    assert_eq!(
        d.get("schema").unwrap().str(),
        Some("glycopeptide-search/1")
    );
    let all = d.get("matches").unwrap().arr().len();
    assert!(all > 125, "{all}");
    let list = std::env::temp_dir().join(format!("mzlab_glycans_{}.txt", std::process::id()));
    std::fs::write(&list, "HexNAc(2)Hex(5) % 1216.42\n").unwrap();
    let few = run(&["--glycans", list.to_str().unwrap(), "--set", "q=1"]);
    std::fs::remove_file(&list).unwrap();
    assert_eq!(few.code, 0, "{}", few.stderr);
    let d = mzlab_core::json::parse(&few.stdout).unwrap();
    let glycans = d.get("glycans").unwrap();
    assert_eq!(glycans.get("list").unwrap().str(), Some("given"));
    let found = d.get("matches").unwrap().arr();
    assert!(found.len() > 10);
    let name = |m: &mzlab_core::json::Value| m.get("glycan").unwrap().str() == Some("Hex5HexNAc2");
    assert!(found.iter().all(name));
}

#[test]
fn what_cannot_be_searched_has_its_code() {
    let fasta = data("proteins.fasta");
    for (args, code) in [
        (&["--set", "motif=NXY"][..], 2),
        (&["--set", "of=peptides"][..], 2),
        // a FASTA is not a list of compositions
        (&["--glycans", fasta.as_str()][..], 4),
        (&["--glycans", "/nonexistent/g.txt"][..], 4),
        (&["--set", "length=6-6", "--set", "missed=0"][..], 1),
    ] {
        let o = run(args);
        assert_eq!(o.code, code, "{args:?}: {}", o.stderr);
    }
}
