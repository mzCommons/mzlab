//! `tp.fragscan@1` in a plan: the document is the one of `raw ms2 parent` with the m/z of the parent ion written from its formula and adduct, and a run
//! that is not high resolution or a missing ion list is refused.

use crate::raw_cmd::ms2::parent_tests::{parent_run, PARENT_IONS};

/// A parent whose [M+H]+ is 236.12812, 3 ppm from the precursor of the parent's own scan in the synthetic run.
const PARENT: &str = r#"{"formula":"C13H17NO3","adduct":"[M+H]+"}"#;

fn plan(params: &str) -> String {
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"a.mzML","type":"mzml"}},{{"name":"parent.json","type":"structure"}}],"steps":[
        {{"id":"fs","step":"tp.fragscan@1","in":{{"source":"file:a.mzML","parent":"file:parent.json"}},"params":{params}}}]}}"#
    )
}

#[test]
fn the_step_gives_the_document_of_the_command() {
    let (d, f) = parent_run("fragscanstep", "a.mzML", true);
    std::fs::write(d.join("parent.json"), PARENT).unwrap();
    let params = format!(r#"{{"ions":"{PARENT_IONS}"}}"#);
    let work = d.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let (_, prov) = crate::flow::run_plan(plan(&params).as_bytes(), &d, &work, 1, None).unwrap();
    let got =
        std::fs::read_to_string(work.join("fs.json")).unwrap_or_else(|e| panic!("{e}: {prov}"));
    let o = crate::execute(
        &[
            "raw",
            "ms2",
            "parent",
            &f,
            "--parent",
            "236.12812",
            "--ions",
            PARENT_IONS,
            "--alpha",
            "0.000001",
            "--min-rel",
            "2",
        ]
        .map(String::from),
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(got, String::from_utf8(o.stdout).unwrap());
    // the product scan is found with one ion moved by the loss of the product, and the control is in the document
    assert!(got.contains("\"n_shifted\":1"), "{got}");
    assert!(got.contains("\"control\""), "{got}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn no_ions_is_a_refused_ask() {
    let (d, _) = parent_run("fragscannone", "a.mzML", true);
    std::fs::write(d.join("parent.json"), PARENT).unwrap();
    std::fs::create_dir_all(d.join("work")).unwrap();
    let (_, prov) =
        crate::flow::run_plan(plan("{}").as_bytes(), &d, &d.join("work"), 1, None).unwrap();
    assert!(!d.join("work/fs.json").exists(), "{prov}");
    assert!(prov.contains("err.raw.ms2.param"), "{prov}");
    // the error names the parameter and gives a value, never an empty «» (#10320)
    assert!(prov.contains("ions") && prov.contains("none"), "{prov}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn two_ions_name_the_ions_and_their_text() {
    let (d, _) = parent_run("fragscantwo", "a.mzML", true);
    std::fs::write(d.join("parent.json"), PARENT).unwrap();
    std::fs::create_dir_all(d.join("work")).unwrap();
    let (_, prov) = crate::flow::run_plan(
        plan(r#"{"ions":"100.05,120.08"}"#).as_bytes(),
        &d,
        &d.join("work"),
        1,
        None,
    )
    .unwrap();
    assert!(prov.contains("100.05,120.08"), "{prov}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_ion_mz_is_the_one_the_browser_gets_from_the_same_function() {
    use mzlab_feat::parent_formula::{ion_mz_of, parent_ion_mz};
    assert_eq!(ion_mz_of("C13H17NO3", "[M+H]+").unwrap(), 236.12812);
    assert_eq!(
        ion_mz_of("C13H17NO3", "[M+Z]+").unwrap_err().key,
        "err.adduct.unknown"
    );
    // the page asks with the SMILES too: two charges are refused there as in the app
    let two = "C[n+]1ccc(-c2cc[n+](C)cc2)cc1";
    assert_eq!(
        parent_ion_mz(two, "C12H14N2", "[M+H]+").unwrap_err().key,
        "error.hypo.charge"
    );
    assert_eq!(parent_ion_mz("", "C13H17NO3", "[M+H]+").unwrap(), 236.12812);
}

#[test]
fn a_parent_the_step_cannot_weigh_stops_it_with_its_name() {
    let (d, _) = parent_run("fragscanbadparent", "a.mzML", true);
    std::fs::create_dir_all(d.join("work")).unwrap();
    let params = format!(r#"{{"ions":"{PARENT_IONS}"}}"#);
    for (parent, key, named) in [
        (
            r#"{"formula":"C13H17NO3","adduct":"[M+XYZ]+"}"#,
            "err.adduct.unknown",
            "[M+XYZ]+",
        ),
        // two charges: with `[M+H]+` kept the m/z would be that of a singly charged ion
        (
            r#"{"smiles":"C[n+]1ccc(-c2cc[n+](C)cc2)cc1"}"#,
            "error.hypo.charge",
            "+2",
        ),
    ] {
        std::fs::write(d.join("parent.json"), parent).unwrap();
        let (_, prov) =
            crate::flow::run_plan(plan(&params).as_bytes(), &d, &d.join("work"), 1, None).unwrap();
        assert!(!d.join("work/fs.json").exists(), "{prov}");
        assert!(prov.contains(key) && prov.contains(named), "{prov}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// A table whose infusion holds the MS2 of the parent: the same four ions as `PARENT_IONS` (invented spectrum, the precursor is the parent ion).
fn table_with_infusion(dir: &std::path::Path) {
    let msn = r#"[{"id":"236@hcd30","level":2,"activation":"hcd","collision_energy":30,"precursor_mz":236.1281,"formula":null,"scans":3,"peaks":[[86.0969,100],[149.0237,64],[161.0594,22],[163.0753,41],[235.1,90],[170.0,1]],"formulas":[null,null,null,null,null,null]}]"#;
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mzlab-feat/tests/data/polpair/pos.mzfeat");
    let mut bytes = std::fs::read(src).unwrap();
    let size = bytes.len() as u64;
    let mut out = Vec::new();
    let meta = format!("{{\"parent\":{{\"infusions\":1,\"msn\":{msn}}}}}");
    mzlab_feat::interp::store::append(&mut bytes, size, &mut out, &meta, &[]).unwrap();
    std::fs::write(dir.join("t.mzfeat"), out).unwrap();
}

#[test]
fn with_no_ions_written_the_step_takes_them_from_the_infusion_of_the_table() {
    let (d, _) = parent_run("fragscantable", "a.mzML", true);
    std::fs::write(d.join("parent.json"), PARENT).unwrap();
    table_with_infusion(&d);
    let plan = |ions: &str, table: bool| {
        let t = if table {
            r#","table":"file:t.mzfeat""#
        } else {
            ""
        };
        format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"a.mzML","type":"mzml"}},{{"name":"parent.json","type":"structure"}},{{"name":"t.mzfeat","type":"table"}}],"steps":[
            {{"id":"fs","step":"tp.fragscan@1","in":{{"source":"file:a.mzML","parent":"file:parent.json"{t}}},"params":{{"ions":"{ions}"}}}}]}}"#
        )
    };
    let run = |name: &str, ions: &str, table: bool| {
        let work = d.join(name);
        std::fs::create_dir_all(&work).unwrap();
        let (_, prov) =
            crate::flow::run_plan(plan(ions, table).as_bytes(), &d, &work, 1, None).unwrap();
        std::fs::read_to_string(work.join("fs.json")).unwrap_or_else(|e| format!("{e}: {prov}"))
    };
    // the peak at 235.1 is at the precursor and the one at 1 % is faint: the four ions are those written by hand
    let by_hand = run("hand", PARENT_IONS, false);
    let by_table = run("table", "", true);
    assert!(by_hand.contains("\"schema\":\"raw-ms2/1\""), "{by_hand}");
    assert_eq!(by_table, by_hand);
    // ions written win over the table
    assert_eq!(run("both", PARENT_IONS, true), by_hand);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn two_sources_give_the_union_of_their_groups_as_the_command_does() {
    let (d, f) = parent_run("fragscanunion", "a.mzML", true);
    std::fs::copy(&f, d.join("b.mzML")).unwrap();
    std::fs::write(d.join("parent.json"), PARENT).unwrap();
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"a.mzML","type":"mzml"}},{{"name":"b.mzML","type":"mzml"}},{{"name":"parent.json","type":"structure"}}],"steps":[
        {{"id":"fs","step":"tp.fragscan@1","in":{{"source":["file:a.mzML","file:b.mzML"],"parent":"file:parent.json"}},"params":{{"ions":"{PARENT_IONS}"}}}}]}}"#
    );
    let work = d.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let (_, prov) = crate::flow::run_plan(plan.as_bytes(), &d, &work, 1, None).unwrap();
    let got =
        std::fs::read_to_string(work.join("fs.json")).unwrap_or_else(|e| panic!("{e}: {prov}"));
    // the same product in both files is one group seen twice
    assert!(
        got.contains("\"union\":{\"op\":\"union\",\"n_files\":2"),
        "{got}"
    );
    assert!(got.contains("\"n_files\":2,\"files\":[0,1]"), "{got}");
    let _ = std::fs::remove_dir_all(&d);
}
