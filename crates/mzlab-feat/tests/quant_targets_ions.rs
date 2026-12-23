//! The opt-in ion scale of `quant.targets` (`ions`): synthetic files whose ion quantum is known (one ion = `Q` cps, so a point accumulates ions for
//! 1 / `Q` seconds), every scan type with the method values that give the same time, the data estimate where the method says nothing, one factor per file
//! and per polarity, and the bytes of the table and the log without the opt-in.

use mzlab_core::idxread::Index;
use mzlab_core::json::{parse, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{plan, run, Outcome, HEADER, HEADER_IONS};

/// Cps of one ion in the positive scans and in the negative ones.
const Q_POS: f64 = 200.0;
const Q_NEG: f64 = 100.0;

/// Five ions a scan over ten scans (RT 3.0 to 3.45 min), nothing else.
fn ions(i: usize) -> f64 {
    if (40..50).contains(&i) {
        5.0
    } else {
        0.0
    }
}

/// 200 scans every 0.05 min with a `filter`; m/z 150.3 holds one ion every scan (the quantum), 250.3 the peak. With `neg`, a negative scan follows
/// each positive one whose ions are `Q_NEG` cps.
fn index_of(filter: &str, neg: bool) -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "r".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(if neg { 400 } else { 200 }).unwrap();
    let mut k = 0;
    for i in 0..200 {
        for (pol, q) in [(1i8, Q_POS), (-1, Q_NEG)] {
            if pol < 0 && !neg {
                continue;
            }
            let s = Spectrum {
                index: k,
                id: format!("scan={}", k + 1),
                level: 1,
                rt: 1.0 + i as f64 * 0.05 + if pol < 0 { 0.01 } else { 0.0 },
                polarity: pol,
                filter: filter.into(),
                mz: vec![150.3, 250.3],
                intensity: vec![q as f32, (ions(i) * q) as f32],
                ..Default::default()
            };
            w.spectrum(&s).unwrap();
            k += 1;
        }
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = prepare(&mut src, b.len() as u64, "r.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &b, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn params(list: &[(&str, &str)]) -> Vec<(String, Value)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), Value::Str(v.to_string())))
        .collect()
}

const TARGETS: &str = "id,mz,rt_min,rt_max,polarity\nion,250.3,2.5,4.0,+\n";

fn go(files: &[(&str, &str, bool)], targets: &str, p: &[(&str, &str)]) -> Outcome {
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let mut open = |k: usize| Ok(index_of(files[k].1, files[k].2));
    run(&mut open, &names, targets.as_bytes(), &params(p)).unwrap()
}

/// The cells of the data rows of the table by header name.
fn table(o: &Outcome) -> Vec<std::collections::BTreeMap<String, String>> {
    let mut l = o.csv.lines();
    let head: Vec<&str> = l.next().unwrap().split(',').collect();
    l.map(|r| {
        head.iter()
            .zip(r.split(','))
            .map(|(h, v)| (h.to_string(), v.to_string()))
            .collect()
    })
    .collect()
}

fn num(r: &std::collections::BTreeMap<String, String>, k: &str) -> f64 {
    r[k].parse().unwrap_or_else(|_| panic!("{k}: {:?}", r[k]))
}

/// A scan type, its method values and the source the factor must name.
type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);

/// Every scan type with the method values that give 1 / `Q_POS` seconds a point (a fill time gives none): the factor is the method's and the ions are the quantum's.
#[test]
fn each_scan_type_gives_the_factor_of_its_method_values() {
    let cases: [Case; 5] = [
        ("ems", &[("fill_ms", "9")], "data"),
        ("epi", &[("fill_ms", "9")], "data"),
        ("sim", &[("dwell_ms", "5")], "method"),
        // 5 s over 100 Da in steps of 0.1 Da: 1000 steps of 5 ms
        (
            "q1",
            &[
                ("scan_s", "5"),
                ("step_da", "0.1"),
                ("mass_lo", "100"),
                ("mass_hi", "200"),
            ],
            "method",
        ),
        // no method value: the data estimate 1 / quantum says the same time
        ("other", &[], "data"),
    ];
    let plain = go(&[("a.mzML", "", false)], TARGETS, &[]);
    let base = &table(&plain)[0];
    for (kind, facts, source) in cases {
        let mut p = vec![("ions", "true"), ("scan_type", kind)];
        p.extend_from_slice(facts);
        let o = go(&[("a.mzML", "", false)], TARGETS, &p);
        let r = &table(&o)[0];
        assert_eq!(r["ion_scan_type"], kind);
        assert_eq!(r["ion_source"], source, "{kind}");
        assert_eq!(num(r, "ions_per_cps"), 0.005, "{kind}");
        // the cps columns are the plain run's, and the height is five ions
        assert_eq!(num(r, "height"), num(base, "height"), "{kind}");
        assert_eq!(num(r, "height_ions"), 5.0, "{kind}");
        // ions in the peak = the area / the cycle (3 s) x the time of a point
        assert_eq!(
            num(r, "area_ions"),
            (num(r, "area") / 3.0 * 0.005 * 1000.0).round() / 1000.0,
            "{kind}"
        );
        assert!(
            num(r, "area_ions") > 40.0 && num(r, "area_ions") < 55.0,
            "{kind}"
        );
        assert!(num(r, "sn_ions") > 0.0, "{kind}: {r:?}");
        assert!(o.log.contains("\"ions\":true"), "{kind}");
    }
}

/// A method time that is not the data's scales the ions and is shown against the data estimate; the cps stay.
#[test]
fn a_method_time_twice_the_data_one_doubles_the_ions_and_says_it_disagrees() {
    let a = go(
        &[("a.mzML", "", false)],
        TARGETS,
        &[("ions", "true"), ("scan_type", "sim"), ("dwell_ms", "5")],
    );
    let b = go(
        &[("a.mzML", "", false)],
        TARGETS,
        &[("ions", "true"), ("scan_type", "sim"), ("dwell_ms", "10")],
    );
    let (ra, rb) = (&table(&a)[0], &table(&b)[0]);
    assert_eq!(num(rb, "height_ions"), 2.0 * num(ra, "height_ions"));
    assert_eq!(num(rb, "area_ions"), 2.0 * num(ra, "area_ions"));
    assert_eq!(ra["area"], rb["area"]);
    let log = parse(b.log.as_bytes()).unwrap();
    let s = &log.get("files").unwrap().arr()[0]
        .get("ion_scale")
        .unwrap()
        .arr()[0];
    let f = s.get("ion_scale").unwrap();
    assert_eq!(f.get("ratio").unwrap().f64(), Some(2.0));
    assert_eq!(f.get("agree"), Some(&Value::Bool(false)));
}

/// Each file has its own factor (here one ion = 200 cps in one file and 100 cps in the other), and each polarity of a file its own.
#[test]
fn every_file_and_polarity_has_its_own_factor_and_the_log_names_it() {
    let targets = "id,mz,rt_min,rt_max,polarity\npos,250.3,2.5,4.0,+\nneg,250.3,2.5,4.0,-\n";
    let o = go(
        &[("a.mzML", "", true), ("b.mzML", "", false)],
        targets,
        &[("ions", "true")],
    );
    let t = table(&o);
    let at = |file: &str, id: &str| {
        t.iter()
            .find(|r| r["file"] == file && r["id"] == id)
            .unwrap()
    };
    assert_eq!(num(at("a.mzML", "pos"), "ions_per_cps"), 0.005);
    assert_eq!(num(at("a.mzML", "neg"), "ions_per_cps"), 0.01);
    assert_eq!(num(at("b.mzML", "pos"), "ions_per_cps"), 0.005);
    // a file with no negative scan: the row says no_scans, the factor column stays empty and the log says why
    assert_eq!(at("b.mzML", "neg")["flag"], "no_scans");
    assert_eq!(at("b.mzML", "neg")["area_ions"], "");
    let log = parse(o.log.as_bytes()).unwrap();
    let files = log.get("files").unwrap().arr();
    let pols: Vec<_> = files[0]
        .get("ion_scale")
        .unwrap()
        .arr()
        .iter()
        .map(|g| g.get("polarity").unwrap().str().unwrap())
        .collect();
    assert_eq!(pols, ["+", "-"]);
    let choice = files[0].get("ion_scale").unwrap().arr()[1]
        .get("ion_scale_choice")
        .unwrap();
    assert_eq!(choice.get("scan_type").unwrap().str(), Some("other"));
    assert!(log
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .any(|c| { c.get("key").unwrap().str() == Some("ion_scale") }));
}

/// SIM is read from the filter of the scans and not asked; a file with no factor at all says so.
#[test]
fn the_scan_type_is_read_from_the_scans_and_a_missing_factor_is_a_warning() {
    let o = go(
        &[("a.mzML", "+ SIM ms [250.0-251.0]", false)],
        TARGETS,
        &[("ions", "true")],
    );
    let r = &table(&o)[0];
    assert_eq!(r["ion_scan_type"], "sim");
    assert_eq!(r["ion_source"], "data");
    let log = parse(o.log.as_bytes()).unwrap();
    let g = &log.get("files").unwrap().arr()[0]
        .get("ion_scale")
        .unwrap()
        .arr()[0];
    let c = g.get("ion_scale_choice").unwrap();
    assert_eq!(
        c.get("scan_type_from").unwrap().str(),
        Some("the scans of the level")
    );
    assert!(c
        .get("evidence")
        .unwrap()
        .str()
        .unwrap()
        .contains("no dwell_ms"));
    // continuous data (no ion quantum) and no method value: no factor, the columns stay empty, never filled
    let w = {
        let mut open = |_k: usize| Ok(continuous());
        run(
            &mut open,
            &["c.mzML".to_string()],
            TARGETS.as_bytes(),
            &params(&[("ions", "true")]),
        )
        .unwrap()
    };
    let r = &table(&w)[0];
    assert_eq!(
        (r["area_ions"].as_str(), r["ions_per_cps"].as_str()),
        ("", "")
    );
    assert!(w
        .warnings
        .iter()
        .any(|k| k == "warn.quant.targets.noIonScale"));
}

/// 200 scans of non-integer multiples of no common step: the ion quantum is not accepted.
fn continuous() -> Index<Vec<u8>> {
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "r".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(200).unwrap();
    for i in 0..200usize {
        let y = 1000.0
            + ((i * 7919) % 1013) as f32 * 1.37
            + if (40..50).contains(&i) { 5000.0 } else { 0.0 };
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt: 1.0 + i as f64 * 0.05,
            polarity: 1,
            mz: vec![250.3],
            intensity: vec![y],
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let b = w.finish().unwrap();
    let mut src = b.clone();
    let p = prepare(&mut src, b.len() as u64, "c.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &b, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

/// Without the opt-in the table and the log are the bytes they were; with it every old byte is kept and the new cells come last.
#[test]
fn without_ions_the_bytes_are_unchanged_and_with_it_the_old_columns_stay() {
    let off = go(&[("a.mzML", "", false)], TARGETS, &[]);
    assert!(off.csv.starts_with(HEADER) && !off.csv.contains("area_ions"));
    assert!(!off.log.contains("ion_scale") && !off.log.contains("\"ions\""));
    let on = go(&[("a.mzML", "", false)], TARGETS, &[("ions", "true")]);
    assert_eq!(
        on.csv.lines().next().unwrap(),
        format!("{HEADER},{HEADER_IONS}")
    );
    for (a, b) in off.csv.lines().zip(on.csv.lines()) {
        assert!(b.starts_with(a), "{a} / {b}");
    }
    let j = parse(on.json().as_bytes()).unwrap();
    let r = &j.get("rows").unwrap().arr()[0];
    assert_eq!(r.get("ion_scan_type").unwrap().str(), Some("other"));
    assert!(r.get("area_ions").unwrap().f64().is_some());
    // `--ions` is also in the plan, with the method values given
    let p = plan(
        &["a.mzML".into()],
        TARGETS.as_bytes(),
        &params(&[("ions", "true"), ("scan_type", "sim"), ("dwell_ms", "5")]),
    )
    .unwrap();
    assert!(p.contains("\"ions\":true,\"scan_type\":\"sim\",\"fill_ms\":null,\"dwell_ms\":5"));
}

/// A scan type or a method value without the opt-in is refused, a bad value is a parameter error, and the step defaults (0, auto) are no value.
#[test]
fn a_method_value_without_ions_is_refused_and_the_defaults_are_not_values() {
    let key = |p: &[(&str, &str)]| {
        plan(&["a".into()], TARGETS.as_bytes(), &params(p))
            .unwrap_err()
            .key
    };
    assert_eq!(key(&[("scan_type", "sim")]), "err.quant.targets.needsIons");
    assert_eq!(key(&[("fill_ms", "5")]), "err.quant.targets.needsIons");
    assert_eq!(
        key(&[("ions", "true"), ("scan_type", "x")]),
        "err.quant.targets.param"
    );
    assert_eq!(
        key(&[("ions", "true"), ("fill_ms", "-1")]),
        "err.quant.targets.param"
    );
    assert_eq!(key(&[("ions", "maybe")]), "err.quant.targets.param");
    assert!(plan(
        &["a".into()],
        TARGETS.as_bytes(),
        &params(&[
            ("ions", "false"),
            ("scan_type", "auto"),
            ("fill_ms", "0"),
            ("mass_hi", "0")
        ])
    )
    .is_ok());
}
