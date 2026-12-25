use super::*;
use crate::json;

/// Folders with invented names and the members that make each run: `tests/test_folder_identity.py` checks the page on the same list.
fn cases() -> Vec<(String, Vec<String>, Vec<String>)> {
    let at = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/folder_identity/members.json"
    );
    let v = json::parse(&std::fs::read(at).unwrap()).unwrap();
    let list = |c: &Value, k: &str| -> Vec<String> {
        let own = c.get(k).unwrap().arr().iter();
        let folder = c.get("folder").and_then(Value::str).unwrap();
        own.map(|n| format!("{folder}/{}", n.str().unwrap()))
            .collect()
    };
    let name = |c: &Value| c.get("folder").and_then(Value::str).unwrap().to_string();
    v.arr()
        .iter()
        .map(|c| (name(c), list(c, "listed"), list(c, "run")))
        .collect()
}

fn print(name: &str) -> Fingerprint {
    let sha256 = hex(&Sha256::digest(name.as_bytes()));
    Fingerprint {
        name: name.into(),
        dim: 1,
        probe: sha256[..40].into(),
        sha1: String::new(),
        sha256,
    }
}

fn prints(names: &[String]) -> Vec<Fingerprint> {
    names.iter().map(|n| print(n)).collect()
}

/// The identity up to 1.2: every member as it came.
fn as_it_came(m: &[Fingerprint], sample: u32) -> String {
    let all = m.iter().map(|m| (m.sha256.as_str(), m.probe.as_str()));
    digest(all, sample).0
}

#[test]
fn a_folder_has_one_identity_in_any_order_and_with_its_other_files() {
    for (folder, listed, run) in cases() {
        let names: Vec<&str> = listed.iter().map(String::as_str).collect();
        let kept: Vec<&str> = members_of(&names).iter().map(|&i| names[i]).collect();
        assert_eq!(kept, run, "{folder}");
        // the page gives the run alone, in the order of the disk
        let one = set_print(&prints(&listed), 1);
        let mut back = run.clone();
        back.reverse();
        assert_eq!(set_print(&prints(&back), 1), one, "{folder}");
        assert_eq!(set_print(&prints(&run), 1), one, "{folder}");
        if let [file] = &run[..] {
            assert_eq!(one.0, print(file).sha256, "{folder}: the file itself");
            continue;
        }
        // the order the app has always given keeps the identity of 1.2
        assert_eq!(as_it_came(&prints(&run), 1), one.0, "{folder}");
        assert_ne!(set_print(&prints(&run), 2), one, "{folder}: another sample");
    }
}

#[test]
fn files_that_are_in_no_folder_count_as_they_come() {
    let pair = prints(&["b.wiff".into(), "b.wiff.scan".into()]);
    assert_eq!(set_print(&pair, 3).0, as_it_came(&pair, 3));
    let turned = prints(&["b.wiff.scan".into(), "b.wiff".into()]);
    assert_ne!(set_print(&turned, 3), set_print(&pair, 3));
    // a folder with none of the files of a run is what it holds
    let odd = prints(&["x.d/a.txt".into(), "x.d/b.txt".into()]);
    assert_eq!(set_print(&odd, 1).0, as_it_came(&odd, 1));
}

fn source(m: &[Fingerprint], sha256: &str) -> Value {
    let rows: Vec<String> = m
        .iter()
        .map(|m| format!(r#"{{"name":"{}","sha256":"{}"}}"#, m.name, m.sha256))
        .collect();
    let text = format!(
        r#"{{"sha256":"{sha256}","members":[{}],"sample":{{"id":1}}}}"#,
        rows.join(",")
    );
    json::parse(text.as_bytes()).unwrap()
}

#[test]
fn a_saved_work_knows_its_file_by_the_new_and_by_the_old_identity() {
    let (_, _, run) = cases().remove(0);
    let mut turned = run.clone();
    turned.reverse();
    let m = prints(&turned);
    let (now, before) = (set_print(&m, 1).0, as_it_came(&m, 1));
    assert_ne!(now, before);
    // an index made now opens a work saved before; an index made before opens a work saved in the app
    assert!(is_same(&source(&m, &now), &before));
    assert!(is_same(&source(&m, &before), &now));
    assert!(is_same(&source(&m, &now), &now));
    // a run of one file, saved with the whole folder by an earlier CLI or app
    let (_, listed, _) = cases().pop().unwrap();
    let m = prints(&listed);
    assert!(is_same(
        &source(&m, &set_print(&m, 1).0),
        &as_it_came(&m, 1)
    ));
    // another file, and a work that says nothing
    let mut other = m.clone();
    other[0].sha256 = print("other").sha256;
    assert!(!is_same(&source(&other, &set_print(&other, 1).0), &before));
    assert!(!is_same(&source(&m, &now), ""));
    let lone = json::parse(br#"{"sha256":"ab"}"#).unwrap();
    assert!(is_same(&lone, "ab") && !is_same(&lone, "cd"));
}
