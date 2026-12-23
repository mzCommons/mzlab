//! Files that switch polarity (invented bentazone series): `flow batch` plans one group for each polarity, and each group gives the tables of the files that
//! hold only its scans. A few stray scans of the other polarity do not make a group.

use super::*;
use crate::flow_bentazone_tests::{mzml as one, FORMULA, NAMES};

/// The spectra of one file as `mzml` writes them.
fn spectra(text: &str) -> Vec<&str> {
    let body = &text[text.find("<spectrum ").unwrap()..text.find("</spectrumList>").unwrap()];
    body.split_inclusive("</spectrum>").collect()
}

/// The positive file with a scan of the negative one after each of its own, for the first `n`.
fn switching(file: usize, n: usize) -> String {
    let (pos, neg) = (one(file, 1, true), one(file, -1, true));
    let (a, b) = (spectra(&pos), spectra(&neg));
    let mut all = Vec::new();
    for (i, s) in a.iter().enumerate() {
        all.push(*s);
        all.extend(b.get(i).filter(|_| i < n));
    }
    let head = &pos[..pos.find("<spectrumList").unwrap()];
    let mut x = format!("{head}<spectrumList count=\"{}\">", all.len());
    for (i, s) in all.iter().enumerate() {
        let rest = &s[s.find(" defaultArrayLength").unwrap()..];
        x += &format!("<spectrum index=\"{i}\" id=\"scan={}\"{rest}", i + 1);
    }
    x + "</spectrumList></run></mzML>"
}

/// The command on the series that `text` writes.
fn run(root: &Path, out: &str, text: &dyn Fn(usize) -> String) -> Value {
    let data = root.join(format!("in_{out}"));
    std::fs::create_dir_all(&data).unwrap();
    let mut args = Vec::new();
    for (k, n) in NAMES.iter().enumerate() {
        let p = data.join(format!("{n}.mzML"));
        std::fs::write(&p, text(k)).unwrap();
        args.push(p.display().to_string());
    }
    let to = root.join(out).display().to_string();
    args.extend(["--tp", FORMULA, "--out", &to].map(String::from));
    let o = super::super::run(args);
    assert_eq!(o.code, 0);
    json::parse(&std::fs::read(root.join(out).join("batch.json")).unwrap()).unwrap()
}

fn groups(doc: &Value) -> &[Value] {
    doc.get("groups").unwrap().arr()
}

/// The tables of a run: the features, the groups of ions, the products and their areas.
fn tables(root: &Path, run: &str) -> Vec<String> {
    let files = ["csv.csv", "grp.json", "tpf.json", "tpg.json", "tpq.csv"];
    let read = |f: &&str| std::fs::read_to_string(root.join(run).join("run").join(f)).unwrap();
    files.iter().map(read).collect()
}

#[test]
fn files_of_both_polarities_give_the_tables_of_the_files_of_one() {
    let d = dir("both");
    let both = run(&d, "both", &|k| switching(k, usize::MAX));
    assert_eq!(groups(&both).len(), 2);
    for (g, sign) in groups(&both).iter().zip(["positive", "negative"]) {
        let notes = g.get("notes").unwrap().arr();
        let said = format!("this group reads the {sign} ones");
        assert!(notes.iter().any(|n| n.str().unwrap().ends_with(&said)));
        assert_eq!(g.get("files").unwrap().arr().len(), NAMES.len());
    }
    for (g, out, pol) in [("both/g1", "pos", 1), ("both/g2", "neg", -1)] {
        let alone = run(&d, out, &|k| one(k, pol, true));
        assert_eq!(groups(&alone).len(), 1);
        let (a, b) = (tables(&d, g), tables(&d, &format!("{out}/g1")));
        assert!(a[0].lines().count() > 3);
        assert_eq!(a, b, "{out}");
    }
}

#[test]
fn a_few_scans_of_the_other_polarity_are_not_a_group() {
    let d = dir("stray");
    let doc = run(&d, "stray", &|k| switching(k, 10));
    assert_eq!(groups(&doc).len(), 1);
    let alone = run(&d, "pos", &|k| one(k, 1, true));
    assert_eq!(groups(&alone).len(), 1);
    assert_eq!(tables(&d, "stray/g1"), tables(&d, "pos/g1"));
}
