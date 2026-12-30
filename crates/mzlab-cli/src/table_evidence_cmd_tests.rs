//! `table evidence` on the invented table of `table products`: the bytes are those of the engine function the site and the app call, the documents are joined
//! by id with a link to the file, the shortlist gives back a row with `--keep`, and the exit codes hold.

use mzlab_core::json::{parse, Value};
use mzlab_ops::run::table::core;

use super::super::table_products_cmd::tests::dir;
use crate::execute;

const HITS: &str = r#"{"format":"candidates/1","hits":[{"query":"2","name":"Alpha","formula":"C10H12N2O3","score":0.9,"shared":6}]}"#;

fn run(args: &[&str]) -> (u8, String, String) {
    let all = ["table", "evidence"].iter().chain(args);
    let all: Vec<String> = all.map(|s| s.to_string()).collect();
    let o = execute(&all);
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn at<'a>(v: &'a Value, path: &[&str]) -> &'a Value {
    path.iter().fold(v, |v, k| match k.parse::<usize>() {
        Ok(i) => &v.arr()[i],
        Err(_) => v.get(k).unwrap(),
    })
}

#[test]
fn the_record_is_the_one_of_the_engine_and_links_to_the_file() {
    let d = dir("evidence");
    let file = |n: &str| d.join(n).display().to_string();
    std::fs::write(d.join("hits.json"), HITS).unwrap();
    let (table, samples, hits) = (file("t.mzfeat"), file("samples.json"), file("hits.json"));
    let base = [
        &table,
        "--samples",
        &samples,
        "--candidates",
        &hits,
        "--json",
    ];
    let (code, out, err) = run(&[&base[..], &["--rows", "2,1"]].concat());
    assert_eq!((code, err.as_str()), (0, ""));
    let mut bytes = std::fs::read(&table).unwrap();
    let size = bytes.len() as u64;
    let asked = format!(r#"{{"ids":[2,1],"candidates":[{{"name":"hits.json","doc":{HITS}}}]}}"#);
    let text = std::fs::read_to_string(&samples).unwrap();
    let made = core::row_evidence_json(&mut bytes, size, &text, &asked).unwrap();
    assert_eq!(out, made + "\n");
    let v = parse(out.as_bytes()).unwrap();
    assert_eq!(
        at(&v, &["rows", "0", "library", "link"]).str(),
        Some("hits.json#/hits/0")
    );
    assert!(at(&v, &["rows", "0", "library", "mass_error_ppm"]).is_null());
    assert!(at(&v, &["rows", "1", "library"]).is_null());

    let (code, out, _) = run(&[&base[..], &["--shortlist", "--keep", "2"]].concat());
    let v = parse(out.as_bytes()).unwrap();
    assert_eq!((code, at(&v, &["shortlist", "kept"]).arr().len()), (0, 2));

    let (code, out, err) = run(&[&file("plain.mzfeat"), "--rows", "1"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.starts_with("note.table.evidence.samples:"), "{err}");
    let v = parse(out.as_bytes()).unwrap();
    assert!(at(&v, &["rows", "0", "product"]).is_null());
}

#[test]
fn bad_requests_have_their_exit_codes() {
    let d = dir("evidence_bad");
    let table = d.join("t.mzfeat").display().to_string();
    let other = d.join("samples.json").display().to_string();
    let code = |a: &[&str]| run(&[&[table.as_str()], a].concat()).0;
    assert_eq!(code(&[]), 2);
    assert_eq!(code(&["--rows", "x"]), 2);
    assert_eq!(code(&["--rows", "1", "--keep", "1"]), 2);
    assert_eq!(code(&["--rows", "99"]), 3);
    assert_eq!(code(&["--rows", "1", "--candidates", &other]), 3);
    assert_eq!(code(&["--rows", "1", "--formulas", "/no/such.json"]), 4);
}
