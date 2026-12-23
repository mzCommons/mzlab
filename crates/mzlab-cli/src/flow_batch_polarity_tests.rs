//! Files that switch polarity (invented bentazone series): `flow batch` plans one group for each polarity, and each group gives the tables of the files that
//! hold only its scans. A few stray scans of the other polarity do not make a group.

use super::*;
use crate::flow_bentazone_tests::{mzml as one, FORMULA, NAMES};

/// The spectra of one file as `mzml` writes them.
fn spectra(text: &str) -> Vec<&str> {
    let body = &text[text.find("<spectrum ").unwrap()..text.find("</spectrumList>").unwrap()];
    body.split_inclusive("</spectrum>").collect()
}

/// The spectra of one polarity of a file. The even files lack the last negative survey scan and the odd ones the last positive one, so in the files
/// that switch the prevalent polarity is not the same.
fn part(text: &str, file: usize, polarity: i8) -> Vec<&str> {
    let mut all = spectra(text);
    if file.is_multiple_of(2) == (polarity < 0) {
        let level1 = |s: &&str| s.contains("name=\"ms level\" value=\"1\"");
        all.truncate(all.iter().rposition(level1).unwrap());
    }
    all
}

/// The head of `text` with the spectra `all`.
fn file_of(text: &str, all: &[&str]) -> String {
    let head = &text[..text.find("<spectrumList").unwrap()];
    let mut x = format!("{head}<spectrumList count=\"{}\">", all.len());
    for (i, s) in all.iter().enumerate() {
        let rest = &s[s.find(" defaultArrayLength").unwrap()..];
        x += &format!("<spectrum index=\"{i}\" id=\"scan={}\"{rest}", i + 1);
    }
    x + "</spectrumList></run></mzML>"
}

/// The positive file with a scan of the negative one after each of its own, for the first `n`.
fn switching(file: usize, n: usize) -> String {
    let (pos, neg) = (one(file, 1, true), one(file, -1, true));
    let (a, b) = (part(&pos, file, 1), part(&neg, file, -1));
    let mut all = Vec::new();
    for i in 0..a.len().max(b.len()) {
        all.extend(a.get(i));
        all.extend(b.get(i).filter(|_| i < n));
    }
    file_of(&pos, &all)
}

/// The file with only the scans of one polarity.
fn alone(file: usize, polarity: i8) -> String {
    let text = one(file, polarity, true);
    file_of(&text, &part(&text, file, polarity))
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
        let doc = run(&d, out, &|k| alone(k, pol));
        assert_eq!(groups(&doc).len(), 1);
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
    let doc = run(&d, "pos", &|k| alone(k, 1));
    assert_eq!(groups(&doc).len(), 1);
    assert_eq!(tables(&d, "stray/g1"), tables(&d, "pos/g1"));
}
