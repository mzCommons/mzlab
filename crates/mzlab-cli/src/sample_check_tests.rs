//! `sample check`: the findings of the table alone and of the headers of real files, the exit codes and the document.

use std::path::{Path, PathBuf};

use mzlab_core::json::{parse, Value};

/// The calls of the contract test of missing inputs: a samples file that is not there.
pub(crate) const MISSING: &[&[&str]] = &[&["sample", "check", "/nonexistent/s.json"]];

fn run(args: &[&str]) -> (u8, String) {
    let o = crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap() + &o.stderr)
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_check_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Two invented scans of one polarity (the run is named after the file, so no two files have the same bytes), with the instrument in the header and the range in the filter string.
fn mzml(path: &Path, instrument: &str, positive: bool, range: &str) -> String {
    let (acc, name, sign) = match positive {
        true => ("MS:1000130", "positive scan", '+'),
        false => ("MS:1000129", "negative scan", '-'),
    };
    let array = |acc: &str, what: &str, unit: &str, b64: &str| {
        format!("<binaryDataArray encodedLength=\"{}\"><cvParam cvRef=\"MS\" accession=\"MS:1000523\" name=\"64-bit float\" value=\"\"/><cvParam cvRef=\"MS\" accession=\"MS:1000576\" name=\"no compression\" value=\"\"/><cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{what}\" value=\"\"{unit}/><binary>{b64}</binary></binaryDataArray>", b64.len())
    };
    // one peak: m/z 200, intensity 1000
    let arrays = array("MS:1000514", "m/z array", "", "AAAAAAAAaUA=")
        + &array("MS:1000515", "intensity array", "", "AAAAAABAj0A=");
    let scans: String = (0..2)
        .map(|i| format!("<spectrum index=\"{i}\" id=\"scan={n}\" defaultArrayLength=\"1\"><cvParam cvRef=\"MS\" accession=\"MS:1000511\" name=\"ms level\" value=\"1\"/><cvParam cvRef=\"MS\" accession=\"MS:1000127\" name=\"centroid spectrum\" value=\"\"/><cvParam cvRef=\"MS\" accession=\"{acc}\" name=\"{name}\" value=\"\"/><scanList count=\"1\"><scan><cvParam cvRef=\"MS\" accession=\"MS:1000016\" name=\"scan start time\" value=\"{n}.5\" unitAccession=\"UO:0000031\" unitName=\"minute\"/><cvParam cvRef=\"MS\" accession=\"MS:1000512\" name=\"filter string\" value=\"FTMS {sign} p ESI Full ms [{range}]\"/></scan></scanList><binaryDataArrayList count=\"2\">{arrays}</binaryDataArrayList></spectrum>", n = i + 1))
        .collect();
    let text = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<mzML xmlns=\"http://psi.hupo.org/ms/mzml\" version=\"1.1.0\"><instrumentConfigurationList count=\"1\"><instrumentConfiguration id=\"IC1\"><cvParam cvRef=\"MS\" accession=\"MS:1000031\" name=\"{instrument}\" value=\"\"/></instrumentConfiguration></instrumentConfigurationList><run id=\"{}\" defaultInstrumentConfigurationRef=\"IC1\"><spectrumList count=\"2\">{scans}</spectrumList></run></mzML>", path.file_stem().unwrap().to_string_lossy());
    std::fs::write(path, text).unwrap();
    path.to_string_lossy().into_owned()
}

/// The samples/1 the names propose, every time confirmed.
fn samples(d: &Path, names: &[&str]) -> String {
    let named: Vec<_> = names
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    let mut cs = mzlab_core::samples::propose(&named);
    cs.iter_mut().for_each(|c| c.time_confirmed = true);
    let path = d.join("samples.json");
    std::fs::write(&path, mzlab_core::samples::to_json(&cs)).unwrap();
    path.to_string_lossy().into_owned()
}

fn found(out: &str) -> Vec<(String, Option<f64>)> {
    let v = parse(out.as_bytes()).unwrap();
    let all = v
        .get("check")
        .and_then(|c| c.get("warnings"))
        .unwrap()
        .arr();
    let on_file = all
        .iter()
        .filter(|w| w.get("file").and_then(Value::f64).is_some());
    let code = |w: &Value| w.get("code").and_then(Value::str).unwrap().to_string();
    on_file
        .map(|w| (code(w), w.get("file").and_then(Value::f64)))
        .collect()
}

const NAMES: [&str; 5] = [
    "S_t0.mzML",
    "S_t5.mzML",
    "S_t10.mzML",
    "blank.mzML",
    "S_dark.mzML",
];

#[test]
fn the_headers_of_the_files_are_compared() {
    let d = dir("headers");
    let s = samples(&d, &NAMES);
    let same: Vec<String> = NAMES
        .iter()
        .map(|n| mzml(&d.join(n), "Model A", true, "100.0-800.0"))
        .collect();
    let with = |files: &[String]| {
        let mut a = vec!["sample", "check", s.as_str(), "--json"];
        a.extend(files.iter().map(String::as_str));
        run(&a)
    };
    let (code, out) = with(&same);
    assert_eq!((code, found(&out)), (0, vec![]), "{out}");
    assert!(out.contains("\"instrument\":\"Model A\"") && out.contains("\"status\":\"ok\""));
    // one file of another instrument, one of another range
    mzml(&d.join(NAMES[1]), "Model B", true, "100.0-800.0");
    mzml(&d.join(NAMES[3]), "Model A", true, "50.0-200.0");
    let (code, out) = with(&same);
    let want = [
        ("instrumentMixed".to_string(), Some(1.0)),
        ("rangeMixed".to_string(), Some(3.0)),
    ];
    assert_eq!((code, found(&out)), (1, want.to_vec()), "{out}");
    // the same files in another order: the same findings on the same rows
    let turned: Vec<String> = same.iter().rev().cloned().collect();
    assert_eq!(with(&turned), (code, out));
    // the plain answer names the file and the field
    let (_, text) = run(&["sample", "check", &s, &same[0], &same[1]]);
    assert!(
        text.contains("warning\tinstrumentMixed\tfile=S_t5.mzML\tcolumn=instrument"),
        "{text}"
    );
}

#[test]
fn a_file_without_a_row_is_named_and_not_guessed() {
    let d = dir("unmatched");
    let s = samples(&d, &NAMES);
    let other = mzml(&d.join("other.mzML"), "Model A", false, "100.0-800.0");
    let (code, out) = run(&["sample", "check", &s, &other]);
    assert_eq!(code, 1);
    assert!(out.contains("warning\tunmatched\tfile=other.mzML"), "{out}");
}

#[test]
fn the_table_alone_is_checked_and_a_bad_one_is_exit_3() {
    let d = dir("alone");
    let (code, out) = run(&["sample", "check", &samples(&d, &NAMES)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("ok\n"), "{out}");
    let (code, out) = run(&[
        "sample",
        "check",
        &samples(&d, &["S_t5.mzML", "S_t10.mzML"]),
    ]);
    assert_eq!(code, 1);
    assert!(out.starts_with("blocked\nerror\tnoControls"), "{out}");
    let bad = d.join("bad.json");
    for text in ["{}", "no json", "{\"schema\":\"samples/1\"},\"x\":{"] {
        std::fs::write(&bad, text).unwrap();
        assert_eq!(
            run(&["sample", "check", bad.to_str().unwrap()]).0,
            3,
            "{text}"
        );
    }
    assert_eq!(run(&["sample", "check"]).0, 2);
}
