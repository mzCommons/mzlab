//! `campaign decide` on the synthetic campaign plus `campagna_banco`: the file written is the golden `feature_decisions.csv` of the engine, wasm and app
//! tests (parity of the three), an agent decision never overwrites the user's, and each failure has its exit code.

use super::run;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn copy(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&dest).unwrap();
            copy(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// A fresh copy of the Banco campaign in a temporary folder.
fn campaign(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mzlab_decide_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let data = repo().join("tests/data/attributio");
    copy(&data.join("campagna_sintetica"), &dir);
    copy(&data.join("campagna_banco"), &dir);
    dir
}

const DECISION: &str = r#"{"pol":"POS","id":15,"level":"2b","justification":"diagnostic ions explained","decided_on":"2026-10-16","decided_by":"rev",
"checklist":["diagnostic_fragment","neutral_loss","alternatives_excluded"],
"evidence":{"type":"fragments","library":"library/banco.json","entry":"","cosine":0.99,"matched":4,"delta_mz":0,"delta_formula":"","note":"x"}}"#;

fn decide(dir: &Path, decision: &str, extra: &[&str]) -> crate::Outcome {
    let mut a = vec![
        dir.to_string_lossy().into_owned(),
        "--decision".into(),
        decision.into(),
    ];
    a.extend(extra.iter().map(|s| s.to_string()));
    run(a)
}

fn json(o: &crate::Outcome) -> serde_json::Value {
    serde_json::from_slice(&o.stdout).expect("JSON")
}

fn key(o: &crate::Outcome) -> String {
    o.error.as_ref().map_or(String::new(), |e| e.key.clone())
}

#[test]
fn the_file_written_is_the_one_of_the_site_and_the_app() {
    let dir = campaign("golden");
    let o = decide(&dir, DECISION, &["--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = json(&o);
    assert_eq!(v["schema"], "decision-saved/1");
    assert_eq!(
        (v["added"].as_i64(), v["written"].as_bool()),
        (Some(1), Some(true))
    );
    let on_disk = std::fs::read_to_string(dir.join(v["path"].as_str().unwrap())).unwrap();
    let golden =
        std::fs::read_to_string(repo().join("tests/golden/attributio/banco/feature_decisions.csv"))
            .unwrap();
    assert_eq!(on_disk, golden.replace("\r\n", "\n"));
    // the same decision again: unchanged, nothing written
    let again = json(&decide(&dir, DECISION, &[]));
    assert_eq!(
        (again["unchanged"].as_i64(), again["written"].as_bool()),
        (Some(1), Some(false))
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_agent_never_overwrites_the_user_and_an_agent_row_is_marked() {
    let dir = campaign("agent");
    let user = decide(&dir, DECISION, &[]);
    assert_eq!(user.code, 0, "{}", user.stderr);
    let path = dir.join(json(&user)["path"].as_str().unwrap());
    let before = std::fs::read(&path).unwrap();
    let agent = DECISION
        .replace("2026-10-16", "2026-10-17")
        .replace(r#""level":"2b""#, r#""level":"3","actor":"agent""#);
    let o = decide(&dir, &agent, &[]);
    assert_eq!(
        (o.code, key(&o)),
        (1, "err.flow.review.user_decision".to_string()),
        "{}",
        o.stderr
    );
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing written");
    // on a feature the user has not decided, the agent row is written with its actor
    let fresh = campaign("agent_fresh");
    let o = decide(
        &fresh,
        &agent.replace(r#""decided_by":"rev""#, r#""decided_by":"assistant""#),
        &[],
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = std::fs::read_to_string(fresh.join(json(&o)["path"].as_str().unwrap())).unwrap();
    let last = text.lines().last().unwrap();
    assert!(
        last.contains(";assistant;") && last.contains(";agent;"),
        "{last}"
    );
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(fresh);
}

#[test]
fn two_neighbours_within_the_tolerances_keep_their_own_decisions() {
    let dir = campaign("neighbours");
    let csv = dir.join("02 Data/Data Synth/1 - mzMine/DDA_POS/merged/merged_pos.csv");
    let text = std::fs::read_to_string(&csv).unwrap();
    let row = text.lines().find(|l| l.starts_with("15,")).unwrap();
    let near = row.replacen("15,152.0706,3.1,", "915,152.0706,3.15,", 1);
    assert_ne!(near, row);
    std::fs::write(&csv, format!("{}\n{near}\n", text.trim_end())).unwrap();
    assert_eq!(decide(&dir, DECISION, &[]).code, 0);
    let other = DECISION.replace("\"id\":15", "\"id\":915");
    let v = json(&decide(&dir, &other, &[]));
    assert_eq!(
        (v["added"].as_i64(), v["replaced"].as_i64()),
        (Some(1), Some(0))
    );
    let saved = std::fs::read_to_string(dir.join(v["path"].as_str().unwrap())).unwrap();
    for id in ["POS;15;", "POS;915;"] {
        assert_eq!(saved.matches(id).count(), 1, "{id}: {saved}");
    }
    // the user's decision still stops an agent on the same feature
    let agent = other.replace(r#""level":"2b""#, r#""level":"3","actor":"agent""#);
    assert_eq!(
        key(&decide(&dir, &agent, &[])),
        "err.flow.review.user_decision"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn dry_run_writes_nothing() {
    let dir = campaign("dry");
    let o = decide(&dir, DECISION, &["--dry-run"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = json(&o);
    assert_eq!(
        (v["added"].as_i64(), v["written"].as_bool()),
        (Some(1), Some(false))
    );
    let text = std::fs::read_to_string(dir.join(v["path"].as_str().unwrap())).unwrap_or_default();
    assert!(!text.contains("diagnostic ions explained"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn each_failure_has_its_exit_code() {
    let dir = campaign("codes");
    let missing = decide(&dir, &DECISION.replace("\"id\":15", "\"id\":99"), &[]);
    assert_eq!(
        (missing.code, key(&missing)),
        (5, "error.rowNotFound".to_string())
    );
    let rules = decide(
        &dir,
        &DECISION.replace("diagnostic ions explained", ""),
        &[],
    );
    assert_eq!(
        (rules.code, key(&rules)),
        (2, "error.attributio".to_string())
    );
    let actor = decide(
        &dir,
        &DECISION.replace("\"pol\"", "\"actor\":\"robot\",\"pol\""),
        &[],
    );
    assert_eq!(actor.code, 2);
    let nofolder = decide(&dir.join("no_such"), DECISION, &[]);
    assert_eq!(
        (nofolder.code, key(&nofolder)),
        (4, "err.cli.file".to_string())
    );
    assert_eq!(run(vec![dir.to_string_lossy().into_owned()]).code, 2);
    let _ = std::fs::remove_dir_all(dir);
}

/// The decision the «Libraries» tab builds from a library candidate (`tests/golden/attributio/banco/decisione_libreria.json`, made by
/// `mzlab/web/ident-campagna.js`; `tests/test_ident_campagna.py` keeps that file equal to the page's output) gives the golden file: the bytes the site saves.
#[test]
fn the_decision_of_the_libraries_tab_is_the_golden_file() {
    let dir = campaign("libs");
    let golden = repo().join("tests/golden/attributio/banco");
    let text = std::fs::read_to_string(golden.join("decisione_libreria.json")).unwrap();
    let o = decide(&dir, &text, &["--json"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = json(&o);
    let on_disk = std::fs::read_to_string(dir.join(v["path"].as_str().unwrap())).unwrap();
    let want = std::fs::read_to_string(golden.join("feature_decisions_libreria.csv")).unwrap();
    assert_eq!(on_disk, want.replace("\r\n", "\n"));
    let _ = std::fs::remove_dir_all(dir);
}
