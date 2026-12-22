//! The alignment tables MS-DIAL 5 writes, with invented values: the columns after the spectrum, the class statistics, the word null and the scores from 0 to 1.

use mzlab_feat::import::read_msdial;

const META: [&str; 18] = [
    "Alignment ID",
    "Average Rt(min)",
    "Average Mz",
    "Metabolite name",
    "Adduct type",
    "Reference m/z",
    "Formula",
    "INCHIKEY",
    "SMILES",
    "Simple dot product",
    "Weighted dot product",
    "Reverse dot product",
    "Total score",
    "Spectrum reference file name",
    "MS1 isotopic spectrum",
    "MS/MS spectrum",
    "Measured terms",
    "Candidates found",
];

/// A table with two files and the class averages and deviations: the word of each row above the header sits in the last column about the feature.
fn table(rows: &[[&str; 18]], areas: &[&str]) -> String {
    let lead = "\t".repeat(META.len() - 1);
    let mut t = String::new();
    for (word, values) in [
        ("Class", "blank\tsample\tNA\tNA\tNA\tNA"),
        ("File type", "Blank\tSample\tNA\tNA\tNA\tNA"),
        ("Injection order", "1\t2\tNA\tNA\tNA\tNA"),
        ("Batch ID", "1\t1\tAverage\tAverage\tStdev\tStdev"),
    ] {
        t += &format!("{lead}{word}\t{values}\n");
    }
    t += &format!(
        "{}\tFile_1\tFile_2\tblank\tsample\tblank\tsample\n",
        META.join("\t")
    );
    for (r, a) in rows.iter().zip(areas) {
        t += &format!("{}\t{a}\t5\t6\t7\t8\n", r.join("\t"));
    }
    t
}

const NAMED: [&str; 18] = [
    "0",
    "3.200",
    "251.12340",
    "Fictacin 3-O-(6\"-malonyl)",
    "[M+H]+",
    "251.12300",
    "C13H18N2O3",
    "AAAAAAAAAAAAAA-BBBBBBBBBB-N",
    "null",
    "0.812",
    "0.934",
    "0.951",
    "1.85",
    "File_2",
    "251.1234:900 252.1267:120",
    "100.05:500 150.075:25",
    "RT;MS2",
    "3",
];
const UNKNOWN: [&str; 18] = [
    "1",
    "4.100",
    "300.20000",
    "Unknown",
    "[M+H]+",
    "null",
    "null",
    "null",
    "null",
    "null",
    "null",
    "null",
    "null",
    "File_1",
    "null",
    "null",
    "null",
    "null",
];

#[test]
fn the_samples_are_the_files_only() {
    let t = read_msdial(
        &table(&[NAMED, UNKNOWN], &["100\t2000", "30\t0"]),
        "a.txt",
        1,
    )
    .unwrap();
    assert_eq!(t.samples, ["File_1", "File_2"]);
    // the double prime of a name is text: it does not join the row with the next one
    assert_eq!(t.features.len(), 2);
    assert_eq!(t.features[0].ms2.as_ref().unwrap().mz, [100.05, 150.075]);
    assert!(t.features[1].ms2.is_none() && t.features[1].ann.is_empty());
}

#[test]
fn the_scores_are_those_of_version_5_and_null_is_empty() {
    let t = read_msdial(&table(&[NAMED], &["100\t2000"]), "a.txt", 1).unwrap();
    let a = &t.features[0].ann[0];
    assert_eq!(a.num("score"), Some(0.934));
    assert_eq!(a.num("reverse"), Some(0.951));
    assert_eq!(a.text("type"), "dot product (0-1)");
    assert_eq!(a.text("ik"), "AAAAAAAAAAAAAA-BBBBBBBBBB-N");
    assert_eq!(a.text("smiles"), "");
}

#[test]
fn a_table_without_the_rows_on_top_still_knows_the_last_column() {
    let all = table(&[NAMED], &["100\t2000"]);
    let bare: String = all.lines().skip(4).map(|l| format!("{l}\n")).collect();
    let bare = bare.replace("\tblank\tsample\tblank\tsample", "");
    let t = read_msdial(&bare, "a.txt", 1).unwrap();
    assert_eq!(t.samples, ["File_1", "File_2"]);
}
