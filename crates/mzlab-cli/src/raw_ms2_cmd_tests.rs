//! `raw ms2` on a synthetic mzML with two precursors: the members, summary and rows are the engine route's bytes, a precursor that matches no group
//! is exit 5 with the nearest ones, and badly asked or missing input has its exit code.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::extract::tests::{dir, page_routes, run};
use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::routes::Query;

/// 100 cycles of an MS1 scan and two product-ion scans (precursors 250.3 and 320.1); the first precursor's product 232.3 rises at 3.0 min.
fn two_precursors(tag: &str) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "r".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(300).unwrap();
    let mut k = 0;
    for i in 0..100 {
        let rt = 2.0 + i as f64 * 0.02;
        let h = (30.0 * (-((rt - 3.0) / 0.1f64).powi(2) / 2.0).exp()).round() * 200.0;
        for (level, prec, mz, y) in [
            (1, None, vec![250.3], vec![h as f32 * 2.0]),
            (2, Some(250.3), vec![232.3], vec![h as f32]),
            (2, Some(320.1), vec![302.1], vec![400.0]),
        ] {
            let s = Spectrum {
                index: k,
                id: format!("scan={}", k + 1),
                level,
                rt: rt + 0.005 * level as f64,
                polarity: 1,
                precursor: prec,
                mz,
                intensity: y,
                ..Default::default()
            };
            w.spectrum(&s).unwrap();
            k += 1;
        }
    }
    w.close_spectra().unwrap();
    let f = d.join("a.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

fn json(o: &crate::Outcome) -> Value {
    parse(&o.stdout).unwrap_or_else(|e| panic!("{e:?}: {}", String::from_utf8_lossy(&o.stdout)))
}

#[test]
fn list_spectrum_and_xic_print_the_bytes_of_the_route() {
    let (d, f) = two_precursors("ms2route");
    for (args, query) in [
        (vec!["list"], "op=list"),
        (
            vec![
                "spectrum",
                "--precursor",
                "250.3",
                "--rt",
                "2.8,3.2",
                "--top",
                "3",
            ],
            "op=spectrum&precursor=250.3&rt=2.8,3.2&top=3",
        ),
        (
            vec![
                "xic",
                "--precursor",
                "250.3",
                "--product",
                "232.3,302.1",
                "--rt",
                "2.8,3.2",
            ],
            "op=xic&precursor=250.3&product=232.3,302.1&rt=2.8,3.2",
        ),
        (
            "xic --precursor 250.3 --product 232.3 --rt 2.8,3.2 --ion 250.4 --points"
                .split(' ')
                .collect(),
            "op=xic&precursor=250.3&product=232.3&rt=2.8,3.2&ion=250.4&points=1",
        ),
    ] {
        let mut a = vec!["raw", "ms2", args[0], &f];
        a.extend(&args[1..]);
        let o = run(&a);
        assert_eq!(o.code, 0, "{}", o.stderr);
        let out = String::from_utf8(o.stdout.clone()).unwrap();
        assert!(out.starts_with("{\"schema\":\"raw-ms2/1\""));
        let route = page_routes(&f)
            .raw_ms2_route(&Query::parse(query))
            .unwrap()
            .unwrap();
        let members = &route[1..route.find(",\"summary\":{").unwrap()];
        assert!(out.contains(members), "{route}\n{out}");
        let body = &route[route.find("\"rows\":[").unwrap() + 8..route.len() - 2];
        for row in body.split(",{\"").filter(|r| !r.is_empty()) {
            let tail = &row[row.find(',').unwrap()..];
            assert!(out.contains(tail), "{row}\n{out}");
        }
    }
    let v = json(&run(&["raw", "ms2", "list", &f]));
    assert_eq!(v.get("rows").unwrap().arr().len(), 2);
    let x = json(&run(&[
        "raw",
        "ms2",
        "xic",
        &f,
        "--precursor",
        "250.3",
        "--product",
        "232.3",
        "--rt",
        "2.8,3.2",
    ]));
    let r = &x.get("rows").unwrap().arr()[0];
    assert!(
        r.get("r_to_precursor").unwrap().f64().unwrap() > 0.95,
        "{r:?}"
    );
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_exit_codes_are_pinned() {
    let (d, f) = two_precursors("ms2exit");
    let o = run(&["raw", "ms2", "spectrum", &f, "--precursor", "400"]);
    assert_eq!(o.code, 5, "{}", o.stderr);
    let e = json(&o);
    assert_eq!(
        e.get("error_key").unwrap().str(),
        Some("err.raw.ms2.precursor")
    );
    assert_eq!(
        e.get("params").unwrap().get("nearest").unwrap().str(),
        Some("320.1, 250.3")
    );
    for bad in [
        vec!["raw", "ms2", "nope", &f],
        vec!["raw", "ms2", "list"],
        vec!["raw", "ms2", "spectrum", &f],
        vec!["raw", "ms2", "list", &f, "--tol", "0.5", "--ppm", "5"],
        vec![
            "raw",
            "ms2",
            "xic",
            &f,
            "--precursor",
            "250.3",
            "--product",
            "232.3",
        ],
        vec!["raw", "ms2", "list", &f, "--polarity", "x"],
    ] {
        assert_eq!(run(&bad).code, 2, "{bad:?}");
    }
    assert_eq!(run(&["raw", "ms2", "list", "/no/such/file.mzML"]).code, 4);
    let plan = json(&run(&["raw", "ms2", "list", &f, "--dry-run"]));
    assert_eq!(plan.get("schema").unwrap().str(), Some("raw-plan/1"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn find_lists_the_scans_with_the_fragment_and_the_loss() {
    let (d, f) = two_precursors("ms2find");
    let first = run(&[
        "raw",
        "ms2",
        "find",
        &f,
        "--product",
        "232.3",
        "--loss",
        "18",
        "--rt",
        "2.8,3.2",
    ]);
    let v_out = first.stdout.clone();
    let v = json(&first);
    assert_eq!(
        v.get("query").unwrap().get("op").unwrap().str(),
        Some("find")
    );
    // the members and the rows are the route's bytes
    let out = String::from_utf8(v_out).unwrap();
    let route = page_routes(&f)
        .raw_ms2_route(&Query::parse(
            "op=find&frag=232.3&loss=18&rt=2.8,3.2&limit=0",
        ))
        .unwrap()
        .unwrap();
    assert!(out.contains(&route[1..route.find(",\"summary\":{").unwrap()]));
    let rows = v.get("rows").unwrap().arr();
    assert!(!rows.is_empty() && rows.len() <= 50, "{rows:?}");
    // 250.3 - 232.3 = 18.0: the fragment and the water loss are the same peak
    let hits = rows[0].get("hits").unwrap().arr();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[1].get("kind").unwrap().str(), Some("loss"));
    assert_eq!(rows[0].get("precursor_mz").unwrap().f64(), Some(250.3));
    // a share the weak scans do not reach
    let all = json(&run(&[
        "raw",
        "ms2",
        "find",
        &f,
        "--product",
        "232.3",
        "--set",
        "min_rel=0",
        "--limit",
        "5",
    ]));
    assert!(all.get("n_total").unwrap().f64().unwrap() >= rows.len() as f64);
    assert_eq!(all.get("rows").unwrap().arr().len(), 5);
    assert_eq!(all.get("truncated").unwrap().bool(), Some(true));
    // nothing to look for, or a target that is not a number: usage
    for bad in [
        vec!["raw", "ms2", "find", &f],
        vec!["raw", "ms2", "find", &f, "--product", "x?"],
        vec![
            "raw",
            "ms2",
            "find",
            &f,
            "--loss",
            "5",
            "--set",
            "min_rel=200",
        ],
    ] {
        assert_eq!(run(&bad).code, 2, "{bad:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn find_reads_formulas_as_the_numbers_of_the_search_box() {
    let (d, f) = two_precursors("ms2findf");
    let by = |loss: &str| {
        let o = run(&["raw", "ms2", "find", &f, "--loss", loss, "--rt", "2.8,3.2"]);
        assert_eq!(o.code, 0);
        String::from_utf8(o.stdout).unwrap()
    };
    // H2O = 18.01056 Da (the search box turns `nl H2O` into the same number)
    let (a, b) = (by("H2O"), by("18.01056"));
    assert_eq!(a.replace("H2O", "18.01056"), b.replace("H2O", "18.01056"));
    assert!(json_rows(&a) > 0);
    let _ = std::fs::remove_dir_all(d);
}

fn json_rows(out: &str) -> usize {
    parse(out.as_bytes())
        .ok()
        .and_then(|v| v.get("rows").map(|r| r.arr().len()))
        .unwrap_or(0)
}

#[test]
fn find_over_several_files_is_the_single_calls_one_after_the_other() {
    let (d, a) = two_precursors("ms2findn");
    let b = d.join("b.mzML");
    std::fs::copy(&a, &b).unwrap();
    let b = b.to_string_lossy().into_owned();
    let ask = |files: &[&str]| {
        let mut w = vec!["raw", "ms2", "find"];
        w.extend(files);
        w.extend([
            "--product",
            "232.3",
            "--set",
            "min_rel=0",
            "--limit",
            "1000",
        ]);
        let o = run(&w);
        (o.code, json(&o))
    };
    let (ca, va) = ask(&[&a]);
    let (cb, vb) = ask(&[&b]);
    let (cn, vn) = ask(&[&a, &b]);
    assert_eq!((ca, cb, cn), (0, 0, 0));
    let text = |v: &Value, k: &str| {
        v.get(k)
            .unwrap()
            .arr()
            .iter()
            .map(|x| format!("{x:?}"))
            .collect::<Vec<_>>()
    };
    for k in ["files", "summary", "rows"] {
        assert_eq!(text(&vn, k), [text(&va, k), text(&vb, k)].concat(), "{k}");
    }
    let n = |v: &Value| v.get("n_total").unwrap().f64().unwrap();
    assert_eq!(n(&vn), n(&va) + n(&vb));
    assert!(n(&va) > 0.0);
    // the other operations take one file
    assert_eq!(run(&["raw", "ms2", "list", &a, &b]).code, 2);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn checks_prints_the_bytes_of_the_checks_route() {
    let (d, f) = two_precursors("ms2checks");
    let o = run(&[
        "raw",
        "ms2",
        "checks",
        &f,
        "--precursor",
        "250.3",
        "--rt",
        "2.8,3.2",
        "--ppm",
        "5",
        "--formula",
        "C10H15N2O",
        "--at",
        "3.01",
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let out = String::from_utf8(o.stdout).unwrap();
    let route = page_routes(&f)
        .raw_checks_route(&Query::parse(
            "precursor=250.3&rt=2.8,3.2&ppm=5&formula=C10H15N2O&at=3.01",
        ))
        .unwrap()
        .unwrap();
    let members = &route[1..route.find(",\"summary\":{").unwrap()];
    assert!(out.contains(members), "{route}\n{out}");
    let row = &route[route.find("\"rows\":[").unwrap() + 9..route.len() - 2];
    assert!(out.contains(row), "{row}\n{out}");
    assert!(out.contains("\"op\":\"checks\""));
    let _ = d;
}

/// A flag that only another operation reads is refused, never ignored.
#[test]
fn a_flag_of_another_operation_is_refused_and_a_trace_needs_its_window() {
    let (d, f) = two_precursors("ms2flags");
    for (args, said) in [
        (
            vec!["list", "--top", "5"],
            "--top is for raw ms2 spectrum, not list",
        ),
        (
            vec!["spectrum", "--precursor", "250.3", "--da", "0.3"],
            "--da is for raw ms2 xic, not spectrum",
        ),
        (
            vec!["spectrum", "--precursor", "250.3", "--points"],
            "--points is for raw ms2 xic, not spectrum",
        ),
        (
            vec!["checks", "--precursor", "250.3", "--loss", "18"],
            "--loss is for raw ms2 find, not checks",
        ),
        (
            vec!["find", "--product", "232.3", "--ce", "30"],
            "--ce is for raw ms2 spectrum, not find",
        ),
        (
            vec!["xic", "--precursor", "250.3", "--product", "232.3"],
            "raw ms2 xic needs --rt A,B",
        ),
    ] {
        let mut a = vec!["raw", "ms2", args[0], f.as_str()];
        a.extend(&args[1..]);
        let o = run(&a);
        assert_eq!(o.code, 2, "{args:?}");
        assert!(o.stderr.contains(said), "{args:?}: {}", o.stderr);
        // the site refuses the same question with this key
        let window = said.contains("needs --rt");
        assert_eq!(o.stderr.contains("err.raw.xic.param"), window, "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
