//! Tests of `mol fukui`: the same bytes as the engine function on the same coordinates, the water option, the keyed refusals of the 3D gate
//! (exit 1, the atom in `params`), a request that is not valid (exit 4), the usage errors, and `--out`.
use crate::execute;

/// Invented water geometry (angstrom) as a V2000 molfile, four decimals as the format keeps them.
const WATER: &str = "w\n  x\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.1193 O   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000   -0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n";
const EL: [u8; 3] = [8, 1, 1];
const XYZ: [[f64; 3]; 3] = [
    [0.0, 0.0, 0.1193],
    [0.0, 0.7632, -0.4770],
    [0.0, -0.7632, -0.4770],
];

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn request(name: &str, body: &str) -> String {
    let p = std::env::temp_dir().join(format!("mol_fukui_{name}_{}.json", std::process::id()));
    std::fs::write(&p, body).unwrap();
    p.to_str().unwrap().to_string()
}

fn body(molfile: &str, tail: &str) -> String {
    format!("{{\"molfile\":{molfile:?}{tail}}}")
}

fn refusal(molfile: &str) -> serde_json::Value {
    let p = request("refusal", &body(molfile, ""));
    let o = run(&["mol", "fukui", &p, "--json"]);
    std::fs::remove_file(&p).ok();
    assert_eq!(o.code, 1, "{}", o.stderr);
    serde_json::from_slice(&o.stdout).unwrap()
}

#[test]
fn the_command_prints_the_engine_json_for_the_gas_phase_and_for_water() {
    for (tail, water) in [("", false), (",\"water\":true", true)] {
        let p = request("ok", &body(WATER, tail));
        let o = run(&["mol", "fukui", &p]);
        std::fs::remove_file(&p).ok();
        assert_eq!(o.code, 0, "{}", o.stderr);
        let want = mzlab_chem::fixed::fukui_fixed_json(&EL, &XYZ, water).unwrap();
        assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    }
}

#[test]
fn the_answer_opens_with_its_schema_and_the_sum_rules_hold() {
    let p = request("sum", &body(WATER, ""));
    let o = run(&["mol", "fukui", &p, "--json"]);
    std::fs::remove_file(&p).ok();
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(text.starts_with("{\"schema\":\"fukui-fixed/1\""));
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    for key in ["f_plus", "f_zero", "f_minus"] {
        let sum: f64 = v["atoms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a[key].as_f64().unwrap())
            .sum();
        assert!((sum - 1.0).abs() < 1e-4, "{key} sums to {sum}");
    }
}

#[test]
fn the_answer_goes_to_out() {
    let p = request("out", &body(WATER, ""));
    let dest = std::env::temp_dir().join(format!("mol_fukui_dest_{}.json", std::process::id()));
    let o = run(&["mol", "fukui", &p, "--out", dest.to_str().unwrap()]);
    std::fs::remove_file(&p).ok();
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stdout.is_empty());
    let got = std::fs::read_to_string(&dest).unwrap();
    std::fs::remove_file(&dest).ok();
    assert_eq!(
        got.trim_end(),
        mzlab_chem::fixed::fukui_fixed_json(&EL, &XYZ, false).unwrap()
    );
}

#[test]
fn the_gate_refusals_are_data_with_the_atom_to_look_at() {
    let flat = WATER
        .replace("0.1193", "0.0000")
        .replace("-0.4770", " 0.0000");
    assert_eq!(refusal(&flat)["error_key"], "error.fukui.notThreeD");
    let stretched = WATER.replace("0.7632   -0.4770 H", "5.7632   -0.4770 H");
    let v = refusal(&stretched);
    assert_eq!(v["error_key"], "error.fukui.bondLength");
    assert_eq!(v["params"]["atom"], "1");
    let two = format!("{WATER}$$$$\n{WATER}$$$$\n");
    assert_eq!(refusal(&two)["error_key"], "error.fukui.severalRecords");
}

#[test]
fn a_request_that_is_not_valid_is_input_exit_4() {
    for text in [
        "not json",
        "{}",
        "{\"molfile\":5}",
        "{\"molfile\":\"x\",\"water\":\"yes\"}",
    ] {
        let p = request("bad", text);
        let o = run(&["mol", "fukui", &p, "--json"]);
        std::fs::remove_file(&p).ok();
        assert_eq!(o.code, 4, "{text}");
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(v["error_key"], "error.fukui.request");
    }
    let p = request("junk", &body("junk", ""));
    let o = run(&["mol", "fukui", &p, "--json"]);
    std::fs::remove_file(&p).ok();
    assert_eq!(o.code, 4);
}

#[test]
fn usage_errors_exit_2() {
    for a in [
        vec!["mol", "fukui"],
        vec!["mol", "fukui", "a", "b"],
        vec!["mol", "fukui", "a", "--nope"],
    ] {
        assert_eq!(run(&a).code, 2, "{a:?}");
    }
}

/// The fixture that the engine, the app and the `.wasm` tests read too.
#[test]
fn a_drawing_gives_the_view_of_the_fixture_and_map_gives_it_for_a_3d_record() {
    let fx: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/dati/fukui_view.json")).unwrap();
    let ask = |name: &str, body: String| {
        let p = request(name, &body);
        let o = run(&["mol", "fukui", &p]);
        std::fs::remove_file(&p).ok();
        assert_eq!(o.code, 0, "{}", o.stderr);
        String::from_utf8(o.stdout).unwrap()
    };
    let drawn = ask(
        "drawn",
        serde_json::json!({"drawn": fx["molfile"]}).to_string(),
    );
    assert_eq!(drawn.trim_end(), fx["view"].as_str().unwrap());
    let own = ask("map", body(WATER, ",\"map\":true,\"water\":true"));
    assert!(
        own.starts_with("{\"schema\":\"fukui-view/1\"") && own.contains("\"geometry\":\"file\"")
    );
    assert!(own.contains("\"solvent\":\"water\"") && !own.contains("\"volume\""));
    let space = ask(
        "volume",
        body(WATER, ",\"water\":true,\"volume\":{\"step\":0.8}"),
    );
    let same = own.trim_end().strip_suffix('}').unwrap();
    assert!(space.starts_with(&format!(
        "{same},\"volume\":{{\"unit\":\"e/A3\",\"step\":0.8,"
    )));
}
