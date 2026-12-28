use super::*;

// Invented compounds, not from any real library.
const A: &str = "BEGIN IONS\nTITLE=a1\nPEPMASS=200.1000\nNAME=Fictacin B\nADDUCT=[M+H]+\nFORMULA=C10H12N2O\nINCHIKEY=AAAAAAAAAAAAAA-BBBBBBBBBB-N\nIONMODE=Positive\nACCESSION=A-1\n50.0 10\n100.0 100\nEND IONS\n\
BEGIN IONS\nTITLE=a2\nPEPMASS=310.2000\nNAME=Other thing\nADDUCT=[M+H]+\nFORMULA=C12H8O\nINCHIKEY=CCCCCCCCCCCCCC-DDDDDDDDDD-N\nIONMODE=Positive\nACCESSION=A-2\n60.0 10\n120.0 100\nEND IONS\n";
const B: &str = "BEGIN IONS\nTITLE=b1\nPEPMASS=200.1001\nNAME=fictacin b\nADDUCT=[M+H]+\nFORMULA=C10H12N2O\nINCHIKEY=AAAAAAAAAAAAAA-ZZZZZZZZZZ-N\nIONMODE=Positive\nACCESSION=B-1\n50.0 20\n100.0 90\nEND IONS\n";

fn run(req: &str) -> Value {
    let libs: [Named; 2] = [("a.mgf", A.as_bytes()), ("b.mgf", B.as_bytes())];
    mzlab_core::json::parse(find_json(req, &libs).unwrap().as_bytes()).unwrap()
}

#[test]
fn guesses_the_field() {
    assert_eq!(guess("200.1"), "mz");
    assert_eq!(guess("AAAAAAAAAAAAAA"), "inchikey");
    assert_eq!(guess("AAAAAAAAAAAAAA-BBBBBBBBBB-N"), "inchikey");
    assert_eq!(guess("C10H12N2O"), "formula");
    assert_eq!(guess("C₁₀H₁₂N₂O"), "formula");
    assert_eq!(guess("vitamin B₁₂"), "name");
    assert_eq!(guess("caffeine"), "name");
}

#[test]
fn name_finds_both_libraries_and_warns_about_the_duplicate() {
    let r = run(r#"{"value":"fictacin"}"#);
    assert_eq!(r.get("by").and_then(Value::str), Some("name"));
    assert_eq!(r.get("hits").unwrap().arr().len(), 2);
    let d = r.get("duplicates").unwrap().arr();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].get("libraries").unwrap().arr().len(), 2);
}

#[test]
fn skeleton_and_mz_and_formula() {
    assert_eq!(
        run(r#"{"value":"AAAAAAAAAAAAAA"}"#)
            .get("hits")
            .unwrap()
            .arr()
            .len(),
        2
    );
    assert_eq!(
        run(r#"{"value":"AAAAAAAAAAAAAA-BBBBBBBBBB-N"}"#)
            .get("hits")
            .unwrap()
            .arr()
            .len(),
        1
    );
    assert_eq!(
        run(r#"{"value":"310.2","ppm":5}"#)
            .get("hits")
            .unwrap()
            .arr()
            .len(),
        1
    );
    assert_eq!(
        run(r#"{"value":"C12H8O"}"#)
            .get("hits")
            .unwrap()
            .arr()
            .len(),
        1
    );
    assert!(run(r#"{"value":"nothing here"}"#)
        .get("duplicates")
        .unwrap()
        .arr()
        .is_empty());
}

#[test]
fn errors_are_keys() {
    let libs: [Named; 1] = [("a.mgf", A.as_bytes())];
    assert!(find_json(r#"{"value":""}"#, &libs)
        .unwrap_err()
        .contains("err.lib.find.value"));
    assert!(find_json(r#"{"value":"x","by":"colour"}"#, &libs)
        .unwrap_err()
        .contains("err.lib.find.by"));
}

#[test]
fn an_mzlib_read_through_a_source_gives_the_same_document() {
    use crate::build::{build_in_memory, BuildOpts};
    let spectra = crate::flowmatch::read_spectra(("a.mgf", A.as_bytes())).unwrap();
    let (bytes, _) = build_in_memory(&spectra, BuildOpts::default()).unwrap();
    let lib = Library::open(bytes, 1 << 20).unwrap();
    let params = vec![("value".to_string(), Value::Str("fictacin".into()))];
    let a = find_catalogs(&params, &[Catalog::from_lib("a.mzlib", &lib).unwrap()]).unwrap();
    let b = find_catalogs(
        &params,
        &[Catalog::from_named(("a.mgf", A.as_bytes())).unwrap()],
    )
    .unwrap();
    assert_eq!(a.replace("a.mzlib", "a.mgf"), b);
}

#[test]
fn a_formula_matches_whichever_digits_it_is_written_with() {
    assert_eq!(plain("C₁₀H₁₂N₂O"), plain("C10 H12 N2 O"));
    assert_ne!(plain("C₁₀H₁₂N₂O"), plain("C10H12NO2"));
}
