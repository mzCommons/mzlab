//! `file fetch` on an invented archive: what is asked, what is written, the exit codes.
use std::cell::RefCell;
use std::io::{Cursor, Read};

use super::*;

const RECORD: &str = r#"{"id":7,"metadata":{"title":"Invented","license":{"id":"cc-zero"},"access_right":"open"},"files":[
 {"key":"a.mzML","size":5,"checksum":"md5:5d41402abc4b2a76b9719d911017c592"},{"key":"s.wiff","size":2},{"key":"s.wiff.scan","size":3},{"key":"notes.pdf","size":4}]}"#;

/// Answers by the end of the address; every address asked is kept.
struct Fake(Vec<(&'static str, &'static str)>, RefCell<Vec<String>>);

impl Net for Fake {
    fn get(&self, url: &str) -> Result<Box<dyn Read>> {
        self.1.borrow_mut().push(url.into());
        match self.0.iter().find(|(k, _)| url.ends_with(k)) {
            Some((_, b)) => Ok(Box::new(Cursor::new(b.as_bytes()))),
            None => Err(Error::new("err.publink.missing").with("host", "zenodo.org")),
        }
    }
    fn from(&self, _: &str, _: u64) -> Result<Box<dyn Read>> {
        panic!("no archive here")
    }
    fn size(&self, _: &str) -> Result<Option<u64>> {
        panic!("no archive here")
    }
}

#[path = "fetch_zip_tests.rs"]
mod inside;

fn fake() -> Fake {
    Fake(
        vec![
            ("records/7", RECORD),
            ("a.mzML/content", "hello"),
            ("s.wiff/content", "ab"),
            ("s.wiff.scan/content", "abc"),
            ("notes.pdf/content", "pdf"),
        ],
        RefCell::default(),
    )
}

fn go(net: &Fake, a: &[&str]) -> (u8, String) {
    let o = run_with(a.iter().map(|s| s.to_string()).collect(), net);
    (o.code, String::from_utf8(o.stdout).unwrap())
}

fn dir(tag: &str) -> (PathBuf, String) {
    let d = std::env::temp_dir().join(format!("mzlab-fetch-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let s = d.to_str().unwrap().to_string();
    (d, s)
}

#[test]
fn a_dry_run_asks_only_for_the_list() {
    let net = fake();
    let (code, doc) = go(&net, &["zenodo:7", "--dry-run", "--json"]);
    assert_eq!(code, 0, "{doc}");
    assert!(
        doc.starts_with(r#"{"schema":"public-files/1","archive":"Zenodo","id":"7","#)
            && doc.contains(r#""saved":false"#),
        "{doc}"
    );
    assert_eq!(*net.1.borrow(), ["https://zenodo.org/api/records/7"]);
}

#[test]
fn a_named_file_is_written_whole_with_its_companion() {
    let ((d, out), net) = (dir("named"), fake());
    let (code, doc) = go(
        &net,
        &[
            "https://zenodo.org/records/7",
            "--file",
            "s.wiff",
            "--out",
            &out,
            "--json",
        ],
    );
    assert_eq!(code, 0, "{doc}");
    assert!(
        doc.contains(r#""saved":true"#) && !doc.contains("a.mzML"),
        "{doc}"
    );
    assert_eq!(std::fs::read(d.join("s.wiff.scan")).unwrap(), b"abc");
    // there already: nothing is written without --force
    assert_eq!(
        go(&net, &["zenodo:7", "--file", "s.wiff", "--out", &out]).0,
        6
    );
    assert_eq!(
        go(
            &net,
            &["zenodo:7", "--file", "s.wiff", "--out", &out, "--force"]
        )
        .0,
        0
    );
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_file_of_the_link_and_all_the_known_ones() {
    let ((d, out), net) = (dir("all"), fake());
    assert_eq!(
        go(&net, &["mzspec:ZENODO-7:a.mzML:scan:3", "--out", &out]).0,
        0
    );
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
    assert_eq!(
        go(&net, &["zenodo:7", "--out", &out]).0,
        2,
        "several files and none named"
    );
    assert_eq!(
        go(&net, &["zenodo:7", "--all", "--out", &out, "--force"]).0,
        0
    );
    assert_eq!(
        std::fs::read_dir(&d).unwrap().count(),
        3,
        "notes.pdf is not a file mzLab opens"
    );
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_damaged_file_is_not_kept() {
    let ((d, out), net) = (dir("damaged"), fake());
    assert_eq!(
        go(&net, &["zenodo:7", "--file", "notes.pdf", "--out", &out]).0,
        6
    );
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn each_failure_has_its_exit_code() {
    let net = fake();
    for (a, code) in [
        (vec!["zenodo:7"], 2),
        (vec!["--dry-run"], 2),
        (vec!["aspirin", "--dry-run"], 2),
        (vec!["https://example.org/a.mzML", "--dry-run"], 2),
        (vec!["zenodo:8", "--dry-run"], 4),
        (vec!["zenodo:7", "--file", "b.mzML", "--dry-run"], 5),
    ] {
        assert_eq!(go(&net, &a).0, code, "{a:?}");
    }
}

#[test]
fn the_app_keeps_the_files_and_asks_none_twice() {
    let ((d, _), net) = (dir("app"), fake());
    let r = list(&net, "zenodo:7").unwrap();
    let runs = r.pick(&["a.mzML".into(), "s.wiff".into()]).unwrap();
    let get = || {
        let mut got = 0;
        let v = net::save_in(&net, &r, &runs, &d, &AtomicBool::new(false), &mut |n| {
            got += n
        });
        (v.unwrap(), got)
    };
    let want = ["a.mzML", "s.wiff", "s.wiff.scan"].map(|n| d.join(n));
    assert_eq!(get(), (want.to_vec(), 10));
    let asked = net.1.borrow().len();
    assert_eq!(get(), (want.to_vec(), 10));
    assert_eq!(net.1.borrow().len(), asked);
    // a file cut short is asked again
    std::fs::write(d.join("a.mzML"), "he").unwrap();
    get();
    assert_eq!(std::fs::read(d.join("a.mzML")).unwrap(), b"hello");
    let stopped = net::save_in(
        &net,
        &r,
        &r.pick(&["notes.pdf".into()]).unwrap(),
        &d,
        &AtomicBool::new(true),
        &mut |_| (),
    );
    assert!(stopped
        .unwrap_err()
        .to_json()
        .contains("err.publink.cancelled"));
    assert!(!d.join("notes.pdf").exists());
    let _ = std::fs::remove_dir_all(&d);
}
