//! `--lists FILE`: the names a library gives are looked up in the regulatory lists by InChIKey; the table and the names stay the same. The lists are the invented
//! ones of `tests/data/normative_screen`.

use std::path::Path;

use mzlab_core::flow::auto::{compile, Facts, Library, Options};
use mzlab_core::json::{self, Value};

use super::suspects::examples;
use super::{csv, dir};

/// `--lists` alone and with a library: which plan looks the names up, what it reads and what the group says.
#[test]
fn the_names_of_a_library_are_looked_up_in_the_lists() {
    let named = |n: &str| Library {
        name: n.into(),
        ..Library::default()
    };
    let plan = |acq: &str, libraries: &[&str], lists: &[&str]| {
        let opts = Options {
            libraries: libraries.iter().map(|n| named(n)).collect(),
            lists: lists.iter().map(|n| named(n)).collect(),
            ..Options::default()
        };
        let file = Facts {
            name: "a.mzML".into(),
            acquisition: acq.into(),
            resolution: "hr".into(),
            polarity: vec![1],
            samples: 1,
            windows_ok: true,
            ..Facts::default()
        };
        let mut a = compile(&[file], &opts, &crate::flow::steps()).unwrap();
        let g = a.groups.remove(0);
        assert!(g.problems.is_empty(), "{:?}", g.problems);
        let said = g.notes.iter().any(|n| n.contains("lists are not used"));
        let ins = |id: &str| {
            let s = g.plan.steps.iter().find(|s| s.id == id);
            s.map(|s| format!("{:?}", s.ins)).unwrap_or_default()
        };
        (ins("reg"), ins("ann"), said)
    };
    for acq in ["dda", "dia"] {
        let (reg, ann, said) = plan(acq, &["l.msp"], &["normative.mzsus", "mine.mzsus"]);
        assert!(reg.contains("normative.mzsus") && reg.contains("mine.mzsus"));
        assert!(
            reg.contains("\"gap\"") && reg.contains("samples.json"),
            "{reg}"
        );
        assert!(ann.contains("\"reg\"") && !ann.contains("\"lvl\"") && !said);
        let (reg, ann, said) = plan(acq, &["l.msp"], &["normative.mzsus"]);
        assert!(!reg.contains("imported_lists") && ann.contains("\"reg\"") && !said);
        let (reg, ann, said) = plan(acq, &["l.msp"], &[]);
        assert!(reg.is_empty() && ann.contains("\"lvl\"") && !said);
        let (reg, _, said) = plan(acq, &[], &["normative.mzsus"]);
        assert!(reg.is_empty() && said);
    }
}

/// The MS2 spectra of the examples as a library: the first has the key of a listed compound.
fn own_library(root: &Path) -> String {
    let idx = root.join("idx");
    std::fs::create_dir_all(&idx).unwrap();
    for n in ["HRMS-0min", "HRMS-10min"] {
        let from = root.join(format!("plain/g1/run/idx-{n}.mzidx"));
        std::fs::copy(from, idx.join(format!("{n}.mzidx"))).unwrap();
    }
    let table = root.join("plain/g1/run/gap.mzfeat").display().to_string();
    let args = ["table", "spectra", &table, "--index"].map(String::from);
    let args: Vec<String> = args
        .into_iter()
        .chain([idx.display().to_string()])
        .collect();
    let mgf = String::from_utf8(crate::execute(&args).stdout).unwrap();
    let head = "BEGIN IONS\nNAME=Alpha\nINCHIKEY=QUILLICACIDXAA-UHFFFAOYSA-N\n";
    let first = mgf.find("BEGIN IONS\n").unwrap();
    mgf[first..].replacen("BEGIN IONS\n", head, 1)
}

#[test]
fn a_batch_names_the_lists_of_a_compound() {
    let root = dir("lists");
    assert_eq!(examples(&root, "plain", &[]).0, 0);
    let (lib, pack) = (root.join("own.mgf"), root.join("normative.mzsus"));
    std::fs::write(&lib, own_library(&root)).unwrap();
    let made = root.join("pack");
    let lists = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/normative_screen");
    crate::normative::pack::pack(&lists, &made).unwrap();
    std::fs::rename(made.join("normative.mzsus"), &pack).unwrap();
    let lib = ["--lib", lib.to_str().unwrap()];
    assert_eq!(examples(&root, "lib", &lib).0, 0);
    let all = [lib[0], lib[1], "--lists", pack.to_str().unwrap()];
    assert_eq!(examples(&root, "out", &all).0, 0);
    // the table and the names stay the same, the lists come after them
    assert_eq!(csv(&root, "out"), csv(&root, "lib"));
    let read = |f: &str| std::fs::read(root.join(f)).unwrap();
    assert_eq!(read("out/g1/run/lvl.json"), read("lib/g1/run/lvl.json"));
    assert!(!root.join("lib/g1/run/reg.json").exists());
    let doc = json::parse(&read("out/g1/run/reg.json")).unwrap();
    let listed = |r: &&Value| !r.get("regulatory").unwrap().arr().is_empty();
    let rows: Vec<&Value> = doc
        .get("rows")
        .unwrap()
        .arr()
        .iter()
        .filter(listed)
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("name").and_then(Value::str), Some("Alpha"));
    // the row a list names says where it was seen; the other rows do not
    let with = |r: &&Value| r.get("presence").is_some();
    assert!(with(&rows[0]) && doc.get("rows").unwrap().arr().iter().filter(with).count() == 1);
    let table = String::from_utf8(read("out/g1/run/ann.csv")).unwrap();
    let row = table.lines().find(|l| l.contains(",Alpha,")).unwrap();
    assert!(row.contains(",T_LIST_A|T_LIST_C,"), "{row}");
    let _ = std::fs::remove_dir_all(&root);
}
