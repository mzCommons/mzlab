//! `mzlab-cli table pfas` on an invented PFAS-like ion and its MS2 (a weak scan, a richer one, one far in RT): the document is `pfas/1` with the formula, the evidence and the choices, the bytes
//! are the ones of `mzlab_feat::flow_pfas::pfas_text` (the function of the browser), `--dry-run` computes no row, and the exit codes are pinned: 2 usage, 4 unreadable input, 1 no feature, 6 `--out`.

use std::path::PathBuf;

use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

use crate::execute;

const F: f64 = 18.99840316273;
const PREC: f64 = 412.9664;
const TABLE: &str = "id,mz,rt,datafile:s:area\n1,412.9664,5.0,1000\n2,301.1234,3.0,500\n";

fn run(args: &[&str]) -> (u8, String, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

fn anion(n: u32) -> f64 {
    f64::from(n) * 12.0 + f64::from(2 * n + 1) * F + 0.000548579909
}

fn spec(index: usize, level: u8, rt: f64, peaks: &[(f64, f32)]) -> Spectrum {
    Spectrum {
        index,
        id: format!("scan={}", index + 1),
        level,
        rt,
        polarity: -1,
        precursor: (level == 2).then_some(PREC),
        mz: peaks.iter().map(|p| p.0).collect(),
        intensity: peaks.iter().map(|p| p.1).collect(),
        ..Spectrum::default()
    }
}

fn files(tag: &str) -> (PathBuf, String, String) {
    let d = std::env::temp_dir().join(format!("mzlab_cli_pfas_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let mut w = MzmlWriter::new(
        Vec::new(),
        &Header {
            run: "pfas".into(),
            ..Default::default()
        },
    )
    .unwrap();
    w.open_spectra(3).unwrap();
    let rich = [
        (anion(1), 30.0),
        (anion(2), 40.0),
        (anion(3), 100.0),
        (anion(4), 60.0),
        (PREC - 43.98983, 80.0),
    ];
    w.spectrum(&spec(0, 1, 5.0, &[(PREC, 1e6)])).unwrap();
    w.spectrum(&spec(1, 2, 5.05, &[(anion(1), 40.0), (250.1234, 100.0)]))
        .unwrap();
    w.spectrum(&spec(2, 2, 5.10, &rich)).unwrap();
    w.close_spectra().unwrap();
    std::fs::write(d.join("s.mzML"), w.finish().unwrap()).unwrap();
    std::fs::write(d.join("t.csv"), TABLE).unwrap();
    let p = |n: &str| d.join(n).to_string_lossy().into_owned();
    (d.clone(), p("t.csv"), p("s.mzML"))
}

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::f64).unwrap()
}

#[test]
fn the_document_has_the_formula_the_evidence_and_the_choices_and_the_bytes_of_the_engine() {
    let (_, t, m) = files("doc");
    let (code, out, err) = run(&["table", "pfas", &t, "--ms2", &m, "--json"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(code, 0);
    let out = out.trim_end_matches('\n').to_string();
    let engine = mzlab_feat::flow_pfas::pfas_text(
        &[],
        TABLE.as_bytes(),
        &[("s.mzML", &std::fs::read(&m).unwrap())],
        usize::MAX,
    )
    .unwrap();
    assert_eq!(
        out, engine,
        "the CLI prints the text the browser module writes"
    );
    let d = parse(out.as_bytes()).unwrap();
    assert_eq!(d.get("format").and_then(Value::str), Some("pfas/1"));
    let a = &d.get("features").unwrap().arr()[0];
    assert_eq!(a.get("formula").and_then(Value::str), Some("C8F15O2"));
    let ms2 = a.get("ms2").unwrap();
    // five fragments, one loss and the ladder: the ion left by the CO2 loss is also the C7F15 fragment
    assert_eq!(
        (
            num(ms2, "scan"),
            num(ms2, "evidence"),
            num(ms2, "cf2_pairs")
        ),
        (3.0, 7.0, 3.0)
    );
    assert!(
        d.get("choices").unwrap().arr().len() >= 3
            && num(d.get("params").unwrap(), "ms2_tol_ppm") == 5.0
    );
    assert!(d.get("features").unwrap().arr()[1]
        .get("ms2")
        .unwrap()
        .is_null());
}

#[test]
fn a_set_value_changes_the_run_and_is_printed_and_dry_run_computes_nothing() {
    let (_, t, m) = files("set");
    let (code, out, _) = run(&["table", "pfas", &t, "--ms2", &m, "--set", "min_rel=50"]);
    assert_eq!(code, 0);
    let d = parse(out.as_bytes()).unwrap();
    assert_eq!(num(d.get("params").unwrap(), "min_rel"), 50.0);
    let (code, plan, _) = run(&["table", "pfas", &t, "--ms2", &m, "--dry-run"]);
    let p = parse(plan.as_bytes()).unwrap();
    assert_eq!(
        (
            code,
            p.get("format").and_then(Value::str),
            num(&p, "examined")
        ),
        (0, Some("pfas-plan/1"), 2.0)
    );
    assert!(p
        .get("features")
        .is_some_and(|f| !matches!(f, Value::Arr(_))));
}

#[test]
fn a_table_over_the_limit_keeps_the_largest_ions_and_warns() {
    let (_, t, m) = files("limit");
    let (code, out, err) = run(&["table", "pfas", &t, "--ms2", &m, "--set", "max_features=1"]);
    let d = parse(out.as_bytes()).unwrap();
    let rows = d.get("features").unwrap().arr();
    assert_eq!((code, rows.len(), num(&d, "table_features")), (0, 1, 2.0));
    assert_eq!(num(&rows[0], "mz"), PREC, "the ion with the largest area");
    assert!(
        err.starts_with("note.table.pfas.features: 1 of 2 "),
        "{err}"
    );
    assert_eq!(run(&["table", "pfas", &t, "--ms2", &m]).2, "");
    let (code, _, err) = run(&["table", "pfas", &t, "--ms2", &m, &m]);
    assert!(code == 2 && err.contains("--ms2 before each"), "{err}");
}

#[test]
fn the_exit_codes_are_pinned() {
    let (d, t, m) = files("exit");
    let none = d.join("none.csv");
    std::fs::write(&none, "id,mz,rt\n").unwrap();
    let (none, out) = (
        none.to_string_lossy().into_owned(),
        d.join("no/such/out.json").to_string_lossy().into_owned(),
    );
    assert_eq!(run(&["table", "pfas"]).0, 2);
    assert_eq!(run(&["table", "pfas", &t, "--set", "oops"]).0, 2);
    assert_eq!(run(&["table", "pfas", &t, "--set", "ion=[M+X]+"]).0, 2);
    assert_eq!(run(&["table", "pfas", "/no/such.csv"]).0, 4);
    assert_eq!(run(&["table", "pfas", &t, "--ms2", "/no/such.mzML"]).0, 4);
    assert_eq!(run(&["table", "pfas", &none, "--ms2", &m]).0, 1);
    assert_eq!(run(&["table", "pfas", &t, "--ms2", &m, "--out", &out]).0, 6);
    let to = d.join("o.json");
    assert_eq!(
        run(&[
            "table",
            "pfas",
            &t,
            "--ms2",
            &m,
            "--out",
            &to.to_string_lossy()
        ])
        .0,
        0
    );
    assert!(std::fs::read_to_string(to)
        .unwrap()
        .starts_with("{\"format\":\"pfas/1\""));
}
