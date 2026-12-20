//! `spectrum get --deconvolve` (`specdeconv::deconvolve_text`) on a synthetic high-resolution spectrum, numbers invented: clusters of charge 1, 2 and 3 drawn
//! from the averagine of their neutral mass, a lone noise peak, and the refusals (unit resolution, unknown or bad parameter).

use mzlab_core::isogroup::{averagine_nominal, D_13C, ELECTRON_PROTON};
use mzlab_core::specdeconv::deconvolve_text;
use serde_json::Value;

/// (neutral monoisotopic mass, charge, height of the tallest peak).
const IONS: [(f64, i32, f64); 3] = [
    (523.28410, 1, 8.0e5),
    (1236.61200, 2, 5.0e5),
    (2410.05100, 3, 3.0e5),
];

fn spectrum(neg: bool) -> (Vec<f64>, Vec<f64>) {
    let mut pts = vec![(301.14159, 2.0e4)];
    for (m, z, h) in IONS {
        let pat = averagine_nominal(m, 8);
        let top = pat.iter().copied().fold(0.0, f64::max);
        for (k, a) in pat.iter().enumerate() {
            if *a >= 0.02 * top {
                let h_plus = if neg {
                    -ELECTRON_PROTON
                } else {
                    ELECTRON_PROTON
                };
                pts.push(((m + k as f64 * D_13C) / z as f64 + h_plus, h * a / top));
            }
        }
    }
    mzlab_core::sortc::slice_by(&mut pts, |a, b| a.0.total_cmp(&b.0));
    pts.into_iter().unzip()
}

fn run(extra: &str, neg: bool) -> Value {
    let (mz, y) = spectrum(neg);
    let req = format!("{{\"mz\":{mz:?},\"y\":{y:?}{extra}}}");
    serde_json::from_str(&deconvolve_text(&req).unwrap()).unwrap()
}

#[test]
fn clusters_of_charge_1_2_3_come_back_with_their_neutral_mass_within_2_ppm() {
    for neg in [false, true] {
        let v = run(if neg { ",\"polarity\":\"neg\"" } else { "" }, neg);
        let cl = v["clusters"].as_array().unwrap();
        assert_eq!(cl.len(), 3, "{v}");
        for ((m, z, _), c) in IONS.iter().zip(cl) {
            assert_eq!(c["charge"].as_i64(), Some(*z as i64), "{c}");
            let got = c["neutral_mass"].as_f64().unwrap();
            assert!(((got - m) / m * 1e6).abs() < 2.0, "{got} against {m}");
            assert!(c["score"].as_f64().unwrap() > 0.99, "{c}");
            assert!(
                c["peaks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|p| p["ppm"].as_f64().unwrap().abs() < 1.0),
                "{c}"
            );
            assert_eq!(c["peaks"][0]["step"].as_i64(), Some(0));
        }
        // the noise peak stays out, counted
        assert_eq!(v["unassigned"].as_i64(), Some(1));
        assert_eq!(v["params"][0]["name"], "max_charge");
        assert_eq!(v["params"][0]["source"], "default");
        // the polarity says whether it was asked for or left at its default
        let pol = &v["params"][4];
        assert_eq!(pol["name"], "polarity");
        assert_eq!(pol["source"], if neg { "given" } else { "default" });
    }
}

#[test]
fn every_peak_written_is_within_the_ppm_asked_for() {
    // a peak 1.3 ppm off a step is kept at the default 5 ppm and left out at 1 ppm
    let (mut mz, y) = spectrum(false);
    let i = mz
        .iter()
        .position(|m| (*m - 524.29138).abs() < 0.01)
        .unwrap();
    mz[i] += mz[i] * 1.3e-6;
    let at = |ppm: &str| {
        let req = format!("{{\"mz\":{mz:?},\"y\":{y:?}{ppm}}}");
        serde_json::from_str::<Value>(&deconvolve_text(&req).unwrap()).unwrap()
    };
    for (extra, limit) in [("", 5.0), (",\"tol_ppm\":1", 1.0)] {
        let v = at(extra);
        let ppms: Vec<f64> = v["clusters"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| c["peaks"].as_array().unwrap())
            .map(|p| p["ppm"].as_f64().unwrap().abs())
            .collect();
        assert!(ppms.iter().all(|p| *p <= limit), "{extra}: {ppms:?}");
        assert_eq!(ppms.iter().any(|p| *p > 1.0), limit > 1.0, "{extra}");
    }
}

#[test]
fn a_cap_on_the_charge_leaves_the_higher_charges_out() {
    let v = run(",\"max_charge\":2", false);
    let z: Vec<i64> = v["clusters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["charge"].as_i64().unwrap())
        .collect();
    assert!(!z.contains(&3), "{v}");
    assert_eq!(v["params"][0]["source"], "given");
}

#[test]
fn unit_resolution_and_bad_requests_are_refused_with_their_key() {
    let key = |req: &str| deconvolve_text(req).err().map(|e| e.key).unwrap_or("none");
    assert_eq!(
        key("{\"mz\":[100.1],\"y\":[1],\"mode\":\"unit\"}"),
        "err.deconv.unit"
    );
    assert_eq!(
        key("{\"mz\":[100.1],\"y\":[1],\"charge\":2}"),
        "err.deconv.param"
    );
    assert_eq!(
        key("{\"mz\":[100.1],\"y\":[1],\"max_charge\":2.5}"),
        "err.deconv.value"
    );
    assert_eq!(
        key("{\"mz\":[100.1],\"y\":[1],\"polarity\":\"up\"}"),
        "err.deconv.value"
    );
    assert_eq!(key("{\"mz\":[100.1]}"), "err.deconv.input");
    assert_eq!(key("not json"), "err.deconv.input");
}

#[test]
fn the_table_has_one_row_per_peak_and_the_citation() {
    let v = run("", false);
    let (mz, y) = spectrum(false);
    let t = deconvolve_text(&format!("{{\"mz\":{mz:?},\"y\":{y:?},\"format\":\"csv\"}}")).unwrap();
    let rows = t.lines().take_while(|l| !l.is_empty()).count() - 1;
    let peaks: usize = v["clusters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["peaks"].as_array().unwrap().len())
        .sum();
    assert_eq!(rows, peaks, "{t}");
    assert!(t.starts_with("cluster,mono_mz,charge,neutral_mass"));
    assert!(t.contains("mzLab"), "{t}");
}

#[test]
fn a_damaged_point_does_not_set_the_base_peak_and_a_wide_tolerance_is_refused() {
    // a zero m/z with a huge intensity and an absurd m/z: both left out, the pair below still makes a cluster
    let req = format!(
        "{{\"mz\":[0,100.0,{},1e9],\"y\":[1e9,100,8,1e9]}}",
        100.0 + D_13C
    );
    let v: Value = serde_json::from_str(&deconvolve_text(&req).unwrap()).unwrap();
    assert_eq!(v["n_peaks"], 2, "{v}");
    assert_eq!(v["n_clusters"], 1, "{v}");
    let wide = "{\"mz\":[100.1],\"y\":[1],\"tol_ppm\":5000}";
    assert_eq!(
        deconvolve_text(wide).err().map(|e| e.key),
        Some("err.deconv.value")
    );
}

/// A profile line drawn as a Gaussian of FWHM m / 60 000 around every peak (invented widths).
fn profile(mz: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let (mut px, mut py) = (Vec::new(), Vec::new());
    for (&m, &h) in mz.iter().zip(y) {
        let s = m / 60_000.0 / 2.3548;
        for i in -40..=40 {
            px.push(m + i as f64 * s / 4.0);
            py.push(h * (-0.5 * (i as f64 / 4.0).powi(2)).exp());
        }
    }
    (px, py)
}

#[test]
fn a_profile_line_adds_the_resolving_power_of_each_peak_and_nothing_else_changes() {
    let (mz, y) = spectrum(false);
    let (px, py) = profile(&mz, &y);
    let plain = run("", false);
    let with = run(&format!(",\"pmz\":{px:?},\"py\":{py:?}"), false);
    let rows = with["resolution"].as_array().unwrap();
    assert_eq!(rows.len(), mz.len(), "{with}");
    for r in rows {
        let got = r["r"].as_f64().unwrap();
        assert!((got - 60_000.0).abs() < 600.0, "{r}");
    }
    let mut cut = with.clone();
    cut.as_object_mut().unwrap().remove("resolution");
    assert_eq!(cut, plain);
    assert!(plain.get("resolution").is_none());
}

#[test]
fn a_profile_line_of_unequal_lengths_is_refused() {
    let (mz, y) = spectrum(false);
    let req = format!("{{\"mz\":{mz:?},\"y\":{y:?},\"pmz\":[1.0,2.0],\"py\":[1.0]}}");
    assert!(deconvolve_text(&req).is_err());
}
