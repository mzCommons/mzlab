//! `quant.kinetics@1` on a synthetic series with known rates (two conditions sharing one t0, invented injection factors): the UV reference gives the rate
//! back, the same series without it does not, and every automatic choice and warning is in the output.

use super::kinetics::{kinetics_text, prepare};
use super::kinetics_fits;
use mzlab_core::json::{parse, Value};

const TIMES: [f64; 6] = [5.0, 10.0, 20.0, 30.0, 45.0, 60.0];
/// Injection factors of the 13 files in order: t0, then the six times of each condition.
const INJ: [f64; 13] = [
    1.0, 0.93, 1.08, 0.97, 1.06, 0.91, 1.04, 1.09, 0.95, 1.02, 0.92, 1.07, 0.98,
];

fn names() -> Vec<(String, f64, f64)> {
    let mut v = vec![("t0.mzML".to_string(), 0.0, 0.0)];
    for (c, k) in [("Fe", 0.04), ("Cu", 0.015)] {
        v.extend(
            TIMES
                .iter()
                .map(|t| (format!("{c}_t{}.mzML", *t as i64), *t, k)),
        );
    }
    v
}

fn params(json: &str) -> Vec<(String, Value)> {
    match parse(json.as_bytes()).unwrap() {
        Value::Obj(o) => o,
        _ => unreachable!(),
    }
}

fn samples() -> Vec<u8> {
    let files: Vec<(String, String, String)> = names()
        .iter()
        .map(|n| (n.0.clone(), String::new(), String::new()))
        .collect();
    mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files)).into_bytes()
}

/// `(areas CSV, uv CSV)`; the parent decays at the rate of its condition, `uv_decay` makes the UV reference decay at 0.02 per minute too.
fn series(uv_decay: bool) -> (String, String) {
    let (mut a, mut u) = (
        "file,id,area,sn,state\n".to_string(),
        "file,kind,rt_apex_min,rt_lo_min,rt_hi_min,fwhm_s,height_mau,area_mau_s,snr\n".to_string(),
    );
    for (i, (n, t, k)) in names().iter().enumerate() {
        let kk = if n.starts_with("t0") { 0.04 } else { *k };
        a += &format!(
            "{n},parent,{},50,detected\n",
            1.0e6 * (-kk * t).exp() * INJ[i]
        );
        a += &format!("{n},ghost,,0,absent\n");
        let uv = 500.0 * INJ[i] * if uv_decay { (-0.02 * t).exp() } else { 1.0 };
        u += &format!("{n},narrow,4.2,4.1,4.3,6,10,{uv},90\n{n},narrow,7.7,7.6,7.8,6,3,9.5,20\n");
    }
    (a, u)
}

fn run(p: &str, uv_decay: bool, with_uv: bool) -> (Value, Vec<String>) {
    let (a, u) = series(uv_decay);
    let (text, w) = kinetics_text(
        &params(p),
        a.as_bytes(),
        &samples(),
        if with_uv { u.as_bytes() } else { b"" },
    )
    .unwrap();
    (parse(text.as_bytes()).unwrap(), w)
}

fn k_of(doc: &Value, series: &str) -> f64 {
    let fit = doc
        .get("fits")
        .unwrap()
        .arr()
        .iter()
        .find(|f| {
            f.get("id").unwrap().str() == Some("parent")
                && f.get("series").unwrap().str() == Some(series)
        })
        .unwrap();
    fit.get("k").unwrap().f64().unwrap()
}

#[test]
fn the_uv_reference_gives_the_rate_back_and_without_it_the_injection_error_stays() {
    let (with, w) = run("{}", false, true);
    let (fe, cu) = (k_of(&with, "Fe"), k_of(&with, "Cu"));
    assert!(
        (fe - 0.04).abs() / 0.04 < 0.01 && (cu - 0.015).abs() / 0.015 < 0.01,
        "{fe} {cu}"
    );
    assert!(!w.iter().any(|k| k == "warn.flow.kinetics.uvOff"));
    let (_, tight) = run(r#"{"uv_tol":5}"#, false, true);
    assert!(
        tight.iter().any(|k| k == "warn.flow.kinetics.uvOff"),
        "{tight:?}"
    );
    let (without, _) = run("{}", false, false);
    assert!(
        (k_of(&without, "Fe") - 0.04).abs() > (fe - 0.04).abs() * 5.0,
        "{}",
        k_of(&without, "Fe")
    );
    assert_eq!(
        without.get("uv").unwrap().get("wired").unwrap().bool(),
        Some(false)
    );
    // the check mode reports the factors and leaves the areas alone
    let (check, _) = run(r#"{"uv_mode":"check"}"#, false, true);
    assert_eq!(k_of(&check, "Fe"), k_of(&without, "Fe"));
    assert!(check.get("files").unwrap().arr()[1]
        .get("factor")
        .unwrap()
        .f64()
        .is_some());
}

#[test]
fn t0_joins_every_series_and_each_fit_has_an_interval_and_its_log() {
    let (doc, _) = run("{}", false, true);
    let fits = doc.get("fits").unwrap().arr();
    let parent: Vec<&Value> = fits
        .iter()
        .filter(|f| f.get("id").unwrap().str() == Some("parent"))
        .collect();
    assert_eq!(parent.len(), 2);
    assert!(parent
        .iter()
        .all(|f| f.get("n").unwrap().f64() == Some(7.0)));
    let ci = parent[0].get("k_ci").unwrap().arr();
    assert!(ci[0].f64().unwrap() <= parent[0].get("k").unwrap().f64().unwrap());
    let (off, _) = run(r#"{"use_t0":false}"#, false, true);
    assert_eq!(
        off.get("fits").unwrap().arr()[0].get("n").unwrap().f64(),
        Some(6.0)
    );
    let reason = |d: &Value| {
        d.get("files").unwrap().arr()[0]
            .get("reason")
            .unwrap()
            .str()
            .map(String::from)
    };
    assert_eq!(reason(&off).as_deref(), Some("t0_not_used"));
    assert!(doc
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .any(|c| c.get("key").unwrap().str() == Some("uv_rt")));
    assert_eq!(
        doc.get("uv").unwrap().get("rt_min").unwrap().f64(),
        Some(4.2)
    );
}

/// Two series that start from different amounts, each with its own time zero, and one time zero of neither.
#[test]
fn a_t0_of_one_series_stays_out_of_the_others() {
    let mut names = vec![("blend_t0.mzML".to_string(), 5.0e5)];
    for (c, start, k) in [("Fe", 1.0e6, 0.04), ("Cu", 2.0e5, 0.015)] {
        for t in [0.0, 5.0, 10.0, 20.0, 30.0, 60.0f64] {
            names.push((format!("{c}_t{t}.mzML"), start * (-k * t).exp()));
        }
    }
    let files: Vec<(String, String, String)> = names
        .iter()
        .map(|n| (n.0.clone(), String::new(), String::new()))
        .collect();
    let samples = mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files));
    let areas = |all: bool| {
        let rows = names.iter().filter(|n| all || n.0 != "blend_t0.mzML");
        rows.fold("file,id,area\n".to_string(), |s, (n, a)| {
            s + &format!("{n},parent,{a}\n")
        })
    };
    let run = |all: bool| {
        let (t, _) = kinetics_text(
            &params("{}"),
            areas(all).as_bytes(),
            samples.as_bytes(),
            b"",
        )
        .unwrap();
        parse(t.as_bytes()).unwrap()
    };
    let doc = run(false);
    for (c, k) in [("Fe", 0.04), ("Cu", 0.015)] {
        let got = k_of(&doc, c);
        assert!((got - k).abs() < 1e-6, "{c}: {got}");
    }
    // the time zero of no series joins both
    let n = |f: &Value| f.get("n").unwrap().f64();
    let fits = run(true);
    assert!(fits
        .get("fits")
        .unwrap()
        .arr()
        .iter()
        .all(|f| n(f) == Some(7.0)));
}

#[test]
fn an_ion_that_is_never_a_peak_is_not_fitted_and_missing_areas_follow_the_parameter() {
    let (doc, w) = run(r#"{"ids":"parent;ghost"}"#, false, true);
    let ghost = doc
        .get("fits")
        .unwrap()
        .arr()
        .iter()
        .find(|f| f.get("id").unwrap().str() == Some("ghost"))
        .unwrap();
    assert_eq!(ghost.get("error").unwrap().str(), Some("too_few_times"));
    assert!(
        w.iter().any(|k| k == "warn.flow.kinetics.notFitted")
            && w.iter().any(|k| k == "warn.flow.kinetics.missing")
    );
    let (z, _) = run(r#"{"ids":"ghost","missing":"zero"}"#, false, true);
    assert_eq!(
        z.get("fits").unwrap().arr()[0].get("error").unwrap().str(),
        Some("no_signal")
    );
}

#[test]
fn a_reference_that_decays_is_not_an_injection_check_and_the_warning_says_so() {
    let (doc, w) = run("{}", true, true);
    assert!(w.iter().any(|k| k == "warn.flow.kinetics.uvTrend"), "{w:?}");
    assert!(
        doc.get("uv")
            .unwrap()
            .get("time_spearman")
            .unwrap()
            .f64()
            .unwrap()
            < -0.8
    );
}

#[test]
fn bad_parameters_and_inputs_are_errors_with_their_keys() {
    let (a, _) = series(false);
    let err = |p: &str, a: &[u8], s: &[u8]| {
        kinetics_text(&params(p), a, s, b"")
            .unwrap_err()
            .key
            .to_string()
    };
    assert_eq!(
        err(r#"{"uv_mode":"both"}"#, a.as_bytes(), &samples()),
        "err.flow.kinetics.param"
    );
    assert_eq!(
        err(r#"{"boot":2}"#, a.as_bytes(), &samples()),
        "err.flow.kinetics.param"
    );
    assert_eq!(
        err("{}", b"file,id\nx,y\n", &samples()),
        "err.flow.kinetics.areas"
    );
    assert_eq!(
        err("{}", b"file,id,area\nZ,parent,1\n", &samples()),
        "err.flow.kinetics.samples"
    );
    let twice = format!("{a}t0.mzML,parent,3,50,detected\n");
    assert_eq!(
        err("{}", twice.as_bytes(), &samples()),
        "err.flow.kinetics.row"
    );
}

#[test]
fn the_same_inputs_give_the_same_bytes() {
    let (a, u) = series(false);
    let go = || {
        kinetics_text(&params("{}"), a.as_bytes(), &samples(), u.as_bytes())
            .unwrap()
            .0
    };
    assert_eq!(go(), go());
    assert!(go().starts_with(r#"{"format":"kinetics-series/1""#));
}

/// The table of the integrations keeps the area of the noise in a window carried to a file with no peak there (`origin` `no_peak`): not a point.
#[test]
fn a_window_without_a_peak_is_not_a_point_of_the_series() {
    let (a, _) = series(false);
    let gone = |l: &str| l.contains("_t60.mzML,parent") || l.contains("_t45.mzML,parent");
    let table = |origin: bool| -> String {
        let rows = a.lines().filter(|l| l.contains(",parent,"));
        let head = if origin {
            "file,label,area,origin\n"
        } else {
            "file,label,area,state\n"
        };
        head.to_string()
            + &rows
                .map(|l| {
                    let f: Vec<&str> = l.split(',').collect();
                    match (gone(l), origin) {
                        (true, true) => format!("{},parent,250000,no_peak\n", f[0]),
                        (true, false) => format!("{},parent,,absent\n", f[0]),
                        (false, true) => format!("{},parent,{},applied\n", f[0], f[2]),
                        (false, false) => format!("{},parent,{},detected\n", f[0], f[2]),
                    }
                })
                .collect::<String>()
    };
    let k = |t: String| {
        let (text, _) = kinetics_text(&params("{}"), t.as_bytes(), &samples(), b"").unwrap();
        k_of(&parse(text.as_bytes()).unwrap(), "Fe")
    };
    assert_eq!(k(table(true)), k(table(false)));
}

/// The text made as the page makes it: the points cut in shares of `size` series, each fitted on its own.
fn in_shares(p: &str, a: &str, size: usize) -> Result<(String, Vec<String>), String> {
    let (p, u) = (params(p), series(false).1);
    let job = || prepare(&p, a.as_bytes(), &samples(), u.as_bytes()).unwrap();
    let fits: Vec<String> = job()
        .needed()
        .chunks(size)
        .map(|c| kinetics_fits::fit_packed(&p, &kinetics_fits::pack(c), &mut |_, _| {}).unwrap())
        .collect();
    let fits = kinetics_fits::joined(&fits).map_err(|e| e.key.to_string())?;
    job().finish(fits).map_err(|e| e.key.to_string())
}

#[test]
fn fits_made_in_shares_give_the_same_text() {
    let mut a = series(false).0;
    // a second ion that reads the peaks of the parent, and one of its own
    for l in series(false).0.lines().skip(1) {
        if l.contains(",parent,") {
            a += &format!("{}\n", l.replace("parent", "twin"));
            a += &format!("{}\n", l.replace("parent", "other").replace(",5", ",7"));
        }
    }
    for l in names().iter().enumerate() {
        a += &format!("{},late,{},9,detected\n", l.1 .0, 1000 + l.0 * l.0 * 37);
    }
    for p in [
        "{}",
        r#"{"boot":50,"seed":7,"use_t0":false}"#,
        r#"{"missing":"zero","uv_mode":"check"}"#,
        r#"{"products":"late","parent":"parent","boot":50}"#,
        r#"{"products":"late;other","k1":0.03,"boot":50}"#,
    ] {
        let (u, s) = (series(false).1, samples());
        let whole = kinetics_text(&params(p), a.as_bytes(), &s, u.as_bytes()).unwrap();
        for size in [1, 3, 100] {
            assert_eq!(in_shares(p, &a, size).unwrap(), whole, "{p} {size}");
        }
    }
    let job = prepare(&params("{}"), a.as_bytes(), &samples(), b"").unwrap();
    // parent, twin, other and late in two series: the twin has the points of the parent; the ghost has none
    let n = job.needed().len();
    assert!((4..=6).contains(&n), "{n}");
}

#[test]
fn shares_that_do_not_match_the_points_are_an_error() {
    let a = series(false).0;
    let job = || prepare(&params("{}"), a.as_bytes(), &samples(), b"").unwrap();
    assert_eq!(job().finish(Vec::new()).unwrap_err().key, "error.io");
    let mut cut = kinetics_fits::pack(&job().needed());
    cut.pop();
    assert!(kinetics_fits::fit_packed(&[], &cut, &mut |_, _| {}).is_err());
    assert!(kinetics_fits::joined(&["{}".to_string()]).is_err());
}

#[test]
fn a_file_that_does_not_cover_the_window_is_not_a_zero() {
    let times = [0.0_f64, 10.0, 20.0, 30.0, 40.0];
    let files: Vec<(String, String, String)> = times
        .iter()
        .map(|t| (format!("A_t{t}.mzML"), String::new(), String::new()))
        .collect();
    let samples = mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files));
    let mut areas = "file,id,area,state\n".to_string();
    for t in times {
        areas += &if t == 40.0 {
            format!("A_t{t}.mzML,x,,na\n")
        } else {
            format!("A_t{t}.mzML,x,{},detected\n", 1000.0 * (-0.05 * t).exp())
        };
    }
    let (t, w) = kinetics_text(
        &params(r#"{"missing":"zero"}"#),
        areas.as_bytes(),
        samples.as_bytes(),
        b"",
    )
    .unwrap();
    let doc = parse(t.as_bytes()).unwrap();
    let fit = &doc.get("fits").unwrap().arr()[0];
    assert_eq!(fit.get("n").unwrap().f64(), Some(4.0));
    assert!((fit.get("k").unwrap().f64().unwrap() - 0.05).abs() < 1e-6);
    let last = doc.get("points").unwrap().arr().last().unwrap();
    assert_eq!(last.get("reason").unwrap().str(), Some("not_measured"));
    assert!(w.iter().any(|k| k == "warn.flow.kinetics.missing"), "{w:?}");
}

#[test]
fn a_name_with_a_comma_is_one_id_and_an_id_that_is_not_there_is_logged() {
    let times = [0.0_f64, 10.0, 20.0, 30.0, 40.0];
    let files: Vec<(String, String, String)> = times
        .iter()
        .map(|t| (format!("A_t{t}.mzML"), String::new(), String::new()))
        .collect();
    let samples = mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files));
    let mut areas = "file,id,area\n".to_string();
    for t in times {
        let y = 1000.0 * (-0.05 * t).exp();
        for id in ["\"2,4-D\"", "a", "b"] {
            areas += &format!("A_t{t}.mzML,{id},{y}\n");
        }
    }
    let fitted = |p: &str| -> (Vec<String>, Vec<String>) {
        let (t, _) = kinetics_text(&params(p), areas.as_bytes(), samples.as_bytes(), b"").unwrap();
        let doc = parse(t.as_bytes()).unwrap();
        let text = |v: &Value, k: &str| v.get(k).unwrap().str().unwrap().to_string();
        let ids = doc.get("fits").unwrap().arr();
        let choices = doc.get("choices").unwrap().arr();
        (
            ids.iter()
                .filter(|f| f.get("error").is_none())
                .map(|f| text(f, "id"))
                .collect(),
            choices
                .iter()
                .filter(|c| text(c, "key") == "id_not_in_areas")
                .map(|c| text(c, "value"))
                .collect(),
        )
    };
    assert_eq!(fitted(r#"{"ids":"2,4-D"}"#).0, ["2,4-D"]);
    assert_eq!(fitted(r#"{"ids":"2,4-D; b"}"#).0, ["2,4-D", "b"]);
    assert_eq!(fitted(r#"{"ids":"a,b"}"#).0, ["a", "b"]);
    assert_eq!(fitted(r#"{"ids":"a, 2,4-D,b"}"#).0, ["2,4-D", "a", "b"]);
    assert_eq!(fitted(r#"{"ids":"a;typo"}"#).1, ["typo"]);
    let (_, w) = kinetics_text(
        &params(r#"{"ids":"typo"}"#),
        areas.as_bytes(),
        samples.as_bytes(),
        b"",
    )
    .unwrap();
    assert!(
        w.iter().any(|k| k == "warn.flow.kinetics.notFitted"),
        "{w:?}"
    );
    let (t, _) = kinetics_text(
        &params(r#"{"products":"2,4-D","parent":"a"}"#),
        areas.as_bytes(),
        samples.as_bytes(),
        b"",
    )
    .unwrap();
    assert!(t.contains("\"model\":\"formation_decay\""), "{t}");
}

#[test]
fn unmeasured_numeric_placeholders_have_the_same_fit_as_empty_cells() {
    let files: Vec<_> = (0..5)
        .map(|i| (format!("A_t{}.mzML", 10 * i), String::new(), String::new()))
        .collect();
    let samples = mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files));
    for mode in ["skip", "zero"] {
        let settings = params(&format!(r#"{{"missing":"{mode}"}}"#));
        let run = |value: &str| {
            let rows = format!("file,id,area,state\nA_t0.mzML,x,100,detected\nA_t10.mzML,x,50,detected\nA_t20.mzML,x,{value},na\nA_t30.mzML,x,13,detected\nA_t40.mzML,x,6,detected\n");
            kinetics_text(&settings, rows.as_bytes(), samples.as_bytes(), b"").unwrap()
        };
        let empty = run("");
        for value in ["0", "1000000"] {
            assert_eq!(run(value), empty, "{mode}: {value}");
        }
    }
}
