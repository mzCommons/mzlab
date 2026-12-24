//! `quant.kinetics@1` with `products`: a synthetic parent (k1 0.04 and 0.02 per minute in two series) and a product that forms from it and decays
//! (k2 0.012 and 0.008); the fit gives k2 back, and the default document has none of the new keys.

use super::kinetics::kinetics_text;
use mzlab_core::json::{parse, Value};

const TIMES: [f64; 8] = [2.0, 5.0, 10.0, 20.0, 30.0, 45.0, 60.0, 90.0];
const SERIES: [(&str, f64, f64); 2] = [("Fe", 0.04, 0.012), ("Cu", 0.02, 0.008)];

fn inputs() -> (String, Vec<u8>) {
    let mut a = "file,id,area\n".to_string();
    let mut files = Vec::new();
    for (c, k1, k2) in SERIES {
        for t in TIMES {
            let n = format!("{c}_t{}.mzML", t as i64);
            let prod = 1.0e6 * k1 / (k2 - k1) * ((-k1 * t).exp() - (-k2 * t).exp());
            a += &format!("{n},parent,{}\n{n},prod,{prod}\n", 1.0e6 * (-k1 * t).exp());
            files.push((n, String::new(), String::new()));
        }
    }
    (
        a,
        mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files)).into_bytes(),
    )
}

fn run(p: &str) -> Result<Value, String> {
    let (a, s) = inputs();
    let params = match parse(p.as_bytes()).unwrap() {
        Value::Obj(o) => o,
        _ => unreachable!(),
    };
    let r = kinetics_text(&params, a.as_bytes(), &s, b"").map_err(|e| e.key.to_string())?;
    Ok(parse(r.0.as_bytes()).unwrap())
}

fn fit<'a>(doc: &'a Value, id: &str, series: &str) -> &'a Value {
    doc.get("fits")
        .unwrap()
        .arr()
        .iter()
        .find(|f| {
            f.get("id").unwrap().str() == Some(id) && f.get("series").unwrap().str() == Some(series)
        })
        .unwrap()
}

#[test]
fn k2_is_fitted_from_the_parent_k_of_the_same_series() {
    let doc = run(r#"{"products":"prod","parent":"parent","use_t0":false}"#).unwrap();
    for (c, k1, k2) in SERIES {
        let f = fit(&doc, "prod", c);
        assert_eq!(f.get("model").unwrap().str(), Some("formation_decay"));
        assert_eq!(f.get("k1_source").unwrap().str(), Some("parent:parent"));
        let got = f.get("k2").unwrap().f64().unwrap();
        assert!((got - k2).abs() / k2 < 0.03, "{c} k2 {got}");
        assert!((f.get("k1").unwrap().f64().unwrap() - k1).abs() / k1 < 0.02);
        let ci = f.get("k2_ci").unwrap().arr();
        assert!(ci[0].f64().unwrap() <= got && got <= ci[1].f64().unwrap());
        assert!(fit(&doc, "parent", c).get("model").is_none());
    }
    let logged = doc
        .get("choices")
        .unwrap()
        .arr()
        .iter()
        .filter(|c| c.get("key").unwrap().str() == Some("model"))
        .count();
    assert_eq!(logged, 2);
}

#[test]
fn a_given_k1_replaces_the_parent_and_ids_do_not_hide_the_parent() {
    let doc = run(r#"{"ids":"prod","products":"prod","k1":0.04,"use_t0":false}"#).unwrap();
    let f = fit(&doc, "prod", "Fe");
    assert_eq!(f.get("k1_source").unwrap().str(), Some("given"));
    assert!((f.get("k2").unwrap().f64().unwrap() - 0.012).abs() < 0.0005);
    let doc = run(r#"{"ids":"prod","products":"prod","parent":"parent","use_t0":false}"#).unwrap();
    assert!(fit(&doc, "prod", "Cu").get("k2").is_some());
}

#[test]
fn the_default_document_has_no_formation_keys_and_bad_settings_are_param_errors() {
    let doc = run("{}").unwrap();
    assert!(doc.get("params").unwrap().get("products").is_none());
    assert!(doc
        .get("fits")
        .unwrap()
        .arr()
        .iter()
        .all(|f| f.get("model").is_none()));
    assert_eq!(
        run(r#"{"products":"prod"}"#).unwrap_err(),
        "err.flow.kinetics.param"
    );
    assert_eq!(
        run(r#"{"products":"prod","parent":"prod"}"#).unwrap_err(),
        "err.flow.kinetics.param"
    );
    let doc = run(r#"{"products":"prod","parent":"ghost","use_t0":false}"#).unwrap();
    assert_eq!(
        fit(&doc, "prod", "Fe").get("error").unwrap().str(),
        Some("no_parent_k")
    );
}

/// A series from 1440 min on (#6943): the parent had `A` null and the product k2 0.028, both called reliable.
#[test]
fn a_late_series_gives_its_constants_and_a_warning() {
    let times = [0.0, 5.0, 10.0, 20.0, 60.0];
    let (k1, k2) = (0.6_f64, 0.2_f64);
    let mut a = "file,id,area\n".to_string();
    let mut cs = Vec::new();
    for (i, t) in times.iter().enumerate() {
        let n = format!("s{i}.mzML");
        let prod = 1.0e5 * k1 / (k2 - k1) * ((-k1 * t).exp() - (-k2 * t).exp());
        a += &format!("{n},parent,{}\n{n},prod,{prod}\n", 1.0e5 * (-k1 * t).exp());
        let mut c = mzlab_core::samples::Sample::new(&n, "", i as u32 + 1);
        c.series = "A".into();
        c.set_time(Some(1440.0 + t), "min");
        cs.push(c);
    }
    let samples = mzlab_core::samples::to_json(&cs).into_bytes();
    let p = parse(br#"{"products":"prod","parent":"parent"}"#).unwrap();
    let (text, warnings) = kinetics_text(p.entries(), a.as_bytes(), &samples, b"").unwrap();
    assert!(warnings.contains(&"warn.flow.kinetics.lateStart".to_string()));
    let doc = parse(text.as_bytes()).unwrap();
    let n = |id: &str, k: &str| fit(&doc, id, "A").get(k).unwrap().f64().unwrap();
    assert!((n("parent", "A") / 1.0e5 - 1.0).abs() < 1e-3);
    assert!((n("prod", "k2") / k2 - 1.0).abs() < 0.03 && n("prod", "r2") > 0.999);
    assert_eq!(
        (n("parent", "t_zero"), n("prod", "t_zero")),
        (1440.0, 1440.0)
    );
}

/// Two series where the product falls inside the times (k2 near k1) and one where it does not decay: the ratios follow from the constants.
#[test]
fn the_time_of_the_maximum_is_given_over_the_half_life_of_the_parent_and_over_the_series() {
    let n = |v: &Value, k: &str| v.get(k).unwrap().f64().unwrap();
    let doc = run(r#"{"products":"prod;prod","parent":"parent","use_t0":false}"#).unwrap();
    for (c, k1, k2) in SERIES {
        let f = fit(&doc, "prod", c);
        let half = 2.0_f64.ln() / k1;
        let want = (k2 / k1 as f64).ln() / (k2 - k1) / half;
        assert!((n(f, "parent_half_life") / half - 1.0).abs() < 0.02);
        assert!(
            (n(f, "tmax_over_half_life") / want - 1.0).abs() < 0.03,
            "{c}"
        );
        assert_eq!(f.get("still_rising").unwrap().bool(), Some(false));
        let shown = n(f, "t_max") / n(f, "parent_half_life");
        assert!((n(f, "tmax_over_half_life") - shown).abs() < 1e-12);
    }
    let all = doc.get("products").unwrap().arr();
    assert_eq!(all.len(), 1, "a product named twice is one entry");
    let r = all[0].get("tmax_over_half_life").unwrap();
    let (fe, cu) = (
        n(fit(&doc, "prod", "Fe"), "tmax_over_half_life"),
        n(fit(&doc, "prod", "Cu"), "tmax_over_half_life"),
    );
    assert_eq!(
        (n(&all[0], "n_series"), n(r, "n"), n(r, "n_still_rising")),
        (2.0, 2.0, 0.0)
    );
    assert!((n(r, "median") - 0.5 * (fe + cu)).abs() < 1e-12);
    assert_eq!((n(r, "min"), n(r, "max")), (fe.min(cu), fe.max(cu)));
    assert!(r.get("at_least").unwrap().arr().is_empty());
}

/// The last file of each series is the one at 20 min: the maxima (43 and 76 min) are not in the data yet.
#[test]
fn a_product_still_rising_at_the_last_time_is_a_lower_bound() {
    let (a, _) = inputs();
    let early = |l: &&str| {
        ["file", "_t2.", "_t5.", "_t10.", "_t20."]
            .iter()
            .any(|t| l.contains(t))
    };
    let a = a.lines().filter(early).collect::<Vec<_>>().join("\n");
    let mut files: Vec<(String, String, String)> = Vec::new();
    for (c, ..) in SERIES {
        for t in [2, 5, 10, 20] {
            files.push((format!("{c}_t{t}.mzML"), String::new(), String::new()));
        }
    }
    let s = mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files)).into_bytes();
    let p = parse(br#"{"products":"prod;ghost","parent":"parent","use_t0":false}"#).unwrap();
    let doc = kinetics_text(p.entries(), a.as_bytes(), &s, b"").unwrap().0;
    let doc = parse(doc.as_bytes()).unwrap();
    for (c, k1, _) in SERIES {
        let f = fit(&doc, "prod", c);
        assert_eq!(f.get("still_rising").unwrap().bool(), Some(true), "{c}");
        let got = f.get("tmax_over_half_life").unwrap().f64().unwrap();
        assert!(
            (got / (20.0 * k1 / 2.0_f64.ln()) - 1.0).abs() < 0.03,
            "{c} {got}"
        );
    }
    let all = doc.get("products").unwrap().arr();
    assert_eq!(
        all.len(),
        1,
        "an id with no area is not a product of the document"
    );
    let bounds = all[0]
        .get("tmax_over_half_life")
        .unwrap()
        .get("at_least")
        .unwrap();
    assert_eq!(bounds.arr().len(), 3);
}

/// A parent gone at once and a product that stays: the fit puts its maximum early, at the slow end of the grid, and that is not a maximum.
#[test]
fn a_product_on_a_plateau_is_still_rising() {
    let mut a = "file,id,area\n".to_string();
    let mut files = Vec::new();
    for t in TIMES {
        let n = format!("Fe_t{}.mzML", t as i64);
        let left = (-0.6 * t).exp();
        a += &format!(
            "{n},parent,{}\n{n},prod,{}\n",
            1.0e6 * left,
            1.0e6 * (1.0 - left)
        );
        files.push((n, String::new(), String::new()));
    }
    let s = mzlab_core::samples::to_json(&mzlab_core::samples::propose(&files)).into_bytes();
    let p = parse(br#"{"products":"prod","parent":"parent","use_t0":false}"#).unwrap();
    let doc = kinetics_text(p.entries(), a.as_bytes(), &s, b"").unwrap().0;
    let doc = parse(doc.as_bytes()).unwrap();
    // one series only: the names give it none
    let f = fit(&doc, "prod", "");
    assert!(f.get("t_max").unwrap().f64().unwrap() < 90.0);
    assert_eq!(f.get("still_rising").unwrap().bool(), Some(true));
}
