//! `peak table --auto` never answers "no peaks" for a file it cannot read (#7217): a text renamed, an mzML cut inside its traces and an mzML with nothing
//! in it are named on stderr and in `partial`, with a non-zero exit; a whole file without peaks stays exit 0. Invented files.

use std::path::{Path, PathBuf};

use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, Options};

use crate::exit::{INPUT, INTEGRITY, OK};
use crate::{execute, Outcome};

/// An mzML with two transitions of 300 points from 0 min, the intensity of point `i` being `y(i)`.
fn mrm(numpress: bool, y: impl Fn(usize) -> f64) -> Vec<u8> {
    let options = Options {
        numpress,
        ..Default::default()
    };
    let mut w = MzmlWriter::with_options(Vec::new(), &Header::default(), options).unwrap();
    w.open_chromatograms(2).unwrap();
    for index in 0..2usize {
        let q3 = 100.1 + index as f64;
        w.chromatogram(&Chromatogram {
            index,
            id: format!("SRM SIC Q1=300.1 Q3={q3} sample=1"),
            kind: ChromKind::Srm,
            q1: Some(300.1),
            q3: Some(q3),
            unit: String::new(),
            time: (0..300).map(|i| 0.01 * i as f64).collect(),
            intensity: (0..300).map(&y).collect(),
        })
        .unwrap();
    }
    w.close_chromatograms().unwrap();
    w.finish().unwrap()
}

/// A peak at 1.5 min.
fn peak(i: usize) -> f64 {
    1e4 * (-0.5 * ((i as f64 - 150.0) / 6.0).powi(2)).exp()
}

/// `good` (a peak in both traces), `bad` (a text), `cut` (the start of `good`), `flat` (no signal) and `none` (an mzML with an empty run).
fn folder() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let good = mrm(false, peak);
    let none = br#"<?xml version="1.0"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="r"></run></mzML>"#;
    let cut = good[..good.len() / 3].to_vec();
    for (name, bytes) in [
        ("good", good),
        ("bad", b"a note about an mzML, not an mzML\n".to_vec()),
        ("cut", cut),
        ("flat", mrm(false, |_| 0.0)),
        ("none", none.to_vec()),
    ] {
        std::fs::write(d.path().join(format!("{name}.mzML")), bytes).unwrap();
    }
    d
}

fn auto(d: &Path, names: &[&str], more: &[&str]) -> Outcome {
    let mut a = vec!["peak".to_string(), "table".to_string()];
    a.extend(
        names
            .iter()
            .map(|n| d.join(format!("{n}.mzML")).display().to_string()),
    );
    a.push("--auto".into());
    a.extend(more.iter().map(|s| s.to_string()));
    execute(&a)
}

fn doc(o: &Outcome) -> Value {
    parse(&o.stdout).unwrap()
}

/// (file, name, cause, channels) of the `partial` list.
fn partial(v: &Value) -> Vec<(f64, String, String, f64)> {
    let list = v.get("partial").map_or(&[][..], Value::arr);
    let num = |p: &Value, k: &str| p.get(k).and_then(Value::f64).unwrap();
    let word = |p: &Value, k: &str| p.get(k).and_then(Value::str).unwrap().to_string();
    list.iter()
        .map(|p| {
            (
                num(p, "file"),
                word(p, "name"),
                word(p, "cause"),
                num(p, "channels"),
            )
        })
        .collect()
}

#[test]
fn a_file_that_is_no_mzml_is_an_error_and_not_a_sample_without_peaks() {
    let d = folder();
    let o = auto(d.path(), &["bad"], &["--json"]);
    assert_eq!(o.code, INPUT, "{}", o.stderr);
    assert!(o.stderr.contains("bad.mzML"), "{}", o.stderr);
    let key = doc(&o)
        .get("error_key")
        .and_then(Value::str)
        .map(String::from);
    assert_eq!(key.as_deref(), Some("err.file.notMzml"));
    // the same refusal as `file info`, also for a text that names the format
    let info = execute(&[
        "file".into(),
        "info".into(),
        d.path().join("bad.mzML").display().to_string(),
    ]);
    assert_eq!(info.code, INPUT, "{}", info.stderr);
}

#[test]
fn a_cut_file_says_what_file_info_says() {
    let d = folder();
    let o = auto(d.path(), &["cut"], &[]);
    assert_eq!(o.code, INTEGRITY, "{}", o.stderr);
    let p = partial(&doc(&o));
    assert_eq!(p.len(), 1);
    assert_eq!(
        (p[0].1.as_str(), p[0].2.as_str()),
        ("cut.mzML", "warn.file.damaged")
    );
    let path = d.path().join("cut.mzML").display().to_string();
    let info = execute(&["file".into(), "info".into(), path]);
    assert_eq!(info.code, INTEGRITY);
    let cause = doc(&info).get("files").unwrap().arr()[0]
        .get("samples")
        .unwrap()
        .arr()[0]
        .get("partial")
        .and_then(|p| p.get("cause"))
        .and_then(Value::str)
        .map(String::from);
    assert_eq!(cause.as_deref(), Some(p[0].2.as_str()));
}

#[test]
fn a_whole_file_without_peaks_is_an_answer() {
    let d = folder();
    let o = auto(d.path(), &["flat"], &[]);
    assert_eq!((o.code, o.stderr.as_str()), (OK, ""));
    let v = doc(&o);
    assert_eq!(v.get("log").unwrap().arr().len(), 2);
    assert!(v.get("partial").is_none());
    let o = auto(d.path(), &["flat"], &["--with-table"]);
    assert_eq!(o.code, OK, "{}", o.stderr);
    let v = doc(&o);
    let t = v.get("table").unwrap();
    assert!(t.get("rows").unwrap().arr().is_empty());
    let columns = t.get("columns").unwrap().arr();
    assert!(columns.iter().any(|c| c.str() == Some("state")));
}

#[test]
fn a_file_with_nothing_in_it_is_named() {
    let d = folder();
    let o = auto(d.path(), &["none"], &["--with-table"]);
    assert_eq!(o.code, INTEGRITY, "{}", o.stderr);
    assert!(
        o.stderr.contains("none.mzML") && o.stderr.contains("warn.file.noChannel"),
        "{}",
        o.stderr
    );
    let none = (
        0.0,
        "none.mzML".to_string(),
        "warn.file.noChannel".to_string(),
        0.0,
    );
    assert_eq!(partial(&doc(&o)), [none]);
}

#[test]
fn the_good_files_of_a_batch_are_in_the_answer_and_the_others_are_named() {
    let d = folder();
    let o = auto(d.path(), &["bad", "good", "cut", "flat", "none"], &[]);
    assert_eq!(o.code, INTEGRITY, "{}", o.stderr);
    let v = doc(&o);
    let named: Vec<(f64, String)> = partial(&v)
        .into_iter()
        .map(|(file, _, cause, _)| (file, cause))
        .collect();
    let want = [
        (0.0, "err.file.notMzml"),
        (2.0, "warn.file.damaged"),
        (4.0, "warn.file.noChannel"),
    ];
    assert_eq!(named, want.map(|(f, c)| (f, c.to_string())));
    // (the line of the cut file goes straight to the stderr of the process, as in `file info`)
    for n in ["bad.mzML", "none.mzML"] {
        assert!(o.stderr.contains(n), "{n}: {}", o.stderr);
    }
    // the peaks of `good` keep the place of the file and the numbers it has alone
    let alone = doc(&auto(d.path(), &["good"], &[]));
    let of = |v: &Value, file: f64| -> Vec<(f64, f64)> {
        let at = |w: &Value, k: &str| w.get(k).and_then(Value::f64).unwrap();
        let list = v.get("windows").unwrap().arr().iter();
        list.filter(|w| at(w, "file") == file)
            .map(|w| (at(w, "a"), at(w, "b")))
            .collect()
    };
    assert!(of(&alone, 0.0).len() >= 2);
    assert_eq!(of(&v, 1.0), of(&alone, 0.0));
    // when no file can be read there is no answer to give
    let o = auto(d.path(), &["bad", "bad"], &[]);
    assert_eq!(o.code, INPUT, "{}", o.stderr);
}

#[test]
fn windows_given_by_place_stop_at_a_file_that_cannot_be_read() {
    let d = folder();
    let w = d.path().join("w.json");
    std::fs::write(&w, r#"[{"file":0,"tr":0,"a":1.3,"b":1.7}]"#).unwrap();
    let ask = |second: &str| {
        let p = |n: &str| d.path().join(n).display().to_string();
        let words = ["peak", "table"].map(String::from);
        let rest = [p("good.mzML"), p(second), "--windows".into(), p("w.json")];
        execute(&[&words[..], &rest[..]].concat())
    };
    let o = ask("bad.mzML");
    assert_eq!(o.code, INPUT, "{}", o.stderr);
    let o = ask("cut.mzML");
    assert_eq!(o.code, INTEGRITY, "{}", o.stderr);
    assert_eq!(String::from_utf8(o.stdout).unwrap().lines().count(), 2);
}

#[test]
fn compressed_traces_give_the_peaks_of_the_plain_ones() {
    let d = tempfile::tempdir().unwrap();
    let path = |n: &str| -> PathBuf { d.path().join(format!("{n}.mzML")) };
    std::fs::write(path("plain"), mrm(false, peak)).unwrap();
    std::fs::write(path("packed"), mrm(true, peak)).unwrap();
    let count = |n: &str| {
        let o = auto(d.path(), &[n], &[]);
        assert_eq!(o.code, OK, "{}", o.stderr);
        doc(&o).get("windows").unwrap().arr().len()
    };
    assert_eq!((count("plain"), count("packed")), (2, 2));
}
