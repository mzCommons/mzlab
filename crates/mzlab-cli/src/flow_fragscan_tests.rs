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
    use mzlab_feat::parent_formula::ion_mz_of;
    assert_eq!(ion_mz_of("C13H17NO3", "[M+H]+").unwrap(), 236.12812);
    assert_eq!(
        ion_mz_of("C13H17NO3", "[M+Z]+").unwrap_err().key,
        "err.adduct.unknown"
    );
}
