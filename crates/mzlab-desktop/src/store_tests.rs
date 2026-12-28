//! Tests of the store of the app for native samples that share files, and of the reset «Files» (`clear_files`).

use super::*;

#[test]
fn removing_one_sample_keeps_the_files_of_its_siblings() {
    let d = tempfile::tempdir().unwrap();
    let mut s = Store::default();
    s.set_dir(d.path().join("data"));
    let own = s.own_dir().unwrap();
    let (wiff, scan) = (own.join("x.wiff"), own.join("x.wiff.scan"));
    std::fs::write(&wiff, b"w").unwrap();
    std::fs::write(&scan, b"s").unwrap();
    let nat = |c: usize| Nat {
        ds: "d".into(),
        c,
        id: 0,
        shape: Default::default(),
        members: vec![
            ("x.wiff".into(), wiff.clone()),
            ("x.wiff.scan".into(), scan.clone()),
        ],
    };
    s.put_nat("x#1", nat(0), None).unwrap();
    s.put_nat("x#2", nat(1), None).unwrap();
    s.remove("x#1").unwrap();
    assert!(
        wiff.exists() && scan.exists(),
        "the sibling still uses the members"
    );
    assert_eq!(s.list().unwrap().len(), 1, "the sibling survives");
    s.remove("x#2").unwrap();
    assert!(
        !wiff.exists() && !scan.exists(),
        "the last sample takes the files with it"
    );
}

#[test]
fn the_reset_files_keeps_the_drawing_and_forgets_the_files() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("a.mzML");
    std::fs::write(&f, b"<mzML/>").unwrap();
    let mut s = Store::default();
    s.set_dir(d.path().join("data"));
    s.put("a.mzML", f.clone(), None).unwrap();
    s.kv_set(
        "notebook",
        r#"{"ket":"K","session":["a.mzML"],"ui":{},"note":"n"}"#,
    )
    .unwrap();
    s.kv_set("cartella.puntata", "x").unwrap();
    s.kv_set("schema", "3").unwrap();
    s.clear_files(
        &["cartella.puntata"],
        &["session", "ui", "sampleCols", "sampleEx"],
    )
    .unwrap();
    let mut t = Store::default();
    t.set_dir(d.path().join("data"));
    assert!(t.list().unwrap().is_empty(), "no file in the list");
    let nb: Value = serde_json::from_str(&t.kv_get("notebook").unwrap()).unwrap();
    assert_eq!(
        (nb["ket"].as_str(), nb["note"].as_str()),
        (Some("K"), Some("n")),
        "{nb}"
    );
    assert!(
        nb.get("session").is_none() && nb.get("ui").is_none() && nb["_t"].as_u64().unwrap() > 0,
        "{nb}"
    );
    assert_eq!(
        (t.kv_get("cartella.puntata"), t.kv_get("schema").as_deref()),
        (None, Some("3"))
    );
    assert!(f.exists(), "the file of the student is never touched");
}

#[test]
fn files_sent_together_are_listed_in_the_order_the_page_gave_them() {
    let d = tempfile::tempdir().unwrap();
    let mut s = Store::default();
    s.set_dir(d.path().join("data"));
    let put = |s: &mut Store, name: &str, turn: Option<u64>| {
        let f = d.path().join(name);
        std::fs::write(&f, b"<mzML/>").unwrap();
        s.put(name, f, turn).unwrap();
    };
    put(&mut s, "first.mzML", None);
    put(&mut s, "c.mzML", Some(1003));
    put(&mut s, "a.mzML", Some(1001));
    put(&mut s, "b.mzML", Some(1002));
    put(&mut s, "last.mzML", None);
    let order = |s: &mut Store| {
        let mut v = s.list().unwrap();
        v.sort_by_key(|(_, e, _)| e.seq);
        v.into_iter().map(|(n, _, _)| n).collect::<Vec<_>>()
    };
    let want = ["first.mzML", "a.mzML", "b.mzML", "c.mzML", "last.mzML"];
    assert_eq!(order(&mut s), want);
    let mut t = Store::default();
    t.set_dir(d.path().join("data"));
    assert_eq!(order(&mut t), want, "the order survives a restart");
}
