use crate::execute;
use mzlab_core::json::{parse, Value};

fn call(args: &[&str]) -> crate::Outcome {
    execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// A file of synthetic content, its path.
fn temp(name: &str, text: &str) -> String {
    let path = std::env::temp_dir().join(format!("mzlab-cli-{}-{name}", std::process::id()));
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().into_owned()
}

/// Every field of `samples/1` a table holds: roles, times, a missing value of each kind, typed columns with units, a label, a provenance record.
const DOC: &str = r#"{"schema":"samples/1","columns":[{"kind":"category","name":"Gas","values":["N2","O2"]},{"kind":"date","name":"Made"},{"kind":"number","name":"Loading","unit":"g/L"},{"kind":"number","name":"pH"},{"kind":"text","name":"Cation"}],"samples":[
{"file":"a_t000.mzML","sha256":"aa11","sub_sample":"","kind":"t0","blank_kind":null,"time":0,"time_unit":"min","time_min":0,"time_confirmed":true,"series":"S","replicate":1,"concentration":0,"concentration_unit":"mg/L","injection_order":1,"istd":false,"note":"=first, \"quoted\"","compound":"","sample_id":"A","polarity":1,"matrix":"TW","batch":"b1","acquired":"2026-03-04T10:00","group":"g","reinjection":false,"extra":{"Gas":"N2","Made":"2026-03-04","Loading":0,"pH":7.25,"Cation":"NA"}},
{"file":"b_t010.mzML","sha256":"bb22","sub_sample":"","kind":"std","blank_kind":null,"time":2,"time_unit":"h","time_min":120,"time_confirmed":false,"series":"S","replicate":2,"concentration":null,"concentration_unit":null,"injection_order":2,"istd":true,"note":"","compound":"caffeine","sample_id":"","polarity":-1,"matrix":"","batch":"","acquired":null,"group":"","reinjection":true,"extra":{"Cation":" a ","Gas":"O2"},"missing":{"Loading":"n.d.","concentration":"NA","pH":"missing"},"provenance":{"kind":"lab.csv row 3","pH":"lab.csv row 3"}},
{"file":"c.mzML","sha256":"","sub_sample":"","kind":"blank","blank_kind":"wash","time":null,"time_unit":"min","time_min":null,"time_confirmed":false,"series":"","replicate":1,"concentration":null,"concentration_unit":null,"injection_order":3,"istd":false,"note":"","compound":"","sample_id":"","polarity":null,"matrix":"","batch":"","acquired":null,"group":"","reinjection":false,"extra":{},"missing":{"time":"NA"}}]}"#;

fn canonical(doc: &str) -> String {
    mzlab_core::samples::route_all("canonical", doc).unwrap()
}

#[test]
fn an_exported_table_goes_back_into_its_files_without_a_change() {
    let doc = canonical(DOC);
    let samples = temp("export-doc.json", &doc);
    for format in [&["--csv"][..], &[]] {
        let mut args = vec!["sample", "export", &samples];
        args.extend(format);
        let out = call(&args);
        assert_eq!(out.code, 0, "{}", out.stderr);
        let table = String::from_utf8(out.stdout).unwrap();
        assert!(table.starts_with("# mzlab-columns: ["), "{table}");
        let file = temp("export-table.tsv", &table);
        let back = call(&["sample", "import", &file, "--samples", &samples, "--json"]);
        assert_eq!(back.code, 0, "{}\n{table}", back.stderr);
        // the only lines are how each row found its file
        assert!(
            back.stderr.lines().all(|l| l.contains("match:sha256")),
            "{}",
            back.stderr
        );
        let v = parse(&back.stdout).unwrap();
        let mut o = mzlab_core::json::Out::default();
        mzlab_core::json::write_value(&mut o, v.get("samples").unwrap());
        assert_eq!(canonical(&o.0), doc, "{table}");
    }
}

#[test]
fn an_exported_table_rebuilds_the_values_on_files_that_hold_nothing() {
    let doc = canonical(DOC);
    let samples = temp("export-full.json", &doc);
    let table = temp(
        "export-full.tsv",
        &String::from_utf8(call(&["sample", "export", &samples]).stdout).unwrap(),
    );
    // the same files with no metadata at all
    let bare = canonical(
        r#"{"schema":"samples/1","columns":[],"samples":[
{"file":"a_t000.mzML","sha256":"aa11","kind":"sample","time_unit":"min","time_confirmed":false,"series":"","replicate":1,"injection_order":0,"istd":false,"note":"","compound":""},
{"file":"b_t010.mzML","sha256":"bb22","kind":"sample","time_unit":"min","time_confirmed":false,"series":"","replicate":1,"injection_order":0,"istd":false,"note":"","compound":""},
{"file":"c.mzML","sha256":"","kind":"sample","time_unit":"min","time_confirmed":false,"series":"","replicate":1,"injection_order":0,"istd":false,"note":"","compound":""}]}"#,
    );
    let bare = temp("export-bare.json", &bare);
    let out = call(&["sample", "import", &table, "--samples", &bare]);
    let got = canonical(std::str::from_utf8(&out.stdout).unwrap());
    let (got, want) = (
        parse(got.as_bytes()).unwrap(),
        parse(doc.as_bytes()).unwrap(),
    );
    let rows = |v: &Value| v.get("samples").unwrap().arr().to_vec();
    assert_eq!(got.get("columns"), want.get("columns"));
    for (g, w) in rows(&got).iter().zip(rows(&want)) {
        for key in [
            "kind",
            "blank_kind",
            "time",
            "time_unit",
            "time_confirmed",
            "series",
            "replicate",
            "concentration",
            "concentration_unit",
            "injection_order",
            "istd",
            "note",
            "compound",
            "sample_id",
            "polarity",
            "matrix",
            "batch",
            "acquired",
            "group",
            "reinjection",
            "extra",
            "missing",
        ] {
            assert_eq!(g.get(key), w.get(key), "{key}");
        }
        // a record the table carries comes back as it was; a value without one now says it came from this table
        match w.get("provenance") {
            Some(record) => assert_eq!(g.get("provenance"), Some(record)),
            None => assert!(g.get("provenance").is_some()),
        }
    }
}

#[test]
fn out_is_the_table_itself_also_with_json() {
    let samples = temp("export-out.json", &canonical(DOC));
    for format in [&["--csv"][..], &[]] {
        let mut args = vec!["sample", "export", &samples];
        args.extend(format);
        let table = call(&args).stdout;
        let file = temp("export-out.tsv", "");
        std::fs::remove_file(&file).unwrap();
        args.extend(["--json", "--out", &file]);
        assert_eq!(call(&args).code, 0);
        assert_eq!(std::fs::read(&file).unwrap(), table);
    }
}

#[test]
fn a_literal_apostrophe_survives_the_table() {
    let table_of = |note: &str, format: &[&str]| {
        let doc = canonical(&DOC.replace(r#"=first, \"quoted\""#, note));
        let samples = temp("export-note.json", &doc);
        let mut args = vec!["sample", "export", &samples];
        args.extend(format);
        let table = String::from_utf8(call(&args).stdout).unwrap();
        let file = temp("export-note.tsv", &table);
        let back = call(&["sample", "import", &file, "--samples", &samples, "--json"]);
        let v = parse(&back.stdout).unwrap();
        let mut o = mzlab_core::json::Out::default();
        mzlab_core::json::write_value(&mut o, v.get("samples").unwrap());
        assert_eq!(canonical(&o.0), doc, "{table}");
        table
    };
    for format in [&["--csv"][..], &[]] {
        assert_ne!(table_of("=literal", format), table_of("'=literal", format));
        table_of("''-literal", format);
    }
}

#[test]
fn a_bad_document_an_input_as_output_and_a_missing_file_have_their_exit_codes() {
    let bad = temp("export-bad.json", "{\"schema\":\"other\"}");
    assert_eq!(call(&["sample", "export", &bad]).code, 3);
    assert_eq!(call(&["sample", "export", "/nonexistent/s.json"]).code, 4);
    assert_eq!(call(&["sample", "export"]).code, 2);
    assert_eq!(call(&["sample", "export", &bad, "--out", &bad]).code, 2);
}
