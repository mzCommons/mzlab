use mzlab_core::json::parse;

use crate::extract::tests::{dir, run};

// Invented libraries, not from any real source.
const A: &str = "BEGIN IONS\nTITLE=a1\nPEPMASS=200.1000\nNAME=Fictacin B\nADDUCT=[M+H]+\nFORMULA=C10H12N2O\nINCHIKEY=AAAAAAAAAAAAAA-BBBBBBBBBB-N\nIONMODE=Positive\nACCESSION=A-1\nLICENSE=CC0\n50.0 10\n100.0 100\nEND IONS\n";
const B: &str = "BEGIN IONS\nTITLE=b1\nPEPMASS=310.2000\nNAME=Other\nADDUCT=[M+H]+\nFORMULA=C12H8O\nINCHIKEY=CCCCCCCCCCCCCC-DDDDDDDDDD-N\nIONMODE=Positive\nACCESSION=B-1\n60.0 10\n120.0 100\nEND IONS\n";

#[test]
fn lists_and_compares_and_the_answer_is_the_engine_text() {
    let d = dir("libmanifest");
    let (a, b) = (d.join("a.mgf"), d.join("b.mgf"));
    std::fs::write(&a, A).unwrap();
    std::fs::write(&b, B).unwrap();
    let (a, b) = (
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
    );
    let o = run(&["lib", "manifest", &a, "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    let direct = mzlab_lib::manifest::manifest_named(&[(&a, A.as_bytes())], None).unwrap();
    assert_eq!(text.trim_end(), direct);
    let other = d.join("other.json");
    std::fs::write(&other, &text).unwrap();
    let o = run(&[
        "lib",
        "manifest",
        &a,
        &b,
        "--against",
        &other.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(String::from_utf8(o.stdout).unwrap().trim().as_bytes()).unwrap();
    let diff = v.get("diff").unwrap();
    assert_eq!(diff.get("same").unwrap().f64(), Some(1.0));
    assert_eq!(diff.get("only_here").unwrap().arr().len(), 1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_missing_file_or_a_wrong_list_is_exit_4_and_no_file_is_usage() {
    let d = dir("libmanifest_bad");
    let a = d.join("a.mgf");
    std::fs::write(&a, A).unwrap();
    let a = a.to_string_lossy().into_owned();
    let wrong = d.join("wrong.json");
    std::fs::write(&wrong, "{\"schema\":\"other/1\"}").unwrap();
    assert_eq!(run(&["lib", "manifest", &format!("{a}.no")]).code, 4);
    assert_eq!(
        run(&["lib", "manifest", &a, "--against", &wrong.to_string_lossy()]).code,
        4
    );
    assert_eq!(run(&["lib", "manifest"]).code, 2);
    let _ = std::fs::remove_dir_all(d);
}

/// `--pol` lists the libraries a Flow match searches in that ion mode, in name order: a text library states no polarity and stays for both; a wrong mode is usage.
#[test]
fn pol_lists_what_a_flow_match_would_search() {
    let d = dir("libmanifest_pol");
    let (a, b) = (d.join("b.mgf"), d.join("a.mgf"));
    std::fs::write(&a, A).unwrap();
    std::fs::write(&b, B).unwrap();
    let (a, b) = (
        a.to_string_lossy().into_owned(),
        b.to_string_lossy().into_owned(),
    );
    let o = run(&["lib", "manifest", &a, &b, "--pol", "neg", "--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(String::from_utf8(o.stdout).unwrap().trim().as_bytes()).unwrap();
    let names: Vec<_> = v
        .get("libraries")
        .unwrap()
        .arr()
        .iter()
        .map(|l| l.get("name").unwrap().str().unwrap().to_string())
        .collect();
    assert_eq!(names, [b.clone(), a.clone()]);
    let o = run(&["lib", "manifest", &a, "--pol", "sideways", "--json"]);
    assert_eq!(o.code, 2, "{}", o.stderr);
    let _ = std::fs::remove_dir_all(d);
}
