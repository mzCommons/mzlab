//! `fukui-view/1` (`mzlab_chem::view`): the stored answer of the fixture that the site, the app and the CLI share, the drawn stereo in the shape, the mirror
//! image, the sum of the maps, a 3D record used as it is, and the refusals.

use mzlab_chem::view::fukui_view_json;
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../tests/dati/fukui_view.json")).unwrap()
}

fn drawn() -> Value {
    serde_json::from_str(fixture()["drawn"].as_str().unwrap()).unwrap()
}

fn view(request: &Value) -> Value {
    serde_json::from_str(&fukui_view_json(&request.to_string()).unwrap()).unwrap()
}

fn place(v: &Value, i: usize) -> [f64; 3] {
    ["x", "y", "z"].map(|k| v["atoms"][i][k].as_f64().unwrap())
}

/// Six times the volume of the first three neighbours of the center seen from it: its sign is the handedness.
fn handed(v: &Value, row: &Value) -> f64 {
    let at = |k: usize| place(v, row[k].as_u64().unwrap() as usize);
    let c = at(0);
    let [a, b, d] = [1, 2, 3].map(|k| std::array::from_fn::<f64, 3, _>(|j| at(k)[j] - c[j]));
    a[0] * (b[1] * d[2] - b[2] * d[1]) - a[1] * (b[0] * d[2] - b[2] * d[0])
        + a[2] * (b[0] * d[1] - b[1] * d[0])
}

fn total(v: &Value, key: &str) -> f64 {
    let m = &v["map"];
    let step = m["step"].as_f64().unwrap();
    let rows = m[key].as_array().unwrap();
    assert_eq!(
        rows.len() as u64,
        m["nx"].as_u64().unwrap() * m["ny"].as_u64().unwrap()
    );
    rows.iter().map(|x| x.as_f64().unwrap()).sum::<f64>() * step * step
}

#[test]
fn the_answer_of_the_fixture_is_the_stored_one() {
    let f = fixture();
    assert_eq!(
        fukui_view_json(f["drawn"].as_str().unwrap()).unwrap(),
        f["view"].as_str().unwrap()
    );
}

/// 2-Butyne tells the system maths from `libm` on Linux too: with the sine of glibc in the embedding its atoms move by up to 0.009 Å
/// (`crates/vendor/sci-form-embed`; the pentenol above moves only with the sine of macOS).
#[test]
fn the_answer_does_not_depend_on_the_maths_of_the_system() {
    let f: Value =
        serde_json::from_str(include_str!("../../../tests/dati/fukui_view_butyne.json")).unwrap();
    assert_eq!(
        fukui_view_json(f["drawn"].as_str().unwrap()).unwrap(),
        f["view"].as_str().unwrap()
    );
}

#[test]
fn the_shape_has_the_drawn_center_and_its_mirror_image_the_other_one() {
    let mut q = drawn();
    let one = view(&q);
    assert!(
        q["tetra"][5] == 1 && handed(&one, &q["tetra"]) > 0.0
            || q["tetra"][5] == 0 && handed(&one, &q["tetra"]) < 0.0
    );
    q["tetra"][5] = (1 - q["tetra"][5].as_i64().unwrap()).into();
    let other = view(&q);
    assert!(handed(&one, &q["tetra"]) * handed(&other, &q["tetra"]) < 0.0);
}

#[test]
fn the_double_bond_is_cis_or_trans_as_drawn() {
    let mut q = drawn();
    let row: Vec<usize> = q["double"].as_array().unwrap()[..4]
        .iter()
        .map(|x| x.as_u64().unwrap() as usize)
        .collect();
    let ends = |v: &Value| {
        let (p, r) = (place(v, row[2]), place(v, row[3]));
        (0..3).map(|k| (p[k] - r[k]).powi(2)).sum::<f64>().sqrt()
    };
    let trans = ends(&view(&q));
    q["double"][4] = 1.into();
    let cis = ends(&view(&q));
    assert!(trans > 3.6 && cis < 3.4, "{trans} {cis}");
}

#[test]
fn the_maps_and_the_atoms_each_sum_to_one_and_the_picture_follows_the_drawing() {
    let q = drawn();
    let v = view(&q);
    for key in ["f_plus", "f_minus"] {
        assert!(
            (total(&v, key) - 1.0).abs() < 0.01,
            "{key} {}",
            total(&v, key)
        );
        let atoms: f64 = v["atoms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a[key].as_f64().unwrap())
            .sum();
        assert!((atoms - 1.0).abs() < 2e-3, "{key} {atoms}");
    }
    let xy: Vec<f64> = q["xy"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect();
    for k in 0..2 {
        let agree: f64 = xy
            .chunks(2)
            .enumerate()
            .map(|(i, p)| p[k] * place(&v, i)[k])
            .sum();
        assert!(agree > 0.0, "axis {k}");
    }
}

#[test]
fn atoms_that_would_cover_each_other_are_set_apart_by_a_tilt() {
    // 2-acetoxybenzoic acid: seen on its widest face, a carbonyl oxygen lies on the ester oxygen (0.4 angstrom).
    let v = view(&serde_json::json!({
        "schema": "fukui-drawn/1",
        "el": [8, 6, 8, 6, 6, 6, 6, 6, 6, 8, 6, 6, 8, 1, 1, 1, 1, 1, 1, 1, 1],
        "charge": vec![0; 13],
        "bonds": [0, 1, 1, 1, 2, 2, 1, 3, 1, 3, 4, 4, 3, 8, 4, 4, 5, 4, 5, 6, 4, 6, 7, 4, 7, 8, 4, 8, 9, 1, 9, 10, 1, 10, 11, 1, 10, 12, 2, 0, 13, 1, 4, 14, 1, 5, 15, 1, 6, 16, 1, 7, 17, 1, 11, 18, 1, 11, 19, 1, 11, 20, 1],
        "xy": [0.469, -2.6725, 1.5826, -1.6676, 3.0097, -2.1295, 1.2691, -0.2007, 2.3827, 0.8043, 2.0691, 2.2711, 0.642, 2.733, -0.4715, 1.7281, -0.158, 0.2612, -1.2716, -0.7438, -2.6987, -0.2818, -3.8123, -1.2868, -3.0122, 1.185],
    }));
    let p: Vec<_> = (0..13).map(|i| place(&v, i)).collect();
    let mut near = f64::INFINITY;
    for i in 0..13 {
        for k in 0..i {
            near = near.min((p[i][0] - p[k][0]).hypot(p[i][1] - p[k][1]));
        }
    }
    assert!(near > 0.7, "{near}");
    assert!((total(&v, "f_minus") - 1.0).abs() < 0.01);
}

#[test]
fn a_3d_record_keeps_its_distances_and_the_indices_of_the_fixed_geometry() {
    let el = [8u8, 1, 1];
    let xyz = [
        [0.0, 0.0, 0.1193],
        [0.0, 0.7632, -0.4770],
        [0.0, -0.7632, -0.4770],
    ];
    for water in [false, true] {
        let v = view(&serde_json::json!({"el": el, "xyz": xyz.concat(), "water": water}));
        assert_eq!(
            (v["geometry"].as_str(), v["conformers"].as_u64()),
            (Some("file"), Some(0))
        );
        let fixed: Value =
            serde_json::from_str(&mzlab_chem::fixed::fukui_fixed_json(&el, &xyz, water).unwrap())
                .unwrap();
        for i in 0..3 {
            for key in ["f_plus", "f_zero", "f_minus"] {
                let d =
                    v["atoms"][i][key].as_f64().unwrap() - fixed["atoms"][i][key].as_f64().unwrap();
                // the surface points of the water model do not turn with the molecule
                assert!(d.abs() < if water { 5e-4 } else { 1e-4 }, "{key} {i} {d}");
            }
        }
        let (o, h) = (place(&v, 0), place(&v, 1));
        let r = (0..3).map(|k| (o[k] - h[k]).powi(2)).sum::<f64>().sqrt();
        assert!((r - 0.9686).abs() < 2e-4, "{r}");
    }
}

#[test]
fn a_request_that_does_not_fit_is_an_error_and_never_a_panic() {
    let key = |s: &str| fukui_view_json(s).unwrap_err().key.to_string();
    for bad in [
        "",
        "{}",
        "{\"el\":[8,1,1],\"xyz\":[0,0]}",
        "{\"el\":[8],\"bonds\":[0,5,1]}",
        "{\"el\":[8],\"bonds\":[0,1]}",
        "{\"el\":[8],\"tetra\":[0,1,2,3,4,1]}",
    ] {
        assert_eq!(key(bad), "error.chem.opts", "{bad}");
    }
}
