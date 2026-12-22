//! The text reader (`api/read`, op `lr_read`, `read/1`) in the app and in the site: the same bodies go to the app, to the core function the CLI uses
//! and the answers must be the same bytes; the lazy `.wasm` of the site is held to the same fixture by `tests/test_text_read_wasm.py`.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;

/// Typed texts of every kind (invented values), contexts with `want`, `pol` and `ans`, failures and a broken request.
/// FORMULA-GRAMMAR: hydrates, isotopes, a charge in brackets and free adducts.
const GRAMMAR_TEXTS: [&str; 7] = [
    "CuSO4·5H2O",
    "[13C]6H12O6",
    "[C8H11N4O2]+",
    "[C8H12N4O2]2+",
    "C9H8O4 [2M+Na]+",
    "C9H8O4[M+2H]2+",
    "C9H8O4 [M6C13+H]+",
];

/// Structure lines as they are pasted in Quick draw: with a title, a reaction, the CXSMILES part.
const STRUCTURE_TEXTS: [&str; 4] = [
    "CCO ethanol",
    "CC=O.OCC>>CC(=O)OCC",
    "C[C@H](N)C(=O)O |a:1|",
    "InChI=1S/CH4/h1H4 methane",
];

/// One text or more for every kind of reading, and the refusals.
const TEXTS: [&str; 59] = [
    "305.12",
    "305,12",
    "305.",
    ".5",
    "0.5",
    "-18",
    "m/z 305.12",
    "mz: 305,12",
    "305.12 5 ppm",
    "305.12 ±0.01",
    "305.12 +- 0.01 Da",
    "305.12 10 mDa",
    "rt 4.2",
    "t 4.2",
    "4.2 min",
    "rt 4.2 min",
    "250.8-251.5",
    "250.8 - 251.5",
    "rt 4-5",
    "4-5 min",
    "m/z 250.8-251.5",
    "288.2+16",
    "288.2-16",
    "2*3",
    "(2+3)x4",
    "10/4",
    "Ans*2+1",
    "1,5×2",
    "C6H12O6",
    "C6H12O6+Na",
    "C9H8O4 [M-H]-",
    "C9H8O4 [2M+H]+",
    "C9H8O4+2H",
    "C9H8O4+H-H2O",
    "C8H11N4O2+",
    "C9H8O4-18",
    "C9H8O4+Na+16",
    "co",
    "CO",
    "no",
    "ch3oh",
    "CCO",
    "CC(=O)Oc1ccccc1C(=O)O",
    "C1=CC=CC=C1",
    "InChI=1S/C2H6O/c1-2-3/h3H,2H2,1H3",
    "[Cs+].[Cl-]",
    "aspirin",
    "Zn(HCOO)2",
    "",
    "hello",
    "C6H12O6+Xq",
    "C6H12Zz6",
    "2+",
    "(2+3",
    "2)",
    "5/0",
    "m/z 0.2",
    "rt 4 5 ppm",
    "InChI=2/x",
];

fn bodies() -> Vec<(&'static str, String)> {
    let mut v: Vec<(&str, String)> = TEXTS
        .iter()
        .chain(GRAMMAR_TEXTS.iter())
        .chain(STRUCTURE_TEXTS.iter())
        .map(|t| ("lr_read", json!({"text": t, "hr": true}).to_string()))
        .collect();
    v.extend(contexts());
    v.extend(filters());
    v
}

/// Texts whose reading depends on the context of the request.
fn contexts() -> Vec<(&'static str, String)> {
    let mut v = Vec::new();
    for (t, extra) in [
        ("305.12", json!({"want": ["mz"]})),
        ("C6H12O6", json!({"want": ["mz"]})),
        ("C9H8O4", json!({"pol": -1})),
        ("C9H8O4", json!({"pol": 1, "hr": false})),
        ("(ZnO)5", json!({"pol": 1, "want": ["formula"]})),
        ("Ans*2", json!({"ans": 5})),
        ("CCO", json!({"want": ["smiles", "name"]})),
    ] {
        let mut r = json!({"text": t});
        r.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        v.push(("lr_read", r.to_string()));
    }
    v
}

/// The same route as the filter of a list (`rowfilter/1`), and the requests that are none.
fn filters() -> Vec<(&'static str, String)> {
    let mut v = Vec::new();
    let (rows, cols) = (
        json!(["Polyethylene glycol PEG", "Caffeine", "Acide benzoïque"]),
        json!({"mz": [305.12, 195.0877, null], "rt": [4.2, null, 5.5]}),
    );
    for t in [
        "",
        "glycol poly",
        "BENZOIQUE",
        "mz > 300",
        "mz 300-310 peg",
        "rt 4-6",
        "305.12 5 ppm",
        "195.1",
        "mz >",
    ] {
        v.push((
            "lr_read",
            json!({"text": t, "rows": rows, "cols": cols}).to_string(),
        ));
    }
    v.push(("lr_read", json!({"text": "a", "rows": 3}).to_string()));
    v.push(("lr_read", "{}".into()));
    v.push(("lr_read", "not json".into()));
    v
}

fn core(_op: &str, body: &str) -> mzlab_core::error::Result<String> {
    mzlab_core::textread::route(body)
}

fn on_app(st: &State, op: &str, body: &str) -> Result<String, String> {
    match st.rpc(op, &json!({"body": body}), &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => Err(e.key.to_string()),
    }
}

#[test]
fn the_app_gives_the_answer_of_the_core_and_the_same_error_keys() {
    let st = State::new();
    for (op, body) in bodies() {
        let core = core(op, &body).map_err(|e| e.key.to_string());
        assert_eq!(on_app(&st, op, &body), core, "{op} {body}");
    }
}

/// The fixture the lazy `.wasm` `textread` is held to (`tests/test_text_read_wasm.py`): every request with the answer of the core. `MZLAB_BLESS_READ=1` rewrites it after an intended change.
#[test]
fn the_fixture_holds_the_answer_of_the_core_for_every_body() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/dati/text_read.json");
    let cases: Vec<Value> = bodies()
        .iter()
        .map(|(_, b)| {
            let a = mzlab_core::textread::route(b).map_err(|e| e.to_json());
            json!({"request": b, "answer": a.clone().ok(), "error": a.err()})
        })
        .collect();
    let doc = json!({"cases": cases});
    if std::env::var_os("MZLAB_BLESS_READ").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    }
    let have: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        have, doc,
        "run with MZLAB_BLESS_READ=1 after an intended change"
    );
}

#[test]
fn the_table_has_at_least_forty_cases() {
    assert!(bodies().len() >= 40);
}
