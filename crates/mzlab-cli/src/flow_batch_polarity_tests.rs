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
    coded(root, out, text, 0)
}

/// The same, with the exit code it must have.
fn coded(root: &Path, out: &str, text: &dyn Fn(usize) -> String, code: u8) -> Value {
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
    assert_eq!(o.code, code);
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
        assert!(doc.get("pairs").is_none() && !d.join(out).join("pairs").exists());
    }
    // the tables of the two groups, paired as `table pair` does
    let word = |v: &Value, k: &str| v.get(k).and_then(Value::str).unwrap().to_string();
    let said = &both.get("pairs").unwrap().arr()[0];
    let sides = [word(said, "positive"), word(said, "negative")];
    assert_eq!(sides, ["g1", "g2"]);
    let read = |p: &str| std::fs::read(d.join("both").join(p)).unwrap();
    let pairs = json::parse(&read(&word(said, "pair"))).unwrap();
    let csv = String::from_utf8(read(&word(said, "csv"))).unwrap();
    assert_eq!(word(&pairs, "csv"), csv);
    // the parent and its products are in both polarities, the background ion is not
    let mass = |p: &Value| p.get("neutral_mass").and_then(Value::f64).unwrap();
    let masses: Vec<f64> = pairs.get("pairs").unwrap().arr().iter().map(mass).collect();
    for m in [240.0568, 256.0517, 198.0098] {
        let near = masses.iter().filter(|x| (**x - m).abs() < 0.001).count();
        assert_eq!(near, 1, "{m} in {masses:?}");
    }
    let gap = |side: &str, name: &str| {
        let t = read(&format!("{side}/run/gap.mzfeat"));
        (format!("{name}/run/gap.mzfeat"), t)
    };
    let (pos, neg) = (gap("g1", "g1"), gap("g2", "g2"));
    let made = mzlab_feat::pair::pair_text(&[], (&pos.0, &pos.1), (&neg.0, &neg.1)).unwrap();
    assert_eq!(made.csv, csv);
}

/// Only the answer of the batch says what went wrong with the pairs: the two groups keep their tables.
#[test]
fn pairs_that_cannot_be_written_leave_the_groups_complete() {
    let d = dir("nopairs");
    std::fs::create_dir_all(d.join("out")).unwrap();
    std::fs::write(d.join("out/pairs"), "a file in the place of the folder").unwrap();
    let doc = coded(&d, "out", &|k| switching(k, usize::MAX), 1);
    let state = |g: &Value| g.get("state").and_then(Value::str).unwrap().to_string();
    let states: Vec<String> = groups(&doc).iter().map(state).collect();
    assert_eq!(states, ["complete", "complete"]);
    let said = &doc.get("pairs").unwrap().arr()[0];
    let key = said.get("error_key").and_then(Value::str);
    assert_eq!(key, Some("err.cli.out"));
    assert!(matches!(said.get("csv"), Some(Value::Null)));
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

#[test]
fn cancellation_before_and_between_pairs_preserves_completed_work() {
    let root = dir("stop_pairs");
    let mut inputs = Vec::new();
    for (i, lc) in ["a", "b"].iter().enumerate() {
        let name = format!("sample_{lc}.mzML");
        let p = root.join(&name);
        let text = switching(i, usize::MAX);
        std::fs::write(&p, &text).unwrap();
        let mut f = facts(&name, text.as_bytes());
        f.lc = lc.to_string();
        f.resolution = "hr".into();
        f.polarity = vec![1, -1];
        f.mixed = true;
        inputs.push((p, f));
    }
    for (tag, trigger, done) in [
        ("before", "g2/run/prov.json", 0),
        ("between", "pairs/g1_g2.pair.json", 1),
    ] {
        let out = root.join(tag);
        let mut a = args(&out, &["--max-runtime", "1s"]);
        let marker = out.join(trigger);
        a.start = 0.;
        a.clock = std::sync::Arc::new(move || if marker.exists() { 2. } else { 0. });
        let stale = out.join(if done == 0 {
            "pairs/g1_g2.csv"
        } else {
            "pairs/g3_g4.csv"
        });
        std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
        std::fs::write(&stale, "previous").unwrap();
        let stopped = run_with(a, inputs.clone(), vec![]);
        assert_eq!(stopped.code, 9);
        let doc = json::parse(&std::fs::read(out.join("batch.json")).unwrap()).unwrap();
        assert_eq!(
            groups(&doc)[2].get("state").unwrap().str(),
            Some(if done == 0 { "stopped" } else { "complete" })
        );
        let pairs = doc.get("pairs").unwrap().arr();
        let skipped = &pairs[done];
        assert!(skipped.get("csv").unwrap().is_null());
        assert!(skipped.get("pair").unwrap().is_null());
        assert_eq!(
            skipped.get("error_key").unwrap().str(),
            Some("err.flow.cancelled")
        );
        assert_eq!(std::fs::read_to_string(&stale).unwrap(), "previous");
        if done == 1 {
            assert!(out
                .join(pairs[0].get("csv").unwrap().str().unwrap())
                .exists());
        }
        assert_eq!(run_with(args(&out, &[]), inputs.clone(), vec![]).code, 0);
        assert!(out.join("pairs/g3_g4.pair.json").exists());
        assert_ne!(std::fs::read_to_string(&stale).unwrap(), "previous");
    }
    std::fs::remove_dir_all(root).unwrap();
}
