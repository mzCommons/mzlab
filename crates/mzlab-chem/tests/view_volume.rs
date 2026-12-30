//! `volume` of `fukui-view/1`: the stored answer that the site and the app share, the rest of the answer unchanged, the sums of the fields and the map they
//! give along z, the place of the field on the atoms, and the refusals.

use mzlab_chem::view::fukui_view_json;
use serde_json::{json, Value};

/// Invented water geometry (angstrom).
const WATER: [f64; 9] = [
    0.0, 0.0, 0.1193, 0.0, 0.7632, -0.4770, 0.0, -0.7632, -0.4770,
];

fn water(volume: Value) -> Value {
    json!({"el": [8, 1, 1], "xyz": WATER, "volume": volume})
}

fn text(request: &Value) -> String {
    fukui_view_json(&request.to_string()).unwrap()
}

fn view(request: &Value) -> Value {
    serde_json::from_str(&text(request)).unwrap()
}

fn list(v: &Value) -> Vec<f64> {
    let a = v.as_array().unwrap();
    a.iter().map(|x| x.as_f64().unwrap()).collect()
}

fn size(v: &Value) -> [usize; 3] {
    let n = list(&v["n"]);
    std::array::from_fn(|k| n[k] as usize)
}

fn drawn() -> Value {
    let f: Value =
        serde_json::from_str(include_str!("../../../tests/dati/fukui_view.json")).unwrap();
    serde_json::from_str(f["drawn"].as_str().unwrap()).unwrap()
}

#[test]
fn the_answer_of_the_fixture_is_the_stored_one() {
    let f: Value =
        serde_json::from_str(include_str!("../../../tests/dati/fukui_view_volume.json")).unwrap();
    assert_eq!(
        fukui_view_json(f["drawn"].as_str().unwrap()).unwrap(),
        f["view"].as_str().unwrap()
    );
}

#[test]
fn the_volume_is_added_after_the_same_bytes_and_only_on_request() {
    let plain = text(&json!({"el": [8, 1, 1], "xyz": WATER}));
    for off in [json!(null), json!(false)] {
        assert_eq!(text(&water(off)), plain);
    }
    let with = text(&water(json!(true)));
    let same = plain.strip_suffix('}').unwrap();
    assert!(with.starts_with(&format!("{same},\"volume\":{{")));
    assert_eq!(text(&water(json!({}))), with);
}

/// The flexible chain of the fixture with a drawn center and double bond, on the grid of the maps.
#[test]
fn the_sum_along_z_is_the_map_and_each_field_holds_one_electron() {
    let mut q = drawn();
    q["volume"] = true.into();
    let v = view(&q);
    let (map, vol) = (&v["map"], &v["volume"]);
    let [nx, ny, nz] = size(vol);
    let step = vol["step"].as_f64().unwrap();
    assert_eq!((&vol["step"], &vol["n"][0]), (&map["step"], &map["nx"]));
    assert_eq!(vol["n"][1], map["ny"]);
    assert_eq!(
        (&vol["origin"][0], &vol["origin"][1]),
        (&map["x0"], &map["y0"])
    );
    for key in ["f_plus", "f_minus"] {
        let (flat, field) = (list(&map[key]), list(&vol[key]));
        assert_eq!(field.len(), nx * ny * nz);
        // half of the last decimal of every point of a column, and of the map
        let room = 0.5e-5 * step * nz as f64 + 0.5e-4 + 1e-9;
        for (at, want) in flat.iter().enumerate() {
            let sum: f64 = (0..nz).map(|k| field[at + nx * ny * k]).sum::<f64>() * step;
            assert!((sum - want).abs() <= room, "{key} {at}: {sum} {want}");
        }
        let total = field.iter().sum::<f64>() * step * step * step;
        assert!((total - 1.0).abs() < 0.01, "{key} {total}");
        assert!(field.iter().any(|&x| x < 0.0), "{key} keeps its sign");
    }
}

#[test]
fn a_finer_step_brings_the_sum_of_each_field_to_one_electron() {
    let total = |step: f64, key: &str| {
        let v = view(&water(json!({ "step": step })));
        list(&v["volume"][key]).iter().sum::<f64>() * step * step * step
    };
    for key in ["f_plus", "f_minus"] {
        let [rough, middle, fine] = [0.8, 0.4, 0.2].map(|s| total(s, key));
        let away = [rough, middle, fine].map(|v| (v - 1.0).abs());
        assert!(
            away[0] > away[1] && away[1] > away[2],
            "{key} {rough} {middle} {fine}"
        );
        assert!(away[1] < 0.1 && away[2] < 0.005, "{key} {middle} {fine}");
    }
}

/// The middle of the density of f- is the mean of the atoms by their f-, in the frame of the atoms.
#[test]
fn the_field_lies_on_the_atoms_also_when_they_come_in_another_order() {
    let xyz = [&WATER[3..6], &WATER[..3], &WATER[6..]].concat();
    let other = json!({"el": [1, 8, 1], "xyz": xyz, "volume": true});
    for (q, oxygen) in [(water(json!(true)), 0), (other, 1)] {
        let v = view(&q);
        let vol = &v["volume"];
        let ([nx, ny, _], from) = (size(vol), list(&vol["origin"]));
        let field = list(&vol["f_minus"]);
        let mut middle = [0.0; 3];
        for (at, f) in field.iter().enumerate() {
            let p = [at % nx, at / nx % ny, at / (nx * ny)];
            for k in 0..3 {
                middle[k] += f * (from[k] + 0.25 * p[k] as f64) * 0.25_f64.powi(3);
            }
        }
        let atoms = v["atoms"].as_array().unwrap();
        assert_eq!(atoms[oxygen]["el"], "O");
        for (k, name) in ["x", "y", "z"].iter().enumerate() {
            let of = |a: &Value| a[*name].as_f64().unwrap() * a["f_minus"].as_f64().unwrap();
            let want: f64 = atoms.iter().map(of).sum();
            let got = middle[k];
            assert!((got - want).abs() < 0.05, "{name}: {got} {want}");
        }
    }
}

#[test]
fn a_box_with_too_many_points_is_refused_with_its_size() {
    // two waters far apart: the box, not the molecule, is too large
    let far = |d: f64| {
        let second: Vec<f64> = WATER.iter().map(|v| v + d).collect();
        let xyz = [&WATER[..], &second].concat();
        json!({"el": [8, 1, 1, 8, 1, 1], "xyz": xyz, "volume": {"step": 0.1}})
    };
    for d in [60.0, 1e9] {
        let e = fukui_view_json(&far(d).to_string()).unwrap_err();
        assert_eq!(e.key, "error.fukui.volume", "{d}");
        assert_eq!(e.params[1], ("max", "1000000".to_string()));
    }
}

#[test]
fn a_step_that_is_not_allowed_is_an_error() {
    for bad in [
        json!(0.25),
        json!("yes"),
        json!([0.25]),
        json!({"step": 0}),
        json!({"step": -1}),
        json!({"step": 0.05}),
        json!({"step": 2}),
        json!({"step": "fine"}),
        json!({"step": null}),
    ] {
        let e = fukui_view_json(&water(bad.clone()).to_string()).unwrap_err();
        assert_eq!(e.key, "error.chem.opts", "{bad}");
    }
}

#[test]
fn a_state_that_does_not_converge_gives_no_volume() {
    // silicon and iodine at distances no molecule has
    let q = json!({"el": [14, 53, 53, 14], "xyz": [0, 0, 0, 0.4, 0, 0, 0, 0.4, 0, 0, 0, 0.4], "volume": {"step": 1}});
    let e = fukui_view_json(&q.to_string()).unwrap_err();
    assert_eq!(e.key, "error.chem.scc");
}
