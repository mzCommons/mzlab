use super::*;

const ITEMS: &str = r#"[
 {"id": "integrate", "name": "Integrate peaks", "label": "Integrate", "kw": "area peak integration", "group": 0},
 {"id": "xic", "name": "XIC", "label": "XIC", "kw": "extracted ion chromatogram", "group": 0},
 {"id": "smooth", "name": "Smoothing", "kw": "filter noise savitzky", "group": 1},
 {"id": "calc", "name": "Calculator", "group": 4}
]"#;

fn cli(args: &[&str]) -> Outcome {
    crate::execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// A folder with the list as an array and as an object.
fn lists() -> (tempfile::TempDir, String, String) {
    let d = tempfile::tempdir().unwrap();
    let (a, o) = (d.path().join("a.json"), d.path().join("o.json"));
    std::fs::write(&a, ITEMS).unwrap();
    std::fs::write(&o, format!("{{\"items\": {ITEMS}}}")).unwrap();
    let s = |p: std::path::PathBuf| p.to_str().unwrap().to_string();
    (d, s(a), s(o))
}

#[test]
fn the_command_answers_the_bytes_of_the_core_route() {
    let (_d, a, o) = lists();
    let texts = [
        "peak",
        "intgr",
        "xci",
        "smothing",
        "peak area",
        "c",
        "zzzz",
        "",
    ];
    for q in texts {
        for (recent, ids) in [("", "[]"), ("calc, xic", r#"["calc","xic"]"#)] {
            let q_json = write(&text(q));
            let body = format!(r#"{{"q":{q_json},"items":{ITEMS},"recent":{ids}}}"#);
            let want = format!("{}\n", mzlab_core::cmdfuzzy::route(&body).unwrap());
            for f in [&a, &o] {
                let r = cli(&["search", "commands", q, "--items", f, "--recent", recent]);
                assert_eq!(r.code, 0, "{q}: {}", r.stderr);
                assert_eq!(String::from_utf8(r.stdout).unwrap(), want, "{q}");
            }
        }
    }
}

#[test]
fn several_words_are_one_text_and_no_hit_is_an_answer() {
    let (_d, a, _) = lists();
    let one = cli(&["search", "commands", "peak area", "--items", &a]);
    let two = cli(&[
        "search", "commands", "peak", "area", "--items", &a, "--json",
    ]);
    assert_eq!(one.stdout, two.stdout);
    let none = cli(&["search", "commands", "zzzz", "--items", &a]);
    assert_eq!(none.code, 0);
    let v = parse(&none.stdout).unwrap();
    assert!(v.get("hits").unwrap().arr().is_empty());
}

#[test]
fn a_wrong_use_is_2_and_a_missing_file_is_4() {
    let (d, a, _) = lists();
    let bad = d.path().join("bad.json");
    std::fs::write(&bad, "{\"items\": 3}").unwrap();
    let bad = bad.to_str().unwrap();
    for args in [
        &["search", "commands", "--items", &a][..],
        &["search", "commands", "xic"],
        &["search", "commands", "xic", "--items"],
        &["search", "commands", "xic", "--items", &a, "--nope"],
        &["search", "commands", "xic", "--items", bad],
    ] {
        let r = cli(args);
        assert_eq!(r.code, 2, "{args:?}: {}", r.stderr);
        let e = parse(&r.stdout).unwrap();
        assert_eq!(e.get("schema").unwrap().str(), Some("error/1"), "{args:?}");
        assert!(!r.stderr.is_empty(), "{args:?}");
    }
    assert_eq!(
        cli(&[
            "search",
            "commands",
            "xic",
            "--items",
            "/nonexistent/c.json"
        ])
        .code,
        4
    );
}

#[test]
fn the_search_box_command_answers_as_before() {
    let r = cli(&["search", "18.0106"]);
    assert_eq!(r.code, 0);
    let v = parse(&r.stdout).unwrap();
    assert_eq!(v.get("schema").unwrap().str(), Some("search/1"));
}
