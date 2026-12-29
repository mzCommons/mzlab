//! The compound search (`molecules/1`, op `lr_molecules`) over the one built-in catalogue in the core, the app, the CLI (`mzlab-cli mol find`) and, when
//! `MZLAB_WASM_PKG` names the built `.wasm` (see `parity_routes.rs`), the module of the site: the same file gives the same answer bytes everywhere. The wasm leg is run, and must pass, by `tests/test_parita_rotte_app.py`.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

/// The engine keeps one archive per process: the calls of this file take turns.
static LOCK: Mutex<()> = Mutex::new(());

const CATALOGUE: &str = include_str!("../../../mzlab/web/molecules/catalogue.csv");

/// What a person types: names, prefixes, a formula, a mass, a removed code, a typing slip, nothing.
const QUERIES: &[&str] = &[
    "dimeth",
    "dimethomorph",
    "sd",
    "azoxystrobin",
    "tebuconazole",
    "imidacloprid",
    "atrazine",
    "carbamazepine",
    "diclofenac",
    "bisphenol",
    "C21H22ClNO4",
    "387.1237",
    "paracetamol",
    "LSD",
    "dimethomorf",
    "zzzzqq",
    "x",
];

fn ask(q: &str, wide: bool) -> String {
    json!({"q": q, "limit": 8, "ppm": 10, "wide": wide}).to_string()
}

fn on_app(st: &State, mop: &str, body: &str) -> Result<String, String> {
    match st.rpc("lr_molecules", &json!({"mop": mop, "body": body}), &[]) {
        Ok(Answer::Text(t)) => Ok(t),
        Ok(Answer::Bytes(_)) => panic!("bytes"),
        Err(e) => Err(e.key.to_string()),
    }
}

fn on_core(mop: &str, body: &str) -> Result<String, String> {
    mzlab_core::molecules::route(mop, body).map_err(|e| e.key.to_string())
}

/// Without a user list: `load` keeps what it is not given, so the tests of this file reset it.
fn load_body() -> String {
    json!({ "catalog": CATALOGUE, "user": {"schema": "molecules/1", "molecules": []} }).to_string()
}

#[test]
fn the_app_and_the_cli_give_the_bytes_of_the_core() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let st = State::new();
    on_core("load", &load_body()).unwrap();
    on_app(&st, "load", &load_body()).unwrap();
    let mut found = 0;
    for q in QUERIES {
        for wide in [false, true] {
            let body = ask(q, wide);
            let core = on_core("search", &body);
            assert_eq!(on_app(&st, "search", &body), core, "app {q} wide={wide}");
            let mut args: Vec<String> = ["mol", "find", q, "--set", "limit=8"]
                .map(String::from)
                .to_vec();
            if wide {
                args.extend(["--set".into(), "wide=1".into()]);
            }
            let o = mzlab_cli::execute(&args);
            assert_eq!(o.code, 0, "cli {q}: {}", o.stderr);
            assert_eq!(
                String::from_utf8(o.stdout).unwrap(),
                format!(
                    "{{\"schema\":\"mol-find/1\",\"query\":{q:?},\"hits\":{}}}\n",
                    core.as_ref().unwrap()
                ),
                "cli {q} wide={wide}"
            );
            found += (core.unwrap() != "[]") as usize;
        }
    }
    assert!(
        found >= 20,
        "the queries that name a compound of the catalogue find it ({found})"
    );
}

/// The names a field reads (op `read`, the `name` readings of `read/1`), with an adduct and a shift; the lists are the ones of the pages.
const NAMES: [&str; 10] = [
    "imidacloprid",
    "Imidacloprid [M+Na]+",
    "dibutyl phthalate+16",
    "DBP",
    "dimer",
    "carbamazepine",
    "caffein",
    "2,4-D",
    "zzzzqq",
    "",
];

fn load_lists() -> String {
    let lists: Value =
        serde_json::from_str(include_str!("../../../mzlab/web/contaminanti.json")).unwrap();
    json!({"catalog": CATALOGUE, "user": {"schema": "molecules/1", "molecules": []}, "lists": lists}).to_string()
}

#[test]
fn a_typed_name_reads_the_same_in_the_core_the_app_and_the_cli() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let st = State::new();
    on_core("load", &load_lists()).unwrap();
    on_app(&st, "load", &load_lists()).unwrap();
    for t in NAMES {
        let body = json!({ "text": t }).to_string();
        let core = on_core("read", &body);
        assert_eq!(on_app(&st, "read", &body), core, "app {t}");
        if t.is_empty() {
            continue;
        }
        let args = ["ion", "read", t, "--set", "want=name"].map(String::from);
        let o = mzlab_cli::execute(&args);
        let (core, out) = (core.unwrap(), String::from_utf8(o.stdout).unwrap());
        // a text that names nothing: the usage error of the CLI carries the same answer as its report
        if core.contains("\"error\"") {
            assert_eq!(o.code, 2, "cli {t}");
            assert!(out.contains(&format!("\"report\":{core}")), "cli {t}");
        } else {
            assert_eq!(out, format!("{core}\n"), "cli {t}");
        }
    }
    on_core("load", r#"{"lists":[]}"#).unwrap();
}

/// The exact readings of a name over the shipped lists and catalogue: `(formula, adduct)` of each.
fn exact(t: &str) -> Vec<(String, String)> {
    let body = json!({ "text": t }).to_string();
    let a: Value = serde_json::from_str(&on_core("read", &body).unwrap()).unwrap();
    let rows = a["readings"].as_array().unwrap().iter();
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    rows.filter(|r| r["exact"] == true)
        .map(|r| (s(&r["formula"]), s(&r["adduct"])))
        .collect()
}

#[test]
fn the_names_of_the_shipped_lists_are_read() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    on_core("load", &load_lists()).unwrap();
    let one = |f: &str, ad: &str| vec![(f.to_string(), ad.to_string())];
    assert_eq!(exact("imidacloprid"), one("C9H10ClN5O2", "[M+H]+"));
    assert_eq!(exact("Imidacloprid [M+Na]+"), one("C9H10ClN5O2", "[M+Na]+"));
    for t in [
        "thiamethoxam",
        "clothianidin",
        "acetamiprid",
        "thiacloprid",
        "dinotefuran",
    ] {
        assert_eq!(exact(t).len(), 1, "{t}");
    }
    // a name with a bracket is found by the name before it and by the short name inside it
    for t in [
        "dibutyl phthalate (DBP)",
        "dibutyl phthalate",
        "DBP",
        "Dibutyl Phthalate",
        "DBP [M+Na]+",
    ] {
        assert_eq!(exact(t).len(), 1, "{t}: {:?}", exact(t));
        assert_eq!(exact(t)[0].0, "C16H22O4", "{t}");
    }
    // a word shared by many entries names none of them alone
    assert_ne!(exact("dimer").len(), 1);
    on_core("load", r#"{"lists":[]}"#).unwrap();
}

/// Two invented molecules of a lab, as the CSV a person exports: one the catalogue does not know, one with a catalogue name in a synonym.
const USER_CSV: &str =
    "name;synonyms;molecular_formula\nExampline;Exa-1;C10H15NO\nProvolone B;;C12H17NO2\n";
const USER_QUERIES: &[&str] = &[
    "examp",
    "Exa-1",
    "C12H17NO2",
    "provolone",
    "dimethomorph",
    "zzzzqq",
];

fn user_doc() -> String {
    let ms = mzlab_core::molecules::from_csv(USER_CSV, "user", None).unwrap();
    mzlab_core::molecules::to_json(&ms)
}

fn ask_levels(q: &str) -> String {
    json!({"q": q, "limit": 8, "ppm": 10, "levels": true}).to_string()
}

#[test]
fn a_user_molecule_gives_the_same_bytes_in_the_core_the_app_and_the_cli() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let st = State::new();
    let load = json!({"catalog": CATALOGUE, "user": user_doc()}).to_string();
    on_core("load", &load).unwrap();
    on_app(&st, "load", &load).unwrap();
    let file = std::env::temp_dir().join(format!("parity_user_{}.csv", std::process::id()));
    std::fs::write(&file, USER_CSV).unwrap();
    let mut levels = Vec::new();
    for q in USER_QUERIES {
        let body = ask_levels(q);
        let core = on_core("search", &body);
        assert_eq!(on_app(&st, "search", &body), core, "app {q}");
        let args: Vec<String> = ["mol", "find", q, "--user", file.to_str().unwrap()]
            .map(String::from)
            .to_vec();
        let o = mzlab_cli::execute(&args);
        assert_eq!(o.code, 0, "cli {q}: {}", o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!(
                "{{\"schema\":\"mol-find/1\",\"query\":{q:?},\"hits\":{}}}\n",
                core.as_ref().unwrap()
            ),
            "cli {q}"
        );
        levels.push(core.unwrap());
    }
    std::fs::remove_file(&file).ok();
    assert!(levels[0].contains("\"level\":\"user\""), "{}", levels[0]);
    assert!(levels[4].contains("\"level\":\"catalog\""), "{}", levels[4]);
    assert_eq!(levels[5], "[]");
}

#[test]
fn a_body_that_is_not_json_is_the_same_error_key_in_the_core_and_the_app() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let st = State::new();
    let core = on_core("search", "not json");
    assert!(core.is_err());
    assert_eq!(on_app(&st, "search", "not json"), core);
}

fn assignment_requests() -> [String; 3] {
    let csv = "name;formula;ion;mz\nA;C2H6O;[M−H]−;45,034588\nB;C2H6O;M+H;47,0495";
    [
        json!({"csv": csv}).to_string(),
        json!({"csv": csv, "ppm": 10}).to_string(),
        json!({"csv": csv, "ppm": -1}).to_string(),
    ]
}

#[test]
fn assignment_reports_and_errors_match_the_core_in_the_app() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let st = State::new();
    let [strict, relaxed, invalid] = assignment_requests().map(|body| {
        let core = on_core("check_assignments", &body);
        assert_eq!(on_app(&st, "check_assignments", &body), core);
        core
    });
    let rows = |s: String| serde_json::from_str::<Value>(&s).unwrap()["rows"].clone();
    let strict = rows(strict.unwrap());
    assert_eq!(strict[0]["findings"], json!([]));
    assert_eq!(strict[1]["findings"], json!(["mass_error"]));
    assert_eq!(rows(relaxed.unwrap())[1]["findings"], json!([]));
    assert!(invalid.is_err());
}

/// The wasm leg runs inside `tests/test_parita_rotte_app.py`, which builds the package and sets `MZLAB_WASM_PKG`; a plain `cargo test` has no package and
/// leaves it to that test, as every other parity test of this folder does.
#[test]
fn the_app_gives_the_same_bytes_as_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut plan = vec![json!({"op": "lr_molecules", "mop": "load", "body": load_lists()})];
    let mut bodies = Vec::new();
    for q in QUERIES {
        for wide in [false, true] {
            bodies.push(("search", ask(q, wide)));
        }
    }
    bodies.push(("search", "not json".to_string()));
    bodies.extend(NAMES.map(|t| ("read", json!({ "text": t }).to_string())));
    bodies.extend(assignment_requests().map(|body| ("check_assignments", body)));
    plan.extend(
        bodies
            .iter()
            .map(|(op, b)| json!({"op": "lr_molecules", "mop": op, "body": b})),
    );
    let dir = tempfile::tempdir().unwrap();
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
    assert_eq!(wasm.len(), plan.len());
    assert!(wasm[0]["s"].is_string(), "load: {}", wasm[0]);
    let st = State::new();
    on_app(&st, "load", &load_lists()).unwrap();
    for ((op, body), w) in bodies.iter().zip(&wasm[1..]) {
        let app = on_app(&st, op, body);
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
        assert_eq!(app, site, "{op}: {body:.60}");
    }
}

/// The same for a user molecule: load the catalogue and the user's document, then search with the levels.
#[test]
fn a_user_molecule_gives_the_same_bytes_in_the_app_and_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let load = json!({"catalog": CATALOGUE, "user": user_doc()}).to_string();
    let mut plan = vec![json!({"op": "lr_molecules", "mop": "load", "body": load})];
    let bodies: Vec<String> = USER_QUERIES.iter().map(|q| ask_levels(q)).collect();
    plan.extend(
        bodies
            .iter()
            .map(|b| json!({"op": "lr_molecules", "mop": "search", "body": b})),
    );
    let dir = tempfile::tempdir().unwrap();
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
    assert!(wasm[0]["s"].is_string(), "load: {}", wasm[0]);
    let st = State::new();
    on_app(&st, "load", &load).unwrap();
    for (body, w) in bodies.iter().zip(&wasm[1..]) {
        assert_eq!(
            on_app(&st, "search", body),
            Ok(w["s"].as_str().unwrap().to_string()),
            "{body}"
        );
    }
}

/// The one name search over the catalogue and the contaminant lists (`names`): typos, a Greek letter, a bracket name, a formula, a mass.
const NAME_QUERIES: &[&str] = &[
    "cafeine",
    "dimethomorf",
    "alpha-pinene",
    "α pinene",
    "DBP",
    "dibutyl phtalate",
    "polyethylene glycol",
    "C21H22ClNO4",
    "387.1237",
    "zzzzqq",
];
const LISTS: &str = include_str!("../../../mzlab/web/contaminanti.json");

fn names_load() -> String {
    let lists: Value = serde_json::from_str(LISTS).unwrap();
    json!({ "catalog": CATALOGUE, "user": {"schema": "molecules/1", "molecules": []}, "lists": lists }).to_string()
}

fn names_ask(q: &str) -> String {
    json!({"q": q, "limit": 8, "ppm": 10, "names": true}).to_string()
}

#[test]
fn the_name_search_is_the_same_bytes_in_the_core_the_app_and_the_cli() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let st = State::new();
    on_core("load", &names_load()).unwrap();
    on_app(&st, "load", &names_load()).unwrap();
    let mut found = 0;
    for q in NAME_QUERIES {
        let core = on_core("search", &names_ask(q));
        assert_eq!(on_app(&st, "search", &names_ask(q)), core, "app {q}");
        let args: Vec<String> = ["mol", "find", q, "--set", "limit=8", "--set", "names=1"]
            .map(String::from)
            .to_vec();
        let o = mzlab_cli::execute(&args);
        assert_eq!(o.code, 0, "cli {q}: {}", o.stderr);
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!(
                "{{\"schema\":\"mol-find/1\",\"query\":{q:?},\"hits\":{}}}\n",
                core.as_ref().unwrap()
            ),
            "cli {q}"
        );
        found += (core.unwrap() != "[]") as usize;
    }
    assert!(found >= 7, "the names that exist are found ({found})");
}

#[test]
fn the_name_search_gives_the_same_bytes_in_the_app_and_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut plan = vec![json!({"op": "lr_molecules", "mop": "load", "body": names_load()})];
    let bodies: Vec<String> = NAME_QUERIES.iter().map(|q| names_ask(q)).collect();
    plan.extend(
        bodies
            .iter()
            .map(|b| json!({"op": "lr_molecules", "mop": "search", "body": b})),
    );
    let dir = tempfile::tempdir().unwrap();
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
    assert!(wasm[0]["s"].is_string(), "load: {}", wasm[0]);
    let st = State::new();
    on_app(&st, "load", &names_load()).unwrap();
    for (body, w) in bodies.iter().zip(&wasm[1..]) {
        assert_eq!(
            on_app(&st, "search", body),
            Ok(w["s"].as_str().unwrap().to_string()),
            "{body}"
        );
    }
}
