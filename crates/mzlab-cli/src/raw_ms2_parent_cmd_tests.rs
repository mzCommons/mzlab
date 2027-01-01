//! `raw ms2 parent` on a high-resolution synthetic mzML: the rows are the route's bytes, `--reference` takes the scans of another run out, bad asks have exit 2.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::extract::tests::{dir, page_routes, run};
use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::Query;

fn json(o: &crate::Outcome) -> Value {
    parse(&o.stdout).unwrap_or_else(|e| panic!("{e:?}: {}", String::from_utf8_lossy(&o.stdout)))
}

/// Precursor, retention time and peaks of one scan.
type Scan = (f64, f64, Vec<(f64, f32)>);

/// A high-resolution run (Orbitrap analyzer) of product-ion scans: a product of the parent 236.1274 at +15.9949 that keeps two of four ions and moves a third, the
/// parent's own scan, and a scan that is noise; with `with_product` false the product scan is missing (the reference run).
pub(crate) fn parent_run(
    tag: &str,
    name: &str,
    with_product: bool,
) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    let h = Header {
        run: "r".into(),
        components: vec![("analyzer".into(), "MS:1000484".into(), "orbitrap".into())],
        ..Default::default()
    };
    let mut w = MzmlWriter::new(Vec::new(), &h).unwrap();
    w.open_spectra(if with_product { 3 } else { 2 }).unwrap();
    let noise = |k: f64| {
        (0..30)
            .map(|i| (60.0 + k + i as f64 * 7.31, 30.0f32))
            .collect::<Vec<_>>()
    };
    let mut scans: Vec<Scan> = Vec::new();
    if with_product {
        let mut a = vec![
            (86.0969, 400.0),
            (149.0237, 300.0),
            (179.0702, 250.0),
            (400.0, 1000.0),
        ];
        a.extend(noise(0.0));
        scans.push((2.0, 252.1223, a));
    }
    let mut p = vec![
        (86.0969, 400.0),
        (149.0237, 300.0),
        (161.0594, 200.0),
        (163.0753, 250.0),
    ];
    p.extend(noise(2.0));
    scans.push((4.0, 236.1274, p));
    scans.push((5.0, 280.0, noise(3.0)));
    for (i, (rt, prec, mut peaks)) in scans.into_iter().enumerate() {
        peaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 2,
            rt,
            polarity: 1,
            precursor: Some(prec),
            mz: peaks.iter().map(|x| x.0).collect(),
            intensity: peaks.iter().map(|x| x.1).collect(),
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join(name);
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

pub(crate) const PARENT_IONS: &str = "86.0969,149.0237,161.0594,163.0753";

#[test]
fn parent_prints_the_route_bytes_and_a_reference_run_takes_its_scans_out() {
    let (d, f) = parent_run("ms2parent", "a.mzML", true);
    let o = run(&[
        "raw",
        "ms2",
        "parent",
        &f,
        "--parent",
        "236.1274",
        "--ions",
        PARENT_IONS,
    ]);
    let out = String::from_utf8(o.stdout.clone()).unwrap();
    let v = json(&o);
    assert_eq!(
        v.get("query").unwrap().get("op").unwrap().str(),
        Some("parent")
    );
    let route = page_routes(&f)
        .raw_ms2_route(&Query::parse(&format!(
            "op=parent&parent=236.1274&ions={}&limit=0",
            PARENT_IONS.replace(',', "%2C")
        )))
        .unwrap()
        .unwrap();
    assert!(
        out.contains(&route[1..route.find(",\"summary\":{").unwrap()]),
        "{out}"
    );
    let rows = v.get("rows").unwrap().arr();
    assert_eq!(rows.len(), 1, "{out}");
    assert_eq!(rows[0].get("n_shifted").unwrap().f64(), Some(1.0));
    // the same scan in a reference run: nothing left to search
    let (_, r) = parent_run("ms2parentref", "r.mzML", true);
    let v = json(&run(&[
        "raw",
        "ms2",
        "parent",
        &f,
        "--parent",
        "236.1274",
        "--ions",
        PARENT_IONS,
        "--reference",
        &r,
    ]));
    assert!(v.get("rows").unwrap().arr().is_empty());
    assert_eq!(
        v.get("summary").unwrap().arr()[0]
            .get("n_skipped_reference")
            .unwrap()
            .f64(),
        Some(2.0)
    );
    // a reference without that product leaves it
    let (_, r) = parent_run("ms2parentref2", "r.mzML", false);
    let v = json(&run(&[
        "raw",
        "ms2",
        "parent",
        &f,
        "--parent",
        "236.1274",
        "--ions",
        PARENT_IONS,
        "--reference",
        &r,
    ]));
    assert_eq!(v.get("rows").unwrap().arr().len(), 1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn parent_needs_the_parent_and_enough_ions_and_a_high_resolution_run() {
    let (d, f) = parent_run("ms2parentbad", "a.mzML", true);
    for bad in [
        vec!["raw", "ms2", "parent", &f, "--ions", PARENT_IONS],
        vec!["raw", "ms2", "parent", &f, "--parent", "236.1274"],
        vec![
            "raw",
            "ms2",
            "parent",
            &f,
            "--parent",
            "236.1274",
            "--ions",
            "86.0969,149.0237",
        ],
        vec![
            "raw",
            "ms2",
            "parent",
            &f,
            "--parent",
            "236.1274",
            "--ions",
            PARENT_IONS,
            "--alpha",
            "2",
        ],
        vec![
            "raw",
            "ms2",
            "find",
            &f,
            "--product",
            "86.09",
            "--ions",
            PARENT_IONS,
        ],
    ] {
        assert_eq!(run(&bad).code, 2, "{bad:?}");
    }
    // a run that is not high resolution is refused, not searched
    let (d2, g) = low_resolution("ms2parentlr");
    let o = run(&[
        "raw",
        "ms2",
        "parent",
        &g,
        "--parent",
        "320.1",
        "--ions",
        "100.1,150.2,200.3",
    ]);
    assert_ne!(o.code, 0);
    let _ = std::fs::remove_dir_all(d);
    let _ = std::fs::remove_dir_all(d2);
}

/// The help states the ranges its error sends the reader to.
#[test]
fn the_help_states_the_ranges_of_the_parent_options() {
    let text = super::MS2_HELP;
    let least = mzlab_core::rawms2_parent::MIN_IONS;
    for said in [
        &format!("--ions LIST  {least} to 60"),
        "--alpha P     parent: 1e-12 to 1",
        "--min-rel P  parent: 0 to 100",
    ] {
        assert!(text.contains(said), "{said}");
    }
}

/// Two product-ion scans without an analyzer: unit resolution.
fn low_resolution(tag: &str) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "r".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(2).unwrap();
    for i in 0..2 {
        w.spectrum(&Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 2,
            rt: 2.0 + i as f64,
            polarity: 1,
            precursor: Some(320.1),
            mz: vec![100.1, 150.2, 200.3],
            intensity: vec![10.0, 20.0, 30.0],
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("a.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

#[test]
fn two_files_put_their_groups_together_and_one_file_has_no_union() {
    let (_, a) = parent_run("ms2parentu1", "a.mzML", true);
    let (_, b) = parent_run("ms2parentu2", "b.mzML", true);
    let args = |files: &[&str]| {
        let mut v = vec!["raw", "ms2", "parent"];
        v.extend_from_slice(files);
        v.extend_from_slice(&["--parent", "236.1274", "--ions", PARENT_IONS]);
        run(&v)
    };
    let one = json(&args(&[&a]));
    assert!(one.get("union").is_none());
    let v = json(&args(&[&a, &b]));
    let u = v.get("union").unwrap();
    assert_eq!(u.get("n_files").unwrap().f64(), Some(2.0));
    assert_eq!(
        u.get("summary").unwrap().get("n_in_files").unwrap().f64(),
        Some(1.0)
    );
    let rows = u.get("rows").unwrap().arr();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("n_files").unwrap().f64(), Some(2.0));
    // the group is the one of the rows of each file, rounded as they are
    let first = &v.get("rows").unwrap().arr()[0];
    assert_eq!(
        rows[0].get("precursor_mz").unwrap().f64(),
        first.get("precursor_mz").unwrap().f64()
    );
    // the control has its chance level beside it
    let c = u.get("control").unwrap();
    assert_eq!(c.get("in_files").unwrap().arr().len(), 15);
    // the route gives the same union for the same keys
    let r = page_routes(&a)
        .raw_ms2_route(&Query::parse(
            "op=union&parent=236.1274&files=2&real=0:252.1223:2:-9,1:252.1223:2:-9",
        ))
        .unwrap()
        .unwrap();
    assert!(
        r.contains("\"n_files\":2") && r.contains("\"n_in_files\":1"),
        "{r}"
    );
}
