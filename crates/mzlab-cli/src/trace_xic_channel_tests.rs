//! `trace xic` on a run that writes full and SIM scans in turn: one type of scan per trace, named in the evidence, and `--id` for the channel wanted.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};
use mzlab_core::routes::Query;

use crate::extract::tests::{dir, doc_points, page_routes, route_points, run};

fn file() -> String {
    file_said("tx_turn", true)
}

/// 60 scans: the even ones (full) measure 91 and 120, the odd ones (SIM) 120 and 350 at ten times the counts. Not `named`: no filter
/// text, only the term of each spectrum, as msconvert writes an Agilent run.
fn file_said(place: &str, named: bool) -> String {
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(60).unwrap();
    for i in 0..60 {
        let sim = i % 2 == 1;
        let extra = SpectrumExtra {
            sim,
            ..Default::default()
        };
        let sp = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 2.0 + 0.01 * i as f64,
            polarity: 1,
            profile: false,
            filter: match (named, sim) {
                (false, _) => "",
                (_, true) => "EI SIM",
                _ => "EI scan",
            }
            .into(),
            precursor: None,
            mz: if sim {
                vec![120.0, 350.0]
            } else {
                vec![91.0, 120.0]
            },
            intensity: if sim {
                vec![500.0, 300.0]
            } else {
                vec![40.0, 50.0]
            },
            wide: None,
        };
        w.spectrum_with(&sp, &extra).unwrap();
    }
    w.close_spectra().unwrap();
    let f = dir(place).join("a.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    f.to_string_lossy().into_owned()
}

fn doc(args: &[&str]) -> String {
    let o = run(args);
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

fn evidence(doc: &str, key: &str) -> Option<String> {
    let v = parse(doc.as_bytes()).unwrap();
    v.get("evidence")?
        .get(key)
        .and_then(Value::str)
        .map(str::to_string)
}

#[test]
fn a_trace_holds_one_type_of_scan_and_says_which() {
    let f = file();
    for (mz, kind) in [
        ("91", "full"),
        ("120", "full"),
        ("350", "sim"),
        ("200", "full"),
    ] {
        let d = doc(&["trace", "xic", &f, "--mz", mz, "--da", "0.3"]);
        assert_eq!(evidence(&d, "scan_type").as_deref(), Some(kind), "{mz}");
        let route = page_routes(&f).xic(mz.parse().unwrap(), 0.3, 1).unwrap();
        assert_eq!(doc_points(&d), route_points(&route, "rt"), "{mz}");
        assert_eq!(doc_points(&d).len(), 30, "{mz}");
    }
}

#[test]
fn the_ions_member_has_a_value_for_each_point() {
    let f = file();
    let a = [
        "trace",
        "xic",
        &f,
        "--mz",
        "350",
        "--da",
        "0.3",
        "--ions",
        "--scan-type",
        "sim",
        "--set",
        "dwell_ms=5",
    ];
    let v = parse(doc(&a).as_bytes()).unwrap();
    assert_eq!(
        v.get("ions").unwrap().arr().len(),
        v.get("points").unwrap().arr().len()
    );
}

#[test]
fn a_channel_gives_its_scans_as_the_page_does() {
    let f = file();
    for (id, y) in [("ms:EI scan", "50"), ("ms:EI SIM", "500")] {
        let d = doc(&["trace", "xic", &f, "--mz", "120", "--da", "0.3", "--id", id]);
        let q = Query::parse(&format!("mz=120&tol=0.3&channel={id}"));
        let route = page_routes(&f).handle("/api/xic", &q).unwrap().unwrap();
        assert_eq!(doc_points(&d), route_points(&route, "rt"), "{id}");
        assert_eq!(
            (doc_points(&d).len(), doc_points(&d)[0].1.as_str()),
            (30, y)
        );
        assert_eq!(evidence(&d, "channel").as_deref(), Some(id));
    }
    let plan = doc(&[
        "trace",
        "xic",
        &f,
        "--mz",
        "120",
        "--da",
        "0.3",
        "--id",
        "ms:EI SIM",
        "--dry-run",
    ]);
    assert!(plan.contains("\"channel\":\"ms:EI SIM\""), "{plan}");
    let code = |extra: &[&str]| {
        let mut a = vec!["trace", "xic", &f, "--mz", "120", "--da", "0.3"];
        a.extend_from_slice(extra);
        run(&a).code
    };
    assert_eq!(code(&["--id", "ms:none"]), 5);
    assert_eq!(code(&["--id", "ms:EI SIM", "--ms-level", "1"]), 2);
}

#[test]
fn a_file_that_says_sim_only_with_the_term_gives_the_same_traces() {
    let (f, t) = (file(), file_said("tx_term", false));
    for mz in ["91", "120", "350"] {
        let of = |f: &str| doc(&["trace", "xic", f, "--mz", mz, "--da", "0.3"]);
        let (a, b) = (of(&f), of(&t));
        assert_eq!(doc_points(&a), doc_points(&b), "{mz}");
        assert_eq!(evidence(&a, "scan_type"), evidence(&b, "scan_type"), "{mz}");
    }
    let info = doc(&["file", "info", &t]);
    assert!(info.contains("\"acq\":[\"MS1\",\"SIM\"]"), "{info}");
    let list = doc(&["file", "channels", &t]);
    for id in ["ms:ms1", "ms:SIM"] {
        assert!(list.contains(&format!("\"id\":\"{id}\"")), "{list}");
    }
}
