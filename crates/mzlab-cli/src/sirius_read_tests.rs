//! The results of SIRIUS against the small fake service of the delivery tests: each feature comes back to its row through the route that reads the files of
//! SIRIUS, and only questions are asked. Names, masses and scores are invented.

use super::super::delivery::tests::{asked, fake, IN, INFO};
use super::*;
use mzlab_core::json::parse;

/// Feature 1 has a structure whose formula is the first one, 2 only a formula, 3 a structure of another formula, `run_x` is a single spectrum of no table,
/// 4 was not computed, 5 a structure whose formula has another id than the first one.
const PAGE_ONE: &str = r#"{"content":[
{"alignedFeatureId":"11","externalFeatureId":"feature_1","ionMass":251.1,"topAnnotations":{
 "formulaAnnotation":{"formulaId":"71","molecularFormula":"C9H9","adduct":"[M+H]+","siriusScoreNormalized":0.9},
 "structureAnnotation":{"inchiKey":"AAAAAAAAAAAAAA-BBBBBBBBBB-N","smiles":"CC","structureName":"Invented \"S\"\t1","formulaId":"71"},
 "confidenceExactMatch":null,"confidenceApproxMatch":0.71,
 "compoundClassAnnotation":{"npcPathway":{"name":"Alkaloids","probability":0.8},"npcSuperclass":null,
  "classyFireLineage":[{"level":"Kingdom","name":"Organic"},{"level":"Superclass","name":"Rings","probability":0.6},{"level":"Class","name":"Big rings","probability":0.5}]}}},
{"externalFeatureId":"2","ionMass":300.2,"topAnnotations":{"formulaAnnotation":{"molecularFormula":"C8H8","adduct":"[M+H]+","siriusScoreNormalized":0.4},"structureAnnotation":null}},
{"externalFeatureId":"feature_3","ionMass":310.2,"topAnnotations":{"formulaAnnotation":{"molecularFormula":"C7H7"},"structureAnnotation":{"smiles":"C","molecularFormula":"C6H6"}}},
{"externalFeatureId":"run_x","ionMass":99.5,"topAnnotations":{"formulaAnnotation":{"molecularFormula":"C5H5"}}},
{"externalFeatureId":"feature_4","ionMass":320.2,"topAnnotations":{}},
{"externalFeatureId":"feature_5","ionMass":330.2,"topAnnotations":{"formulaAnnotation":{"formulaId":"81","molecularFormula":"C4H4"},"structureAnnotation":{"smiles":"CCC","formulaId":"82"}}}],"page":{"totalPages":2}}"#;
/// Feature 1 sent and computed a second time.
const PAGE_TWO: &str = r#"{"content":[{"externalFeatureId":"2","ionMass":300.2,"topAnnotations":{"formulaAnnotation":{"molecularFormula":"C8H8","adduct":"[M+H]+","siriusScoreNormalized":0.4}}}],"page":{"totalPages":2}}"#;
const FIRST: &str =
    "GET /api/projects/mine/aligned-features/page?page=0&size=200&optFields=topAnnotations";
const SECOND: &str =
    "GET /api/projects/mine/aligned-features/page?page=1&size=200&optFields=topAnnotations";
const MINE: (&str, u16, &str) = ("GET /api/projects", 200, r#"[{"projectId":"mine"}]"#);

type Answers = Vec<(&'static str, u16, &'static str)>;

fn service(more: Answers) -> (Service, super::super::delivery::tests::Seen) {
    fake(Box::leak(
        [vec![INFO, IN], more].concat().into_boxed_slice(),
    ))
}

#[test]
fn the_best_formula_structure_and_classes_come_back_as_the_tables_of_sirius() {
    let (s, seen) = service(vec![MINE, (FIRST, 200, PAGE_ONE), (SECOND, 200, PAGE_TWO)]);
    let found = s.results(None).unwrap();
    assert_eq!(found.project, "mine");
    let [structures, formulas, classes] = found.files.as_slice() else {
        panic!("{:?}", found.files)
    };
    assert_eq!(
        structures.lines().skip(1).collect::<Vec<_>>(),
        [
            "1\t251.1\t\"Invented \"\"S\"\" 1\"\tC9H9\tCC\tAAAAAAAAAAAAAA\t\t0.71",
            "3\t310.2\t\tC6H6\tC\t\t\t",
            // the structure of another formula than the first, which SIRIUS does not write: no formula is said for it
            "5\t330.2\t\t\tCCC\t\t\t"
        ]
    );
    // the formula said with a structure is not said twice, nor is the feature that was sent twice
    assert_eq!(
        formulas.lines().skip(1).collect::<Vec<_>>(),
        [
            "2\t300.2\tC8H8\t[M+H]+\t0.4",
            "3\t310.2\tC7H7\t\t",
            "5\t330.2\tC4H4\t\t"
        ]
    );
    assert_eq!(
        classes.lines().nth(1).unwrap(),
        "1\t251.1\tAlkaloids\t0.8\t\t\t\t\tRings\t0.6\tBig rings\t0.5"
    );
    // it only asks
    let asked = asked(&seen);
    assert!(asked.iter().all(|a| a.starts_with("GET ")), "{asked:?}");
    assert_eq!(asked.last().unwrap(), SECOND);
}

#[test]
fn the_reader_of_the_files_puts_them_on_the_rows() {
    let page = parse(PAGE_ONE.as_bytes()).unwrap();
    let files = tables(page.get("content").unwrap().arr());
    let texts: Vec<&str> = files.iter().map(String::as_str).collect();
    // row 3 has another m/z in this table: SIRIUS holds the result of another one
    let ok = |id: i64, mz: f64| id != 3 && mz > 0.0;
    let out = mzlab_feat::attrib::returned::candidates_from(&texts, 3, &ok).unwrap();
    let v = parse(out.as_bytes()).unwrap();
    let hits = v.get("hits").unwrap().arr();
    let get = |i: usize, k: &str| hits[i].get(k).unwrap().clone();
    assert_eq!(hits.len(), 2);
    assert_eq!(get(0, "query").str(), Some("1"));
    assert_eq!(get(0, "name").str(), Some("Invented \"S\" 1"));
    assert_eq!(get(0, "score").f64(), Some(0.71));
    assert_eq!(get(1, "query").str(), Some("2"));
    assert_eq!(get(1, "algorithm").str(), Some("sirius_formula"));
    assert_eq!(get(1, "formula").str(), Some("C8H8"));
    assert_eq!(v.get("classes").unwrap().arr().len(), 1);
    assert_eq!(
        at(&v.get("report").unwrap().arr()[0], &["mismatch"])
            .unwrap()
            .f64(),
        Some(1.0)
    );
}

#[test]
fn what_cannot_be_read_is_named_and_no_project_is_opened() {
    let key = |more: Answers, name: Option<&str>| {
        let (s, seen) = service(more);
        let e = s.results(name).unwrap_err();
        assert!(asked(&seen).iter().all(|a| a.starts_with("GET ")));
        let code = crate::Outcome::fail_error(&e).code;
        let ours = [
            ("err.sirius.which", 1),
            ("err.sirius.noresult", 1),
            ("err.sirius.other", 6),
            ("err.sirius.project", 2),
        ];
        assert!(
            ours.iter().any(|(k, c)| e.key == *k && code == *c),
            "{} {code}",
            e.key
        );
        e.key
    };
    let none = ("GET /api/projects", 200, "[]");
    let two = r#"[{"projectId":"a"},{"projectId":"b"}]"#;
    let two = ("GET /api/projects", 200, two);
    assert_eq!(key(vec![none], None), "err.sirius.which");
    assert_eq!(key(vec![two], None), "err.sirius.which");
    assert_eq!(key(vec![MINE], Some("other")), "err.sirius.which");
    assert_eq!(key(vec![MINE], Some("../x")), "err.sirius.project");
    let empty = (FIRST, 200, r#"{"content":[]}"#);
    assert_eq!(key(vec![MINE, empty], None), "err.sirius.noresult");
    assert_eq!(
        key(vec![MINE, (FIRST, 200, "[]")], None),
        "err.sirius.other"
    );
}
