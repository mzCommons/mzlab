//! `mzlab-cli method check` on the synthetic `.dam` files of `tools/dam_reference.py` and the synthetic `.wiff` of `tools/wiff_riferimento.py` (a product-ion
//! sample): the rows, the exit codes (0 match, 1 differs, 4 unreadable method, 2 usage) and the same rows as `methodcheck::check_against`.
//! Without python3 the tests skip locally; `MZLAB_GOLDEN_STRICT=1`, `CI` or `GITHUB_ACTIONS` make that a failure.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use mzlab_core::json::{parse, Value};

use crate::execute;

fn tool(script: &str, dir: &Path) -> bool {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    Command::new("python3")
        .arg(tools.join(script))
        .arg(dir)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// (the `.wiff`, the folder of the `.dam` files). Written once per process: the tests run in parallel, and a second one would read a file the first is still writing.
fn fixture() -> Option<(PathBuf, PathBuf)> {
    static MADE: OnceLock<Option<(PathBuf, PathBuf)>> = OnceLock::new();
    MADE.get_or_init(make).clone()
}

fn make() -> Option<(PathBuf, PathBuf)> {
    let base = std::env::temp_dir().join(format!("mzlab_cli_mcheck_{}", std::process::id()));
    let (wiff_dir, dam_dir) = (base.join("wiff"), base.join("dam"));
    let wiff = wiff_dir.join("dispersione.wiff");
    if tool("wiff_riferimento.py", &wiff_dir) && tool("dam_reference.py", &dam_dir) && wiff.exists()
    {
        return Some((wiff, dam_dir));
    }
    // CI must run these tests: a missing python3 there is a failure, not a skip
    assert!(
        ["MZLAB_GOLDEN_STRICT", "CI", "GITHUB_ACTIONS"]
            .iter()
            .all(|k| std::env::var(k).is_err()),
        "python3 not available"
    );
    eprintln!("skipped: python3 not available");
    None
}

fn run(a: &[&str]) -> crate::Outcome {
    execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn check(dam: &Path, name: &str, wiff: &Path) -> crate::Outcome {
    run(&[
        "method",
        "check",
        &dam.join(name).to_string_lossy(),
        &wiff.to_string_lossy(),
    ])
}

/// The document: with exit 1 the harness wraps it as the `report` of an `error/1` (as `file validate` does).
fn doc(o: &crate::Outcome) -> Value {
    let v = parse(&o.stdout)
        .unwrap_or_else(|e| panic!("not JSON ({e:?}): {}", String::from_utf8_lossy(&o.stdout)));
    match v.get("report") {
        Some(r) if v.get("schema").and_then(Value::str) == Some("error/1") => r.clone(),
        _ => v,
    }
}

#[test]
fn a_method_of_another_type_differs_and_the_rows_say_so() {
    let Some((wiff, dam)) = fixture() else { return };
    let o = check(&dam, "MRM prova.dam", &wiff);
    assert_eq!(o.code, 1, "{}", o.stderr);
    let d = doc(&o);
    assert_eq!(
        d.get("schema").and_then(Value::str),
        Some("method_check/1"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    assert_eq!(d.get("status").and_then(Value::str), Some("differs"));
    let rows = d.get("checks").unwrap().arr()[0].get("rows").unwrap().arr();
    assert_eq!(
        rows[0].get("status").and_then(Value::str),
        Some("diff"),
        "the first row is the type of experiment"
    );
}

#[test]
fn each_item_of_the_file_is_checked_and_the_count_is_their_sum() {
    let Some((wiff, dam)) = fixture() else { return };
    let o = check(&dam, "MS2 EPI.dam", &wiff);
    let d = doc(&o);
    let items = d.get("checks").unwrap().arr();
    let ms2 = items
        .iter()
        .find(|c| c.get("kind").and_then(Value::str) == Some("ms2"))
        .expect("the product-ion item");
    assert_eq!(
        ms2.get("rows").unwrap().arr()[0]
            .get("status")
            .and_then(Value::str),
        Some("ok"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let sum: f64 = items
        .iter()
        .filter_map(|c| c.get("differences").and_then(Value::f64))
        .sum();
    assert_eq!(d.get("differences").and_then(Value::f64), Some(sum));
    assert_eq!(o.code, u8::from(sum > 0.0));
}

#[test]
fn a_method_that_cannot_be_read_is_exit_4_and_the_usage_errors_are_exit_2() {
    let Some((wiff, dam)) = fixture() else { return };
    assert_eq!(check(&dam, "garbage.dam", &wiff).code, 4);
    assert_eq!(run(&["method", "check", &wiff.to_string_lossy()]).code, 2);
    assert_eq!(run(&["method", "check", "--sample"]).code, 2);
}

/// METHOD-LOAD-MEMO-THERMO-ENGINE: a Thermo `.meth` (the synthetic Fusion summary of `tools/meth_sintetico.py`) is a method like a `.dam`:
/// the rows are written with its name, a scan method against a product-ion sample differs in nothing it cannot compare, and a broken `.meth` is exit 4.
#[test]
fn a_thermo_meth_is_checked_like_a_dam_and_a_broken_one_is_exit_4() {
    let Some((wiff, dam)) = fixture() else { return };
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let out = dam.join("fusion.meth");
    let made = Command::new("python3")
        .arg(tools.join("meth_sintetico.py"))
        .arg(&out)
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(made && out.exists(), "meth_sintetico.py wrote no file");
    let o = run(&[
        "method",
        "check",
        &out.to_string_lossy(),
        &wiff.to_string_lossy(),
    ]);
    assert!(o.code <= 1, "{} {}", o.code, o.stderr);
    let d = doc(&o);
    assert_eq!(d.get("schema").and_then(Value::str), Some("method_check/1"));
    assert_eq!(d.get("method").and_then(Value::str), Some("fusion.meth"));
    assert_eq!(check(&dam, "garbage.dam", &wiff).code, 4);
    let bad = dam.join("broken.meth");
    std::fs::write(&bad, b"not a container").unwrap();
    assert_eq!(
        run(&[
            "method",
            "check",
            &bad.to_string_lossy(),
            &wiff.to_string_lossy()
        ])
        .code,
        4
    );
}

/// METHOD-LOAD-AGILENT-M: a `.m` folder is checked against the `.D` run (synthetic folders of `tools/agilent_sintetico.py`): a run that records another method
/// file gets one `na` row; the same name compares each compound's ions with the SIM ions of the run (the rows of `agilent::quant::check`).
#[test]
fn a_m_folder_is_checked_against_a_d_run_where_the_names_allow() {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools");
    let base = std::env::temp_dir().join(format!("mzlab_cli_mfolder_{}", std::process::id()));
    let code = "import sys; sys.path.insert(0, sys.argv[1]); import agilent_sintetico as a; from pathlib import Path; r = Path(sys.argv[2]); \
                a.write(r, 'same.D', 30, 'C:\\\\Methods\\\\Metodo prova per SIM.M', (108.1, 111.0, 200.0)); a.write(r, 'other.D', 30, 'Another.M', (108.1,)); \
                a.write_method_m(r, 'Metodo prova per SIM.m')";
    let made = Command::new("python3")
        .args([
            "-c",
            code,
            &tools.to_string_lossy(),
            &base.to_string_lossy(),
        ])
        .output()
        .is_ok_and(|o| o.status.success());
    if !made {
        // CI must run this: a missing python3 there is a failure, not a skip
        assert!(
            ["MZLAB_GOLDEN_STRICT", "CI", "GITHUB_ACTIONS"]
                .iter()
                .all(|k| std::env::var(k).is_err()),
            "python3 not available"
        );
        return;
    }
    let m = base.join("Metodo prova per SIM.m");
    let rows = |d: &str| {
        let o = run(&[
            "method",
            "check",
            &m.to_string_lossy(),
            &base.join(d).to_string_lossy(),
        ]);
        let v = doc(&o);
        assert_eq!(
            v.get("method").and_then(Value::str),
            Some("Metodo prova per SIM.m"),
            "{} {}",
            o.stderr,
            String::from_utf8_lossy(&o.stdout)
        );
        let status = v.get("status").and_then(Value::str).unwrap().to_string();
        (
            (o.code, status),
            v.get("checks").unwrap().arr()[0]
                .get("rows")
                .unwrap()
                .arr()
                .iter()
                .map(|r| {
                    r.get("status")
                        .and_then(Value::str)
                        .unwrap_or("")
                        .to_string()
                })
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        rows("other.D"),
        ((0, "not_compared".into()), vec!["na".to_string()])
    );
    // composto-a: 108.1 and 135.1 (135.1 is not in the SIM list), composto-b: 111
    assert_eq!(
        rows("same.D"),
        (
            (1, "differs".into()),
            ["ok", "diff", "ok"].map(String::from).to_vec()
        )
    );
}

/// METHOD-LOAD-WATERS: a MassLynx `.EXP` (synthetic files of `tools/exp_sintetico.py`) is a method like a `.dam`: checked with its rows, a cut or foreign file is exit 4.
#[test]
fn a_waters_exp_is_checked_like_a_dam_and_a_cut_one_is_exit_4() {
    let Some((wiff, dam)) = fixture() else { return };
    let dir = dam.with_file_name("exp");
    assert!(
        tool("exp_sintetico.py", &dir),
        "exp_sintetico.py wrote no file"
    );
    let o = check(&dir, "product.EXP", &wiff);
    assert_eq!(o.code, 1, "{}", o.stderr);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    let d = doc(&o);
    assert_eq!(d.get("method").and_then(Value::str), Some("product.EXP"));
    assert!(
        text.contains("chk.runTime") && !text.contains("chk.pda"),
        "{text}"
    );
    for bad in ["cut.EXP", "other.EXP"] {
        assert_eq!(check(&dir, bad, &wiff).code, 4, "{bad}");
    }
}

/// METHOD-LOAD-SHIMADZU: a `.lcm` of a triple quadrupole (synthetic files of `tools/lcm_sintetico.py`) is a method like a `.dam`; a cut file, a type never seen and the method of another instrument are exit 4 with the reason.
#[test]
fn a_shimadzu_lcm_is_checked_like_a_dam_and_what_is_not_read_is_exit_4() {
    let Some((wiff, dam)) = fixture() else { return };
    let dir = dam.with_file_name("lcm");
    assert!(
        tool("lcm_sintetico.py", &dir),
        "lcm_sintetico.py wrote no file"
    );
    // a run that names its instrument: the maker of the method is compared with it
    let named = wiff.with_file_name("epi3200.wiff");
    let o = check(&dir, "product.lcm", &named);
    assert_eq!(o.code, 1, "{}", o.stderr);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    assert_eq!(
        doc(&o).get("method").and_then(Value::str),
        Some("product.lcm")
    );
    assert!(
        text.contains("chk.runTime") && text.contains("Shimadzu"),
        "{text}"
    );
    for (bad, why) in [
        ("cut.lcm", "600 of 1642 bytes"),
        (
            "q3scan.lcm",
            "event 1 is of a type that is not known yet (3)",
        ),
        ("single.lcm", "Shimadzu 2020"),
        ("other.lcm", "no method of a Shimadzu mass spectrometer"),
    ] {
        let o = check(&dir, bad, &wiff);
        assert_eq!(o.code, 4, "{bad}");
        assert!(o.stderr.contains(why), "{bad}: {}", o.stderr);
    }
}
