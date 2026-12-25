//! The LC program of a timsTOF run (`*.m/hystar.method`) in `method/1`: the page gives the members with the `.d` folder in front, the CLI without, and the program is the same. Synthetic folder, no lab data.
#![cfg(feature = "bruker")]

use mzlab_core::readers::{FileSet, Limits, Member};

mod common_sqlite;
use common_sqlite::pasef;

fn hystar(b_end: f64) -> Vec<u8> {
    format!("<root><ModuleMethodData>&lt;Gradient&gt;&lt;GradientItem&gt;&lt;Time&gt;0&lt;/Time&gt;&lt;Flow&gt;0.3&lt;/Flow&gt;&lt;Mix&gt;0.05&lt;/Mix&gt;&lt;/GradientItem&gt;&lt;GradientItem&gt;&lt;Time&gt;600&lt;/Time&gt;&lt;Flow&gt;0.3&lt;/Flow&gt;&lt;Mix&gt;{b_end}&lt;/Mix&gt;&lt;/GradientItem&gt;&lt;/Gradient&gt;</ModuleMethodData></root>")
        .into_bytes()
}

fn document(before: &str, others: Vec<(&str, Vec<u8>)>) -> String {
    let (tdf, bin) = pasef::folder(1, 20, 10);
    let mut all = vec![("analysis.tdf", tdf), ("analysis.tdf_bin", bin)];
    all.extend(others);
    let members = all
        .into_iter()
        .map(|(n, b)| Member {
            name: format!("{before}{n}"),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        })
        .collect();
    mzlab_lettori::open(FileSet { members }, &Limits::desktop())
        .unwrap()
        .method(0)
        .unwrap()
}

#[test]
fn the_first_method_folder_gives_the_program_on_the_page_as_in_the_cli() {
    let two = || {
        vec![
            ("9.m/hystar.method", hystar(0.9)),
            ("12.m/hystar.method", hystar(0.4)),
        ]
    };
    let doc = document("", two());
    // `origin` names the members as they were given: the rest is the same
    let program = |d: &str| d.split_once("\"lc\":").unwrap().1.to_string();
    assert_eq!(program(&doc), program(&document("x.d/", two())));
    assert!(doc.contains("12.m/hystar.method / Gradient"), "{doc}");
    assert!(doc.contains("\"t_min\":10,\"B_pct\":40"), "{doc}");
    assert!(!document("", vec![]).contains("\"lc\""));
}
