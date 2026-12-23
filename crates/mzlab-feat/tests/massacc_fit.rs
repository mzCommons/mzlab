//! `qc.mass_accuracy` where the ions are few, drift along the run, or belong to another file: no slope is invented, the drift stays out of the residual, and a table
//! takes the error of its own file only (#7695 to #7699). Invented data.

mod massacc_common;

use massacc_common::*;
use mzlab_core::idxread::Index;
use mzlab_core::json::parse;
use mzlab_feat::massacc::{self, FileSpec, Model, Params, RefIon};
use mzlab_feat::store::{read_table, Slice};

/// One file, `ix`, against `list`.
fn check_index(ix: Index<Vec<u8>>, list: Vec<RefIon>, p: &Params) -> mzlab_core::json::Value {
    let mut ix = Some(ix);
    let out = massacc::run(
        &mut |_| Ok(ix.take().unwrap()),
        &[FileSpec {
            name: "a.mzML".into(),
            ..FileSpec::default()
        }],
        list,
        None::<(&mut Slice, u64)>,
        p,
    )
    .unwrap();
    parse(out.json.as_bytes()).unwrap()
}

/// #7695: three ions with errors of a few ppm made a line of tens of ppm per 100 m/z, and so do more of them a few m/z apart.
#[test]
fn a_few_ions_never_give_a_slope() {
    let p = Params {
        model: Model::LinearMzRt,
        min_refs: 3,
        ..Params::default()
    };
    for (n, model) in [(3, "offset"), (4, "linear_mz"), (5, "linear_mz_rt")] {
        let (doc, _) = check(|i, _| [5.0, -5.0, 1.0, 2.0][i % 4], n, &p, None);
        let f = &doc.get("files").unwrap().arr()[0];
        assert_eq!(f.get("model").unwrap().str(), Some(model), "{n} ions");
    }
    let near: Vec<f64> = (0..6).map(|i| 120.0 + 9.0 * f64::from(i)).collect();
    let ix = index_of(&near.iter().map(|&m| (m, 1e6)).collect::<Vec<_>>());
    let list = refs(6).into_iter().zip(&near);
    let list = list.map(|(r, &mz)| RefIon { mz, ..r }).collect();
    let doc = check_index(ix, list, &p);
    let f = &doc.get("files").unwrap().arr()[0];
    assert_eq!(f.get("model").unwrap().str(), Some("offset"));
}

/// #7695: the line of the ions between 149 and 445 says nothing of m/z 1200, which takes the error at 445.
#[test]
fn beyond_the_ions_the_error_of_the_last_one_holds() {
    let line = |m: f64| 0.02 * (m - 400.0);
    let truth = [1200.4321];
    let bytes = table_of(&truth, line(MZ[3]));
    let p = Params {
        model: Model::LinearMz,
        min_refs: 4,
        ..Params::default()
    };
    let (doc, out) = check(|_, m| line(m), 4, &p, Some(&bytes));
    let (after, _) = read_table(&out.unwrap()).unwrap();
    assert!(((after.mz[0] - truth[0]) / truth[0] * 1e6).abs() < 0.05);
    let range = doc.get("files").unwrap().arr()[0].get("mz_range").unwrap();
    assert_eq!(
        range
            .arr()
            .iter()
            .filter_map(|x| x.f64())
            .collect::<Vec<_>>(),
        [MZ[0], MZ[3]]
    );
}

/// #7696: ions that stay all along, each strongest at its own time, with an error that is only drift.
#[test]
fn a_drift_that_is_corrected_leaves_no_residual() {
    let ix = index_by(|i| {
        let ppm = 5.0 * (i as f64 * 0.1);
        let y = |k: usize| if i == 2 * k + 1 { 1e6 } else { 5e5 };
        MZ.iter()
            .enumerate()
            .map(|(k, m)| (m * (1.0 + ppm * 1e-6), y(k)))
            .collect()
    });
    let p = Params {
        model: Model::LinearMzRt,
        ..Params::default()
    };
    let doc = check_index(ix, refs(8), &p);
    let f = &doc.get("files").unwrap().arr()[0];
    assert!((num(f, &["coef", "slope_ppm_per_min"]) - 5.0).abs() < 0.05);
    assert!(
        num(f, &["residual_ppm"]) < 0.05,
        "{}",
        num(f, &["residual_ppm"])
    );
    assert_eq!(num(f, &["tolerance_ppm"]), 1.0);
}

/// #7697: what is found at the m/z of a small PEG with two charges is another ion.
#[test]
fn an_ion_with_two_charges_is_never_a_reference_of_the_list() {
    let list = include_bytes!("../../../mzlab/web/contaminanti.json");
    let ions = massacc::refs::background(list).unwrap();
    assert!(!ions.is_empty());
    assert!(ions
        .iter()
        .all(|i| !i.name.ends_with("2+") && !i.name.ends_with("2-")));
}

/// #7698: the index of a file that does not say its polarity gives the same scans for both.
#[test]
fn a_file_without_polarity_is_measured_once() {
    let mzml = mzml_by(|_| MZ.iter().map(|m| (m * (1.0 + 4e-6), 1e6)).collect())
        .replace(
            r#"<cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>"#,
            "",
        )
        .replace("FTMS + p ESI", "FTMS p ESI");
    // negative ions 11 ppm from three of the positive ones: chance matches
    let mut list = refs(8);
    let chance = refs(3).into_iter().map(|r| RefIon {
        mz: r.mz * (1.0 - 11e-6),
        pol: -1,
        ..r
    });
    list.extend(chance);
    let p = Params {
        min_refs: 3,
        ..Params::default()
    };
    let doc = check_index(opened(mzml), list, &p);
    let files = doc.get("files").unwrap().arr();
    assert_eq!(files.len(), 1);
    assert_eq!(num(&files[0], &["polarity"]), 0.0);
    assert_eq!(num(&files[0], &["n_refs"]), 8.0);
    assert!((num(&files[0], &["offset_ppm"]) - 4.0).abs() < 0.2);
}

/// #7699: the error of one file is not the error of another at the same position; a copy of the file keeps its name, and one that says no SHA-256 its place.
#[test]
fn a_table_of_another_file_is_left_as_it_is() {
    let other = "7b".repeat(32);
    let p = Params {
        model: Model::Offset,
        ..Params::default()
    };
    for (file, applied) in [
        (("b.mzML", other.as_str()), false),
        (("a.mzML", other.as_str()), true),
        (("b.mzML", ""), true),
    ] {
        let bytes = table_from(&[210.1234, 405.5678], 4.0, file);
        let (doc, out) = check(|_, _| 4.0, 8, &p, Some(&bytes));
        assert_eq!(out.unwrap() == bytes, !applied, "{file:?}");
        let told = |v: &mzlab_core::json::Value, k: &str| v.get(k).unwrap().bool();
        let correction = doc.get("correction").unwrap();
        assert_eq!(told(correction, "applied"), Some(applied), "{file:?}");
        let f = &doc.get("files").unwrap().arr()[0];
        assert_eq!(told(f, "corrected"), Some(applied), "{file:?}");
    }
}
