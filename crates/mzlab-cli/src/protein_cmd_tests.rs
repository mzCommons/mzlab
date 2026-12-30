//! `mzlab-cli quant proteins` on the invented run of `tests/data/pepsearch`, read twice: the answer, the CSV, the two exports, what is refused.
use crate::execute;

fn data(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/data/pepsearch/");
    format!("{dir}{name}")
}

fn run(args: &[&str]) -> crate::Outcome {
    let words = ["quant", "proteins"].iter().chain(args);
    execute(&words.map(|s| (*s).to_string()).collect::<Vec<_>>())
}

#[test]
fn finds_the_groups_and_writes_the_exports() {
    let (file, fasta) = (data("run.mzML"), data("proteins.fasta"));
    let dir = std::env::temp_dir().join(format!("mzlab-proteins-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |n: &str| dir.join(n).to_string_lossy().into_owned();
    let (mzid, mztab) = (path("a.mzid"), path("a.mztab"));
    let ask = [file.as_str(), "--fasta", &fasta, "--set", "protq=0.1"];
    let extra = ["--threads", "1", "--mzid", &mzid, "--mztab", &mztab];
    let one = run(&[&ask[..], &extra].concat());
    assert_eq!(one.code, 0, "{}", one.stderr);
    assert_eq!(one.stdout, run(&ask).stdout);
    let d = mzlab_core::json::parse(&one.stdout).unwrap();
    let list = |k: &str| d.get(k).unwrap().arr();
    assert_eq!(d.get("schema").unwrap().str(), Some("protein-quant/1"));
    assert_eq!(list("proteins").len(), 16);
    let name = list("runs")[0].get("name").unwrap().str().unwrap();
    assert_eq!(name, "run.mzML");
    let text = |p: &str| std::fs::read_to_string(p).unwrap();
    assert_eq!(text(&mzid).matches("<ProteinAmbiguityGroup ").count(), 16);
    assert_eq!(text(&mztab).matches("\nPRT\t").count(), 16);
    for (table, rows) in [("proteins", 16), ("ions", list("ions").len())] {
        let table = format!("table={table}");
        let csv = run(&[&ask[..], &["--format", "csv", "--set", &table]].concat());
        assert_eq!(
            String::from_utf8(csv.stdout).unwrap().lines().count(),
            rows + 1
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_cannot_be_measured_has_its_code() {
    let (file, fasta) = (data("run.mzML"), data("proteins.fasta"));
    let (file, fasta) = (file.as_str(), fasta.as_str());
    for (args, code) in [
        (&["--fasta", fasta][..], 2),
        (&[file], 2),
        (&[file, "--fasta", fasta, "--set", "decoys=1"], 2),
        (&[file, "--fasta", fasta, "--set", "protq=2"], 2),
        (&[file, "--fasta", fasta, "--set", "table=ions"], 2),
        (&[file, "--fasta", fasta, "--threads", "0"], 2),
        (&[file, "--fasta", fasta, "--mzid", file], 2),
        (&[file, "--fasta", "/nonexistent/p.fasta"], 4),
        (&["/nonexistent/r.mzML", "--fasta", fasta], 4),
    ] {
        let o = run(args);
        assert_eq!(o.code, code, "{args:?}: {}", o.stderr);
    }
}

/// The run has no reporters: the search is made with the masses of the label, and only what is asked is refused.
#[test]
fn a_label_and_its_tables_are_read() {
    let (file, fasta) = (data("run.mzML"), data("proteins.fasta"));
    let dir = std::env::temp_dir().join(format!("mzlab-labels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let table = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    };
    let design = table("d.csv", "channel,sample\nlight,a\nK8+R10,b\n");
    let odd = table("odd.csv", "sample\na\n");
    let base = [file.as_str(), "--fasta", &fasta, "--set", "protq=0.1"];
    let silac = ["--label", "silac:K8+R10"];
    let one = run(&[&base[..], &silac, &["--design", &design]].concat());
    assert_eq!(one.code, 0, "{}", one.stderr);
    let d = mzlab_core::json::parse(&one.stdout).unwrap();
    let samples = d.get("samples").unwrap().arr();
    assert_eq!(samples[1].get("name").unwrap().str(), Some("b"));
    for (args, code) in [
        (&["--label", "tmt7"][..], 2),
        (&["--design", &design], 2),
        (&["--label", "silac:K8+R10", "--design", &odd], 4),
        (&["--label", "tmt6", "--impurities", &odd], 4),
        (&["--label", "tmt6", "--design", "/nonexistent/d.csv"], 4),
    ] {
        let o = run(&[&base[..], args].concat());
        assert_eq!(o.code, code, "{args:?}: {}", o.stderr);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
