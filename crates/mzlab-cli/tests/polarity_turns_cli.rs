//! A polarity-switching run through the real binary: `quant targets`, `raw xic` and `peak qc` with no polarity give the numbers of the polarity of the
//! ion and say it; `trace xic` writes every point and warns.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

#[path = "../../mzlab-feat/tests/common_quant/mod.rs"]
#[allow(dead_code)]
mod common_quant;
use common_quant::{mzml_pol, STEP};

/// 300 scans in turn, one ion: a peak of 50,000 at 7 min in the negative scans, 2,000 in the positive ones.
fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_polturn_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let pols: Vec<i8> = (0..300).map(|i| if i % 2 == 0 { 1 } else { -1 }).collect();
    let scans: Vec<(Vec<f64>, Vec<f64>)> = (0..300)
        .map(|i| {
            let g = (-(i as f64 * STEP - 7.0).powi(2) / 0.08).exp();
            let y = 20.0 + (i * 7 % 5) as f64 + g * if pols[i] > 0 { 2e3 } else { 5e4 };
            (vec![200.0], vec![y])
        })
        .collect();
    std::fs::write(d.join("S_01.mzML"), mzml_pol(&scans, &pols)).unwrap();
    std::fs::write(d.join("free.csv"), "id,mz,rt_min,rt_max\na,200,6,8\n").unwrap();
    std::fs::write(
        d.join("named.csv"),
        "id,mz,rt_min,rt_max,polarity\na,200,6,8,-\n",
    )
    .unwrap();
    d
}

fn cli(at: &Path, args: &[&str]) -> Output {
    let o = Command::new(env!("CARGO_BIN_EXE_mzlab-cli"))
        .args(args)
        .current_dir(at)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&o.stderr)
    );
    o
}

fn json(o: &Output) -> Value {
    serde_json::from_slice(&o.stdout).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn a_question_with_no_polarity_is_answered_in_the_one_of_the_ion() {
    let d = dir();
    let targets = |list: &str| cli(&d, &["quant", "targets", "--targets", list, "S_01.mzML"]);
    let (free, named) = (targets("free.csv"), targets("named.csv"));
    assert_eq!(free.stdout, named.stdout);
    let key = "warn.quant.targets.bothPolarities";
    assert!(
        err(&free).contains(key) && !err(&named).contains(key),
        "{}",
        err(&free)
    );

    let xic = |more: &[&str]| {
        let ask = ["raw", "xic", "S_01.mzML", "--mz", "200", "--rt", "6,8"];
        json(&cli(&d, &[&ask, more].concat()))
    };
    let (free, named) = (xic(&[]), xic(&["--polarity", "-"]));
    let mut row = free["rows"][0].clone();
    assert_eq!(
        row.as_object_mut().unwrap().remove("polarity"),
        Some("-".into())
    );
    assert_eq!(row, named["rows"][0]);
    let said = |v: &Value| {
        v["provenance"]["choices"]
            .to_string()
            .contains("polarity S_01.mzML")
    };
    assert!(said(&free) && !said(&named));

    let qc = [
        "peak",
        "qc",
        "S_01.mzML",
        "--mz",
        "200",
        "--rt",
        "7",
        "--da",
        "0.3",
    ];
    let v = json(&cli(&d, &qc));
    assert_eq!(v["rows"][0]["polarity"], "-", "{v}");
    assert!(v["rows"][0]["height"].as_f64().unwrap() > 4e4, "{v}");

    let trace = ["trace", "xic", "S_01.mzML", "--mz", "200", "--da", "0.3"];
    let both = cli(&d, &trace);
    assert!(err(&both).contains("add --polarity"), "{}", err(&both));
    assert!(String::from_utf8_lossy(&both.stdout).contains("\"both_polarities\":true"));
    let one = cli(&d, &[&trace[..], &["--polarity", "-"]].concat());
    assert!(!err(&one).contains("add --polarity"));
    let _ = std::fs::remove_dir_all(&d);
}
