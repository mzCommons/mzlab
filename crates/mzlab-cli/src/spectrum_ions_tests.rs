//! `spectrum ions`: the document is the engine's `/api/specions` after the file and the window, the CSV holds the same numbers, and the exit codes are pinned.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::Query;

use crate::extract::tests::{dir, page_routes, run};

/// 20 survey scans of an infusion, 0.1 min apart: an ion with its M+1 in every scan and one in the first ten.
fn mzml(tag: &str) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "r".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(20).unwrap();
    for i in 0..20 {
        let mut mz = vec![300.1, 301.10336];
        let mut intensity = vec![1000.0, 160.0];
        if i < 10 {
            mz.push(450.2);
            intensity.push(50.0);
        }
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 0.1 * (i + 1) as f64,
            polarity: 1,
            filter: "FTMS + c ESI Full ms [100.00-900.00]".into(),
            mz,
            intensity,
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("infusion.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

fn ok(a: &[&str]) -> String {
    let o = run(a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn the_document_is_the_route_answer_after_the_file_and_the_window() {
    let (d, f) = mzml("ions_route");
    let mut page = page_routes(&f);
    for (flags, rt, q) in [
        (&[][..], "null", "level=1"),
        (
            &["--rt", "0.05,1.05", "--min-rel", "10"][..],
            "[0.05,1.05]",
            "level=1&rt0=0.05&rt1=1.05&min_rel=10",
        ),
    ] {
        let text = ok(&[&["spectrum", "ions", &f], flags].concat());
        let want = mzlab_core::rawinfo::handle(&mut page, "/api/specions", &Query::parse(q))
            .unwrap()
            .unwrap();
        let head = format!("{{\"schema\":\"spectrum-ions/1\",\"file\":\"infusion.mzML\",\"sample\":null,\"rt_min\":{rt},");
        assert_eq!(text.trim_end(), head + &want[1..]);
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_row_per_ion_in_json_and_csv() {
    let (d, f) = mzml("ions_rows");
    let v = parse(ok(&["spectrum", "ions", &f]).as_bytes()).unwrap();
    let schema = parse(include_bytes!("../../../docs/schemi/spectrum-ions-1.json")).unwrap();
    let keys = |v: &Value| -> Vec<String> { v.entries().iter().map(|e| e.0.clone()).collect() };
    let props = schema.get("properties").unwrap();
    assert_eq!(keys(&v), keys(props));
    let row = props.get("ions").unwrap().get("items").unwrap();
    let ions = v.get("ions").unwrap().arr();
    assert_eq!(keys(&ions[0]), keys(row.get("properties").unwrap()));
    assert_eq!(ions.len(), 3);
    let csv = ok(&["spectrum", "ions", &f, "--format", "csv"]);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(
        lines[0],
        "mz,intensity,rel_pct,scans,share_pct,rsd_pct,charge,mono_mz,isotope"
    );
    assert_eq!(lines[1], "300.10001,1000,100,20,100,0,1,300.10001,0");
    assert_eq!(lines[2], "301.10336,160,16,20,100,0,1,300.10001,1");
    assert!(
        lines[3].starts_with("450.20001,25,2.5,10,50,102.6,,,"),
        "{csv}"
    );
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_bad_request_has_its_exit_code() {
    let (d, f) = mzml("ions_exit");
    let code = |a: &[&str]| run(&[&["spectrum", "ions"], a].concat()).code;
    assert_eq!(code(&[]), 2);
    assert_eq!(code(&[&f, "--rt", "1"]), 2);
    assert_eq!(code(&[&f, "--min-rel", "x"]), 2);
    assert_eq!(code(&[&f, "--min-rel", "200"]), 2);
    assert_eq!(code(&["missing.mzML"]), 4);
    assert_eq!(code(&[&f, "--rt", "50,60"]), 5);
    std::fs::remove_dir_all(d).unwrap();
}
