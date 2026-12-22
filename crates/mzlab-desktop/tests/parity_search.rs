//! The answer of the search box (`api/search`, op `lr_search`, `search/1`) in the app and in the site: the same requests (invented numbers,
//! lists and tables) go to the app, to the core function `mzlab-cli search` calls and, when `MZLAB_WASM_PKG` names the built `.wasm` (see
//! `parity_routes.rs`), to the engine module of the site; the answers must be the same bytes, or the same error key.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

/// Calculations: two masses, windows, resolving power, conversions, dilutions and series (text, resolution, with a table).
fn calc_cases() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("mdf 0.90-0.99 m/z 200-800", Value::Null, false),
        ("mdf 0.9-0.99", Value::Null, false),
        ("xic 305.1234 5 ppm", Value::Null, false),
        ("spectrum 4.2", Value::Null, false),
        ("spectrum 4.1-4.3", Value::Null, false),
        ("map 250-400", Value::Null, false),
        ("3d", Value::Null, false),
        ("export table csv", Value::Null, false),
        ("export mzml", Value::Null, false),
        ("export table", Value::Null, false),
        ("zoom rt 3-5", Value::Null, false),
        ("zoom mz 300-310.5", Value::Null, false),
        ("map 400-250", Value::Null, false),
        ("CC(=O)Oc1ccccc1C(=O)O", Value::Null, false),
        ("C9H8O4 [2M+Na]+", Value::Null, false),
        ("C9H8O4 [M+2H]2+", Value::Null, false),
        ("400.1 400.1023", Value::Null, false),
        ("ppm 400.1023 400.1", Value::Null, false),
        ("305.1234 - 261.1336", Value::Null, false),
        ("305.1234 261.1336", json!(false), false),
        ("250.8-251.5", Value::Null, false),
        ("5 ppm 400", Value::Null, false),
        ("400 5 ppm", Value::Null, false),
        ("0.002 Da 400", Value::Null, false),
        ("3 mDa 300", Value::Null, false),
        ("R 400 0.01", Value::Null, false),
        ("R 70000 400", Value::Null, false),
        ("10 ng/mL caffeine in nM", Value::Null, false),
        ("10 ng/mL 1,3,7-trimethylxanthine to nM", Value::Null, false),
        ("10 ppb C8H10N4O2 to µM", Value::Null, false),
        ("1 mM C6H12O6 in mg/mL", Value::Null, false),
        ("10 ng/mL unobtainium in nM", Value::Null, false),
        ("1 ppb in ug/L", Value::Null, false),
        ("2 ppt in g/L", Value::Null, false),
        ("min to s", Value::Null, false),
        ("Da to mDa", Value::Null, false),
        ("dilute 1 mg/mL to 10 ng/mL in 1 mL", Value::Null, false),
        (
            "dilute 1 mg/mL to 10 ng/mL in 1 mL in 3 steps",
            Value::Null,
            false,
        ),
        ("5 µL/min 2.1 mm", Value::Null, false),
        ("CF2 series 412.9664", Value::Null, true),
        ("412.9664 +CF2", json!(true), true),
        ("C2H4O series", Value::Null, false),
        ("kmd CF2 412.9664", Value::Null, false),
    ]
}

/// A command word before an m/z, and an adduct with a neutral mass.
fn word_and_number_cases() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("xic 364", json!(false), true),
        ("XIC: 317.1642", json!(true), false),
        ("eic m/z 317,1642", Value::Null, false),
        ("extract ion 364.1", Value::Null, false),
        ("M+H 363.07", json!(true), true),
        ("M+H 363", json!(false), false),
        ("363.07 [M+Na]+", Value::Null, false),
        ("[M-H]- 0.5", Value::Null, false),
    ]
}

fn ion_cases() -> Vec<(&'static str, Value, bool)> {
    vec![
        ("dbp M+Na", json!(true), true),
        ("dbp [M+H]+", json!(false), true),
        ("[M+Na]+ phthalate", json!(true), false),
        ("M+K tributyl phosphate", json!(true), true),
        ("phthalate M+NH4", json!(true), false),
        ("tributyl [M+H]+", json!(false), true),
        ("glycol M-H", json!(true), true),
        ("dbp m+na", json!(true), false),
        ("tributyl phosphate M+Cl", json!(true), true),
        ("phthalate M+Q", json!(true), false),
        ("M+H", json!(true), false),
        ("dbp [M+Na]", json!(true), true),
        ("caffeine", json!(true), true),
        ("trimethylxanthine M+Na", json!(false), false),
    ]
}

/// Over fifty requests: numbers, jumps, formulas, ions, names and feature IDs, with and without a table, at both resolutions, and broken ones.
/// Bodies with the peaks of an open spectrum and the open files.
fn spectrum_and_file_bodies(v: &mut Vec<String>) {
    let sp = json!({"mz": [100.0, 305.1229, 400.0], "y": [5.0, 100.0, 2.0]});
    v.push(json!({"text": "m/z 305.1234", "hr": true, "spectrum": sp}).to_string());
    v.push(json!({"text": "250.5", "hr": false, "spectrum": sp}).to_string());
    v.push(json!({"text": "18", "spectrum": 3}).to_string());
    let fl = json!([{"k": 0, "name": "A_01_blank.mzML"}, {"k": 1, "name": "B-02 sample.mzML"}]);
    v.push(json!({"text": "scan 12 in b02", "scans": true, "files": fl}).to_string());
    v.push(json!({"text": "blank", "files": fl}).to_string());
    v.push(json!({"text": "#s7", "scans": true}).to_string());
}

fn bodies() -> Vec<String> {
    let contam = json!([{"name": "Solvent cluster A", "adduct": "[M+H]+", "mz": 120.5012, "pol": 1},
        {"name": "Plasticizer B", "adduct": "[M+Na]+", "mz": 301.1404, "pol": 1}, {"name": "Acid C", "adduct": "[M-H]-", "mz": 255.2330, "pol": -1},
        {"name": "No mass", "adduct": "", "pol": 0}]);
    let names = json!([{"name": "Dibutyl phthalate (DBP)", "formula": "C16H22O4", "adduct": "[M+Na]+"},
        {"name": "Dibutyl phthalate (DBP)", "formula": "C16H22O4", "adduct": "[M+H]+"}, {"name": "Polyethylene glycol n=3", "formula": "C2H4Ox3", "adduct": "[M+NH4]+"},
        {"name": "Tributyl phosphate", "formula": "C12H27O4P", "adduct": "[M+H]+"}]);
    let table = json!([{"id": "1", "mz": 181.0707, "rt": 2.0}, {"id": "2", "mz": 203.0526, "rt": 2.05}, {"id": 3, "mz": 301.1405, "rt": 7.4},
        {"id": "4", "mz": 412.25, "rt": 1.5}, {"id": "5", "mz": 18.034, "rt": 0.6}]);
    let catalogue = "id;name;synonyms;molecular_formula;charge;monoisotopic_mass;smiles;inchikey;adducts;collections;classes;cas;pubchem_cid;notes;origin;catalog\n\
        ik:RYYVLZVUVIJVGH-UHFFFAOYSA-N;caffeine;1,3,7-trimethylxanthine;C8H10N4O2;;194.080376;CN1C=NC2=C1C(=O)N(C(=O)N2C)C;RYYVLZVUVIJVGH-UHFFFAOYSA-N;[M+H]+|[M+Na]+|[M+NH4]+;;group:pharmaceutical;;2519;;catalog;hrms\n";
    let page = |text: &str, hr: Value, with_table: bool| {
        let mut b = json!({"text": text, "hr": hr, "pol": "+", "scans": true, "rt_range": [0.2, 30.0], "contam": contam, "names": names, "catalogue": catalogue});
        if with_table {
            b["table"] = table.clone();
        }
        b.to_string()
    };
    let mut v = Vec::new();
    for (t, hr, tb) in [
        ("18", Value::Null, false),
        ("18.0106", Value::Null, false),
        ("17.0265", json!(true), true),
        ("120.50", json!(false), false),
        ("120.5013", json!(true), true),
        ("301.1404", json!(true), true),
        ("−22,9892", json!(true), false),
        ("7.4", json!(false), true),
        ("m/z 305.2", Value::Null, false),
        ("mz=181,0707", json!(true), true),
        ("rt 2", Value::Null, true),
        ("1.5 min", Value::Null, true),
        ("t: 40", Value::Null, false),
        ("C6H12O6", json!(true), false),
        ("C6H12O6", json!(false), true),
        ("C6H12O6+Na", json!(true), true),
        ("C9H8O4-H", json!(true), false),
        ("C9H8O4 [M-H]-", json!(false), true),
        ("Ca(OH)2", json!(true), false),
        ("CO", json!(true), false),
        ("C99Xx", json!(true), false),
        ("phthalate", json!(true), true),
        ("dbp", json!(false), true),
        ("glycol", json!(true), false),
        ("frag C7H7+", json!(true), false),
        ("nl CO2", json!(true), false),
        ("product C7H7+ 65,0386 loss H2O", json!(true), false),
        ("fragments C6H5O-", json!(true), false),
        ("FRAG 91.0542", json!(true), false),
        ("nl C2H4O CO2", json!(true), false),
        ("frag C7H7+ nl CO2", json!(true), false),
        ("frag zz!", json!(true), false),
        ("frag C6H12O6++", json!(true), false),
        ("loss H2O", json!(true), false),
        ("smoothing", json!(true), false),
        ("feature 3", json!(true), true),
        ("#4", json!(false), true),
        ("row 9", json!(true), true),
        ("", Value::Null, false),
    ] {
        v.push(page(t, hr, tb));
    }
    for (t, hr, tb) in calc_cases() {
        v.push(page(t, hr, tb));
    }
    for (t, hr, tb) in ion_cases().into_iter().chain(word_and_number_cases()) {
        v.push(page(t, hr, tb));
    }
    // the page asks first without the lists, then with the one the engine names; a negative-only session and bad requests
    v.push(json!({"text": "18"}).to_string());
    v.push(json!({"text": "305.1234 261.1336"}).to_string());
    v.push(json!({"text": "10 ng/mL caffeine in nM", "contam": []}).to_string());
    v.push(json!({"text": "phthalate", "scans": true}).to_string());
    v.push(json!({"text": "C6H12O6", "pol": "-", "hr": true, "scans": false}).to_string());
    v.push(json!({"text": "18", "tol_ppm": 0, "contam": []}).to_string());
    v.push(json!({"text": "18", "table": 3}).to_string());
    spectrum_and_file_bodies(&mut v);
    v.push("{}".into());
    v.push("not json".into());
    v
}

fn on_app(st: &State, body: &str) -> Result<String, String> {
    match st.rpc("lr_search", &json!({"body": body}), &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => Err(e.key.to_string()),
    }
}

#[test]
fn the_app_gives_the_answer_of_the_core_and_the_same_error_keys() {
    let st = State::new();
    let bodies = bodies();
    assert!(bodies.len() >= 25);
    for body in &bodies {
        let core = mzlab_core::search_box::route(body).map_err(|e| e.key.to_string());
        assert_eq!(on_app(&st, body), core, "{body}");
    }
}

#[test]
fn the_app_gives_the_same_bytes_as_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let plan: Vec<Value> = bodies()
        .iter()
        .map(|b| json!({"op": "lr_search", "body": b}))
        .collect();
    let file = dir.path().join("plan.json");
    std::fs::write(&file, serde_json::to_string(&plan).unwrap()).unwrap();
    let empty = dir.path().join("empty");
    std::fs::write(&empty, b"").unwrap();
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
        .arg(&pkg)
        .arg(&empty)
        .arg(&empty)
        .arg(&file)
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    let st = State::new();
    for (body, w) in bodies().iter().zip(&wasm) {
        let site = match w["s"].as_str() {
            Some(s) => Ok(s.to_string()),
            None => {
                let e = w["e"].as_str().unwrap_or("");
                Err(serde_json::from_str::<Value>(e)
                    .ok()
                    .and_then(|j| j["error_key"].as_str().map(String::from))
                    .unwrap_or_else(|| e.to_string()))
            }
        };
        assert_eq!(on_app(&st, body), site, "{body}");
    }
}
