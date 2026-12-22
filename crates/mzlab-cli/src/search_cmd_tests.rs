use super::*;

fn out(args: &[&str]) -> Outcome {
    run(args.iter().map(|s| s.to_string()).collect())
}

#[test]
fn the_command_answers_the_bytes_of_the_core_route() {
    for q in [
        "18",
        "63.0441",
        "C6H12O6",
        "C6H12O6+Na",
        "m/z 305.2",
        "rt 1.5",
        "feature 2",
        "phthalate",
        "geosmin M+H",
    ] {
        let args: Vec<String> = [q, "--set", "scans=1", "--set", "rt=0,30"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let (req, _) = request(args.clone()).unwrap().unwrap();
        let o = run(args);
        assert_eq!(o.code, 0, "{q}");
        let want = format!("{}\n", mzlab_core::search_box::route(&req).unwrap());
        assert_eq!(String::from_utf8(o.stdout).unwrap(), want, "{q}");
    }
}

#[test]
fn the_lists_are_built_in_and_nothing_is_asked_back() {
    let o = out(&["phthalate", "--set", "scans=1"]);
    let v = parse(&o.stdout).unwrap();
    assert!(v.get("needs").unwrap().arr().is_empty());
    assert_eq!(
        v.get("groups").unwrap().arr()[0].get("id").unwrap().str(),
        Some("xicname")
    );
    // the m/z of the first ion of the built-in lists, with four decimals
    let (contam, _) = lists();
    let mz = format!("{:.4}", contam.arr()[0].get("mz").unwrap().f64().unwrap());
    let v = parse(&out(&[&mz, "--set", "res=hr"]).stdout).unwrap();
    assert!(v
        .get("groups")
        .unwrap()
        .arr()
        .iter()
        .any(|g| g.get("id").unwrap().str() == Some("compat")));
}

#[test]
fn a_compound_that_only_the_catalogue_has_is_found() {
    let o = out(&["geosmin", "--set", "scans=1"]);
    let v = parse(&o.stdout).unwrap();
    let g = &v.get("groups").unwrap().arr()[0];
    let row = &g.get("rows").unwrap().arr()[0];
    let values = row.get("values").unwrap();
    assert_eq!(g.get("id").unwrap().str(), Some("xicname"));
    assert_eq!(values.get("name").unwrap().str(), Some("geosmin"));
    assert_eq!(values.get("formula").unwrap().str(), Some("C12H22O"));
}

#[test]
fn a_table_file_and_the_set_windows() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("t.json");
    std::fs::write(&p, r#"{"features":[{"id":"7","mz":412.25,"rt":1.5}]}"#).unwrap();
    let o = out(&[
        "412.2501",
        "--set",
        "res=hr",
        "--table",
        p.to_str().unwrap(),
        "--set",
        "tol_ppm=1",
    ]);
    let v = parse(&o.stdout).unwrap();
    assert_eq!(
        v.get("params").unwrap().get("tol_ppm").unwrap().f64(),
        Some(1.0)
    );
    assert!(v
        .get("groups")
        .unwrap()
        .arr()
        .iter()
        .any(|g| g.get("id").unwrap().str() == Some("table")));
}

#[test]
fn exit_codes() {
    assert_eq!(out(&[]).code, 2, "no TEXT");
    assert_eq!(out(&["  "]).code, 2, "an empty TEXT");
    assert_eq!(out(&["18", "--set", "tol_ppm=-1"]).code, 2);
    assert_eq!(out(&["18", "--set", "pol=x"]).code, 2);
    assert_eq!(out(&["18", "--table", "/no/such/file.json"]).code, 4);
    assert_eq!(out(&["--help"]).code, 0);
}

#[test]
fn a_spectrum_file_adds_the_row_of_its_peak() {
    let f = std::env::temp_dir().join(format!("mzlab-spec-{}.json", std::process::id()));
    std::fs::write(&f, r#"{"mz":[100.0,305.1229,400.0],"y":[5,100,2]}"#).unwrap();
    let p = f.to_str().unwrap();
    let o = out(&["m/z 305.1234", "--spectrum", p, "--set", "res=hr"]);
    assert_eq!(o.code, 0);
    let s = String::from_utf8(o.stdout).unwrap();
    assert!(s.contains("\"inspec\"") && s.contains("305.1229"), "{s}");
    std::fs::write(&f, r#"{"mz":[1]}"#).unwrap();
    assert_ne!(out(&["305.1", "--spectrum", p]).code, 0);
    std::fs::remove_file(&f).ok();
}

#[test]
fn named_files_answer_a_scan_jump_and_a_piece_of_a_name() {
    let o = out(&[
        "scan 5 in b02",
        "--set",
        "scans=1",
        "--file",
        "A01.mzML",
        "--file",
        "B02.mzML",
    ]);
    let s = String::from_utf8(o.stdout).unwrap();
    assert!(s.contains("go_scan") && s.contains("\"k\":1"), "{s}");
    let o = out(&["a01", "--file", "A01.mzML", "--file", "B02.mzML"]);
    assert!(String::from_utf8(o.stdout).unwrap().contains("file_pick"));
}
