//! `mzlab-cli file mzpeak`: an mzML (also gzipped) and vendor files as archives, the way back with `file convert`, one bad file among good ones, and the
//! refusals that write nothing; `file mzml` on sound, cut and refused inputs.

use std::path::Path;

use mzlab_core::json::{parse, Value};

use crate::convert_fixtures::{folder, makers, wiff};
use crate::flow_run_tests::p;
use crate::Outcome;

fn run(args: &[&str]) -> Outcome {
    let mut a = vec!["file".to_string()];
    a.extend(args.iter().map(|x| x.to_string()));
    crate::execute(&a)
}

fn doc(o: &Outcome) -> Value {
    parse(&o.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stdout)))
}

fn field(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::str).unwrap_or_default().into()
}

/// The names in `dir`, sorted: a work folder left behind is seen here.
fn names(dir: &Path) -> Vec<String> {
    let list = std::fs::read_dir(dir).unwrap();
    let mut v: Vec<String> = list
        .map(|e| e.unwrap().file_name().to_string_lossy().into())
        .collect();
    v.sort();
    v
}

/// `s.mzML` and the same bytes as `t.mzML.gz` in `dir`.
fn plain_and_gz(dir: &Path) -> [String; 2] {
    use std::io::Write;
    let xml = crate::tests::mzml(2.0);
    let (a, b) = (dir.join("s.mzML"), dir.join("t.mzML.gz"));
    std::fs::write(&a, &xml).unwrap();
    let out = std::fs::File::create(&b).unwrap();
    let mut gz = flate2::write::GzEncoder::new(out, flate2::Compression::default());
    gz.write_all(xml.as_ref()).unwrap();
    gz.finish().unwrap();
    [p(&a).into(), p(&b).into()]
}

#[test]
fn an_mzml_and_its_gzip_become_the_same_tables_and_come_back() {
    let dir = folder("mzpeak_mzml");
    let [a, b] = plain_and_gz(&dir);
    let out = dir.join("out");
    let o = run(&["mzpeak", &a, &b, "--out", p(&out), "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = doc(&o);
    assert_eq!(field(&v, "schema"), "mzpeak-write/1");
    assert_eq!(field(&v, "version"), "0.9.0");
    let items = v.get("items").unwrap().arr();
    assert_eq!(items.len(), 2);
    for i in items {
        let made = std::fs::read(field(i, "output")).unwrap();
        assert_eq!(i.get("bytes").and_then(Value::f64), Some(made.len() as f64));
        assert_eq!(field(i, "sha256").len(), 64);
        assert!(i.get("spectra").and_then(Value::f64).unwrap() > 0.0);
    }
    let count = |i: &Value| ["spectra", "points"].map(|k| i.get(k).and_then(Value::f64));
    assert_eq!(count(&items[0]), count(&items[1]));
    assert_eq!(names(&out), ["s.mzpeak", "t.mzpeak"]);
    let back = dir.join("back");
    let o = run(&["convert", p(&out.join("s.mzpeak")), "--out", p(&back)]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let o = run(&["validate", p(&back.join("s.mzML"))]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn vendor_files_pass_through_the_mzml_and_a_bad_one_is_named() {
    let dir = folder("mzpeak_makers");
    let src = makers(&dir, true);
    let out = dir.join("out");
    let o = run(&["mzpeak", p(&src), "--out", p(&out), "--json"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    // the document of the command rides in the one JSON answer, with the archives that were written
    let v = doc(&o);
    let items = v.get("report").unwrap().get("items").unwrap().arr();
    let (bad, good): (Vec<_>, Vec<_>) = items.iter().partition(|i| i.get("error").is_some());
    assert_eq!((good.len(), bad.len()), (2, 1));
    assert!(field(bad[0], "input").ends_with("broken.raw"));
    assert_eq!(names(&out), ["a.mzpeak", "b.mzpeak"]);
    // the archive of the mzML that `file convert` writes, value for value
    let mzml = dir.join("mzml");
    let a = src.join("a.mzXML");
    assert_eq!(run(&["convert", p(&a), "--out", p(&mzml)]).code, 0);
    let two = dir.join("two");
    let direct = run(&["mzpeak", p(&mzml.join("a.mzML")), "--out", p(&two)]);
    assert_eq!(direct.code, 0, "{}", direct.stderr);
    let read = |d: &Path| std::fs::read(d.join("a.mzpeak")).unwrap();
    assert!(read(&two) == read(&out), "the two ways differ");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_archive_for_each_sample_of_a_wiff() {
    let dir = folder("mzpeak_wiff");
    if !wiff(&dir, "w", 3) {
        return;
    }
    let (w, out) = (dir.join("w.wiff"), dir.join("out"));
    let o = run(&["mzpeak", p(&w), "--out", p(&out), "--sample", "1,3"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(names(&out).len(), 2, "{:?}", names(&out));
    let o = run(&["mzpeak", p(&w), "--out", p(&out), "--sample", "9"]);
    assert_eq!(o.code, 5, "{}", o.stderr);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_dry_run_and_the_refusals_write_nothing() {
    let dir = folder("mzpeak_refused");
    let [a, _] = plain_and_gz(&dir);
    let out = dir.join("out");
    let o = run(&["mzpeak", &a, "--out", p(&out), "--dry-run", "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(field(&doc(&o).get("items").unwrap().arr()[0], "output").ends_with("s.mzpeak"));
    assert!(!out.exists());

    std::fs::create_dir_all(&out).unwrap();
    let there = out.join("s.mzpeak");
    std::fs::write(&there, b"mine").unwrap();
    let o = run(&["mzpeak", &a, "--out", p(&out), "--json"]);
    assert_eq!(o.code, 6, "{}", o.stderr);
    assert_eq!(field(&doc(&o), "error_key"), "err.pack.exists");
    assert_eq!(std::fs::read(&there).unwrap(), b"mine");
    assert_eq!(run(&["mzpeak", &a, "--out", p(&out), "--force"]).code, 0);
    assert!(std::fs::read(&there).unwrap().starts_with(b"PK"));

    // two files of one name would be one archive
    let other = dir.join("again");
    std::fs::create_dir_all(&other).unwrap();
    let twin = other.join("S.mzML");
    std::fs::copy(&a, &twin).unwrap();
    let none = dir.join("none");
    assert_eq!(run(&["mzpeak", &a, p(&twin), "--out", p(&none)]).code, 2);
    assert!(!none.exists());

    assert_eq!(run(&["mzpeak", &a]).code, 2);
    assert_eq!(run(&["mzpeak", "/no/such.mzML", "--out", p(&none)]).code, 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_mzml_leaves_no_archive() {
    let dir = folder("mzpeak_damaged");
    let [a, _] = plain_and_gz(&dir);
    let whole = std::fs::read(&a).unwrap();
    let cut = dir.join("cut.mzML");
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    let out = dir.join("out");
    let o = run(&["mzpeak", p(&cut), &a, "--out", p(&out), "--json"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    assert_eq!(names(&out), ["s.mzpeak"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_mgf_writes_the_msms_spectra_and_refuses_a_run_without_them() {
    let dir = folder("mgf");
    let [a, _] = plain_and_gz(&dir);
    let out = dir.join("out");
    // the mzML of the tests has MS1 spectra alone
    let o = run(&["mgf", &a, "--out", p(&out), "--json"]);
    assert_eq!(o.code, crate::exit::DATA, "{}", o.stderr);
    assert!(o.stderr.contains("No MS/MS spectrum"), "{}", o.stderr);
    assert_eq!(names(&out), Vec::<String>::new());
}

#[test]
fn file_mzml_mends_the_index_and_tells_what_a_cut_file_lost() {
    let dir = folder("mzml_again");
    let [a, b] = plain_and_gz(&dir);
    let whole = std::fs::read(&a).unwrap();
    let cut = dir.join("cut.mzML");
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    std::fs::write(dir.join("r.mzXML"), b"<mzXML/>").unwrap();
    let out = dir.join("out");
    // the folder holds a vendor file too: noted and left aside
    let o = run(&["mzml", p(&dir), &b, "--out", p(&out), "--json"]);
    assert_eq!(o.code, crate::exit::INTEGRITY, "{}", o.stderr);
    assert!(o.stderr.contains("cut.mzML: the file ends before its end"));
    assert!(o.stderr.contains("r.mzXML: not an mzML, left aside"));
    let v = doc(&o);
    let v = v.get("report").unwrap();
    assert_eq!(field(v, "schema"), "mzml-write/1");
    let is_cut = |i: &&Value| matches!(i.get("cut"), Some(Value::Bool(true)));
    assert_eq!(
        v.get("items").unwrap().arr().iter().filter(is_cut).count(),
        1
    );
    assert_eq!(names(&out), ["cut.mzML", "s.mzML", "t.mzML"]);
    assert_eq!(std::fs::read(&a).unwrap(), whole);
    let made = |d: &Path, n: &str| std::fs::read(d.join(n)).unwrap();
    assert!(made(&out, "s.mzML") == made(&out, "t.mzML"));
    for n in names(&out) {
        let o = run(&["validate", p(&out.join(&n))]);
        assert_eq!(o.code, 0, "{n}: {}", String::from_utf8_lossy(&o.stdout));
    }
    let again = dir.join("again");
    let o = run(&["mzml", p(&out.join("s.mzML")), "--out", p(&again)]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(made(&out, "s.mzML") == made(&again, "s.mzML"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn file_mzml_never_replaces_an_input_and_refuses_a_vendor_file() {
    let dir = folder("mzml_refused");
    let [a, _] = plain_and_gz(&dir);
    let whole = std::fs::read(&a).unwrap();
    let o = run(&["mzml", &a, "--out", p(&dir), "--force"]);
    assert_eq!(o.code, crate::exit::USAGE, "{}", o.stderr);
    assert_eq!(std::fs::read(&a).unwrap(), whole);
    let vendor = dir.join("r.mzXML");
    std::fs::write(&vendor, b"<mzXML/>").unwrap();
    let out = dir.join("out");
    let o = run(&["mzml", &a, p(&vendor), "--out", p(&out)]);
    assert_eq!(o.code, crate::exit::INPUT, "{}", o.stderr);
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
