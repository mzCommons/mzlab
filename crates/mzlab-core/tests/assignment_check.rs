//! Hand-calculated checks of invented assignments through the shared
//! molecules route, including quoted cells, pasted rows and conflicting evidence.

use mzlab_core::molecules::route;
use serde_json::{json, Value};

fn report(csv: &str) -> Value {
    let input = json!({"csv":csv}).to_string();
    let output = route("check_assignments", &input).unwrap();
    serde_json::from_str(&output).unwrap()
}

#[test]
fn five_good_rows_and_named_mistakes() {
    let result = report(
        "name;formula;SMILES;ion;measured m/z;RT;fragments
A;C2H6O;CCO;[M+H]+;47,049141;1,50;C2H7O+|CH3
B;;CCO;[M−H]−;45,034588;1,50;C2H5O−
C;C2H6O;;M+Na;69,031083;2;Na
D;C2H6O;;[M+H-H2O]+;29,038577;2;C2H5
E;C2H6O;;[M+NH₄]+;64,075690;2;NH4
Neutral;C2H6O;;M+H;46,041865;3;
Polarity;C2H6O;;M-H;47,049141;4;
Sodium;C2H6O;;+H;69,031083;5;
Water;C2H6O;;[M+H];29,038577;6;
Drawing;C2H6O;CC;M+H;47,049141;7;
Impossible;C2H6O;;M-H;45,034588;8;CH3|C2H6O|Na
Different name;H6C2O;;m + h;47,049141;1.5;
Digit;C2H6O;;M+H;4,7049141;;",
    );
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 13);
    for r in &rows[..5] {
        assert_eq!(r["findings"], json!([]), "{r}");
    }
    assert_eq!(rows[0]["cells"][4], "47,049141");
    assert!((rows[0]["calculated_mz"].as_f64().unwrap() - 47.04914128).abs() < 1e-6);
    assert!(rows[0]["error_ppm"].as_f64().unwrap() < 0.);
    for (row, hint) in rows[5..9]
        .iter()
        .zip(["neutral", "[M+H]+", "[M+Na]+", "[M+H-H2O]+"])
    {
        assert_eq!(row["findings"], json!(["mass_error"]));
        assert_eq!(row["hint"], hint);
    }
    assert_eq!(rows[9]["findings"], json!(["formula_mismatch"]));
    assert_eq!(rows[9]["smiles_formula"], "C2H6");
    assert_eq!(rows[10]["findings"], json!(["unexplained_fragments"]));
    assert_eq!(rows[10]["unexplained_count"], 2);
    assert_eq!(rows[10]["unexplained"], json!(["C2H6O", "Na"]));
    assert_eq!(rows[11]["findings"], json!(["duplicate_ion_rt"]));
    assert_eq!(rows[11]["duplicate_line"], 2);
    assert_eq!(rows[12]["findings"], json!(["mass_error"]));
    assert!(rows[12]["hint"].is_null());
}

#[test]
fn quoted_and_pasted_rows_keep_line_numbers() {
    let r=report("name,formula,adduct,mz\n\"One, two\",C2H6O,[M+H]+,\"47,049141\"\nThree,C2H6O,M+H,47.049141");
    for row in r["rows"].as_array().unwrap() {
        assert_eq!(row["findings"], json!([]));
    }
    let r = report("name\tSMILES\tion\tm/z\n\nX\tCCO\tM+H\t47.049141");
    assert_eq!(r["rows"][0]["line"], 3);
    assert_eq!(r["rows"][0]["formula"], "C2H6O");
}

#[test]
fn unreadable_rows_and_columns_are_reported() {
    let r = report("name;formula;ion;mz;rt\nX;?;bad;NaN;bad\nY;CO2;M-H;44;2");
    assert_eq!(
        r["rows"][0]["findings"],
        json!(["invalid_mz", "invalid_ion", "invalid_formula", "invalid_rt"])
    );
    assert_eq!(r["rows"][1]["findings"], json!(["impossible_ion"]));
    for request in [
        json!({"csv":"name,formula"}),
        json!({"csv":"name,formula,mz,ion,adduct"}),
        json!({"csv":"name,formula,mz,ion","ppm":-1}),
    ] {
        assert!(route("check_assignments", &request.to_string()).is_err());
    }
}

#[test]
fn tolerance_controls_the_finding_without_changing_the_values() {
    let csv = "name,formula,ion,mz\nA,C2H6O,M+H,47.0495";
    let strict = report(csv);
    assert_eq!(strict["rows"][0]["findings"], json!(["mass_error"]));
    let body = json!({"csv":csv,"ppm":10}).to_string();
    let relaxed: Value = serde_json::from_str(&route("check_assignments", &body).unwrap()).unwrap();
    assert_eq!(relaxed["tolerance_ppm"], 10);
    assert_eq!(relaxed["rows"][0]["findings"], json!([]));
    for field in ["cells", "calculated_mz", "error_ppm"] {
        assert_eq!(relaxed["rows"][0][field], strict["rows"][0][field]);
    }
}
