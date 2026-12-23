//! An mzTab-M file: the runs and groups of its assays, the names of a row in order, what is said to be lost.
//! Invented values.

use super::super::model::{Rec, Table, V};
use super::super::{build, detect, InFile};

const FILE: &str = include_str!("../../../../tests/data/untargeted/mztab/invented.mztab");

fn read(text: &str, pol: i32) -> Result<Table, String> {
    let file = InFile {
        name: "x.mztab".into(),
        text: text.into(),
        sha256: String::new(),
    };
    build(&[file], pol, 0).map_err(|e| e.msg)
}

fn names(t: &Table, i: usize) -> Vec<&str> {
    t.features[i].ann.iter().map(|a| a.text("name")).collect()
}

fn spectra(a: &Rec) -> Vec<String> {
    match a.get("spectra") {
        Some(V::List(l)) => l.clone(),
        _ => vec![],
    }
}

#[test]
fn a_feature_has_the_areas_of_the_runs_and_the_names_of_its_molecule_first() {
    assert_eq!(detect("x.txt", FILE), "mztab");
    let t = read(FILE, 0).unwrap();
    assert_eq!((t.program.as_str(), t.pol), ("mztab", 1));
    assert_eq!(t.samples, ["Blank 1", "Treated_1"]);
    let class: Vec<&str> = t.about.iter().map(|a| a.1.class.as_str()).collect();
    assert_eq!(class, ["blank", "treated"]);
    let f = &t.features[0];
    assert_eq!((f.id.as_str(), f.mz, f.rt), ("10", 165.0910, 2.0));
    assert_eq!(f.areas, [("Treated_1".to_string(), 400.0)]);
    assert_eq!(names(&t, 0), ["Testamine", "Beta", "Delta"]);
    let alpha = &f.ann[0];
    assert_eq!(alpha.num("score"), Some(0.9));
    assert_eq!(alpha.text("type"), "Invented score");
    assert_eq!(alpha.text("source"), "Invented, the program");
    assert_eq!(
        (alpha.text("adduct"), alpha.text("reliability")),
        ("[M+H]+", "2")
    );
    assert_eq!(spectra(alpha), ["ms_run[2]:scan=7", "ms_run[2]:scan=9"]);
    // the two ions of one molecule keep its id
    let ion = |i: usize| t.features[i].iin.clone().unwrap();
    assert_eq!(
        (ion(0).id, ion(1).id, ion(1).ions),
        ("1".into(), "1".into(), "[M+Na]+".into())
    );
    assert_eq!(names(&t, 1), ["Testamine", "Beta"]);
}

#[test]
fn what_is_not_taken_is_counted() {
    let t = read(FILE, 0).unwrap();
    assert_eq!(
        (t.features.len(), t.left.lines),
        (4, 1),
        "a row without a retention time"
    );
    assert_eq!(names(&t, 3), [""; 0], "a name without an MS2");
    assert_eq!(t.left.unproven, 1);
    assert_eq!(t.left.unit.as_deref(), Some("Invented height"));
    assert_eq!(t.left.metadata, (1, vec!["mzTab-ID".to_string()]));
    let columns = &t.left.columns[0].1;
    for c in ["SML abundance_assay[n]", "SMF charge", "SME ms_level"] {
        assert!(columns.iter().any(|x| x == c), "{c}: {columns:?}");
    }
    assert!(
        !columns.iter().any(|x| x == "SMF isotopomer"),
        "always null"
    );
    let lost = t.stat_of("annotationRows").unwrap() - t.stat_of("annotationsMerged").unwrap();
    assert_eq!(lost, 1.0, "the evidence of no feature");
}

#[test]
fn other_versions_and_files_without_features_are_refused() {
    let old = FILE.replace("2.0.0-M", "1.0.0");
    assert!(read(&old, 0).unwrap_err().contains("mzTab 1.0.0"));
    let short: String = FILE
        .lines()
        .filter(|l| !l.starts_with("SFH") && !l.starts_with("SMF"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(read(&short, 0).unwrap_err().contains("SMF"));
}

#[test]
fn runs_that_share_a_name_take_the_name_of_the_assay() {
    let same = FILE.replace("Treated_1.raw", "neg/Blank%201.mzML").replace(
        "ms_run[2]-scan_polarity[1]\t[MS, MS:1000130, positive scan, ]",
        "ms_run[2]-scan_polarity[1]\t[MS, MS:1000129, negative scan, ]",
    );
    let t = read(&same, 0).unwrap();
    assert_eq!(t.samples, ["first", "second"]);
    assert_eq!(t.pol, 0, "both polarities");
    assert_eq!(t.warnings.len(), 2);
    assert_eq!(read(&same, -1).unwrap().pol, -1, "the one the user gives");
}
