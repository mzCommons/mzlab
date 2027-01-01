//! `quant.targets@1` through the plan runner on synthetic indexes: the table and the log are the bytes `mzlab-cli quant targets` writes for the
//! same files and parameters, and a second run takes both from the cache unchanged.

use std::path::{Path, PathBuf};

use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;

#[path = "../../mzlab-feat/tests/common_quant/mod.rs"]
#[allow(dead_code)]
pub(crate) mod common_quant;
use common_quant::{mzml, sample, Ion, TARGETS};

fn index(ions: &[Ion], seed: u64) -> Vec<u8> {
    index_bytes(mzml(ions, seed))
}

fn index_bytes(x: Vec<u8>) -> Vec<u8> {
    let mut src = x.clone();
    let p = prepare(&mut src, x.len() as u64, "x.mzML").unwrap();
    build_mzml_to_vec(&p.table, &x, 64 << 20).unwrap().0
}

fn dir() -> PathBuf {
    dir_of("")
}

fn dir_of(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "mzlab_cli_quant_targets{tag}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("S_01.mzidx"), index(&sample(), 1)).unwrap();
    std::fs::write(
        d.join("Blank_01.mzidx"),
        index(&[Ion(200.0, 5.0, 3000.0, 0.1)], 2),
    )
    .unwrap();
    std::fs::write(d.join("targets.csv"), TARGETS).unwrap();
    d
}

fn run(d: &Path) -> String {
    run_with(d, r#""offset":"auto","blank_pattern":"blank*","min_sn":5"#)
}

fn run_with(d: &Path, params: &str) -> String {
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"Blank_01.mzidx","type":"mzidx"}},{{"name":"S_01.mzidx","type":"mzidx"}},{{"name":"targets.csv","type":"report"}}],"steps":[
        {{"id":"q","step":"quant.targets@1","in":{{"raw":["file:Blank_01.mzidx","file:S_01.mzidx"],"targets":"file:targets.csv"}},"params":{{{params}}}}}]}}"#
    );
    let (run, prov) =
        crate::flow::run_plan_cached(plan.as_bytes(), d, &d.join("work"), 1, None, Some(false))
            .unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    prov
}

#[test]
fn the_step_writes_the_bytes_of_the_cli_and_is_cached() {
    let d = dir();
    run(&d);
    let table = std::fs::read(d.join("work/q.csv")).unwrap();
    let log = std::fs::read(d.join("work/q.log.json")).unwrap();
    let at = |f: &str| d.join(f).to_string_lossy().into_owned();
    let args: Vec<String> = vec![
        "--targets".into(),
        at("targets.csv"),
        at("Blank_01.mzidx"),
        at("S_01.mzidx"),
        "--offset".into(),
        "auto".into(),
        "--blank-pattern".into(),
        "blank*".into(),
        "--min-sn".into(),
        "5".into(),
        "--log".into(),
        at("cli.log.json"),
    ];
    let cli = crate::quant_targets_cmd::run(args);
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    assert_eq!(
        cli.stdout, table,
        "the CLI and the step write the same table"
    );
    assert_eq!(std::fs::read(d.join("cli.log.json")).unwrap(), log);
    assert!(String::from_utf8_lossy(&table).contains("S_01.mzidx,clean,"));
    let again = run(&d);
    assert!(again.contains("\"cached\":true"), "{again}");
    assert_eq!(std::fs::read(d.join("work/q.csv")).unwrap(), table);
    let _ = std::fs::remove_dir_all(&d);
}

/// The step with `ions` writes the table and the log of `mzlab-cli quant targets --ions`; its default method values (0, auto) are no value.
#[test]
fn the_step_with_ions_writes_the_bytes_of_the_cli_and_its_defaults_add_nothing() {
    let d = dir_of("_ions");
    run_with(
        &d,
        r#""ions":true,"scan_type":"ems","fill_ms":5,"dwell_ms":0,"scan_s":0"#,
    );
    let table = std::fs::read(d.join("work/q.csv")).unwrap();
    let log = std::fs::read(d.join("work/q.log.json")).unwrap();
    assert!(String::from_utf8_lossy(&table)
        .contains(",area_ions,height_ions,sn_ions,ions_per_cps,ion_source,ion_scan_type\n"));
    let at = |f: &str| d.join(f).to_string_lossy().into_owned();
    let cli = crate::quant_targets_cmd::run(
        [
            "--targets",
            &at("targets.csv"),
            &at("Blank_01.mzidx"),
            &at("S_01.mzidx"),
            "--ions",
            "--scan-type",
            "ems",
            "--set",
            "fill_ms=5",
            "--log",
            &at("cli.log.json"),
        ]
        .map(String::from)
        .to_vec(),
    );
    assert_eq!(cli.code, 0, "{}", cli.stderr);
    assert_eq!(cli.stdout, table);
    assert_eq!(std::fs::read(d.join("cli.log.json")).unwrap(), log);
    // the step defaults alone change nothing: no ion column
    run_with(
        &d,
        r#""ions":false,"scan_type":"auto","fill_ms":0,"mass_hi":0"#,
    );
    assert!(
        !String::from_utf8_lossy(&std::fs::read(d.join("work/q.csv")).unwrap())
            .contains("area_ions")
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_precursor_spelling_requires_matching_ms2_in_the_cli_and_flow() {
    let d = dir_of("_precursors");
    let ions = sample();
    let product = ions[0].0;
    let precursor = ions[4].0;
    // Keep the same peak in both files. Only the sample selected a precursor.
    let selected = format!(
        r#"</scanList><precursorList count="1"><precursor><selectedIonList count="1"><selectedIon><cvParam cvRef="MS" accession="MS:1000744" name="selected ion m/z" value="{precursor}"/></selectedIon></selectedIonList><activation><cvParam cvRef="MS" accession="MS:1000422" name="HCD"/></activation></precursor></precursorList>"#
    );
    let ms2 = String::from_utf8(mzml(&ions, 1))
        .unwrap()
        .replace(
            r#"name="ms level" value="1""#,
            r#"name="ms level" value="2""#,
        )
        .replace("</scanList>", &selected);
    std::fs::write(d.join("S_01.mzidx"), index_bytes(ms2.into_bytes())).unwrap();
    let at = |f: &str| d.join(f).to_string_lossy().into_owned();
    for key in ["precursor", "precursor_mz", "q1"] {
        let csv = format!("id,mz,rt_min,rt_max,{key}\nx,{product},4,6,{precursor}\n");
        let json =
            format!(r#"[{{"id":"x","mz":{product},"rt_min":4,"rt_max":6,"{key}":{precursor}}}]"#);
        for targets in [csv, json] {
            std::fs::write(d.join("targets.csv"), targets).unwrap();
            let cli = crate::quant_targets_cmd::run(vec![
                "--targets".into(),
                at("targets.csv"),
                at("Blank_01.mzidx"),
                at("S_01.mzidx"),
            ]);
            assert_eq!(cli.code, 0, "{}", cli.stderr);
            run_with(&d, "");
            assert_eq!(std::fs::read(d.join("work/q.csv")).unwrap(), cli.stdout);
            let table = std::str::from_utf8(&cli.stdout).unwrap();
            for (file, expected) in [
                ("Blank_01.mzidx", ",no_scans,na,"),
                ("S_01.mzidx", ",ok,detected,"),
            ] {
                let row = table.lines().find(|line| line.starts_with(file)).unwrap();
                assert!(row.contains(expected), "{key} {file} expected {expected}");
            }
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

pub(crate) fn check_windows(quant: &mzlab_core::flow::Instance) {
    use mzlab_core::{idxread::Index, json::Value};
    use mzlab_feat::quant_targets::Params;
    let centre = sample()[0].0;
    let (mz, y): (Vec<_>, Vec<_>) = (-10..=10)
        .map(|k| {
            let x = f64::from(k) / 6.0;
            (
                centre * (1.0 + x * 40e-6),
                1000.0 * (-4.0 * std::f64::consts::LN_2 * x * x).exp(),
            )
        })
        .unzip();
    let bytes = index_bytes(common_quant::mzml_of(&vec![(mz, y); 10]));
    let n = bytes.len() as u64;
    let mut idx = Index::open(bytes, n).unwrap();
    let desc = crate::flow_quant_targets::quant_targets_step();
    let resolved = mzlab_core::flow::canonical(quant, &desc).unwrap();
    let auto = Params::of(&resolved.params).unwrap();
    assert!(auto.da_auto);
    let fixed = Params::of(&[("da".into(), Value::Num(0.01))]).unwrap();
    for (profile, expected) in [(false, 5.0), (true, 40.0)] {
        for scan in std::sync::Arc::make_mut(&mut idx.scans) {
            scan.an = Some("TOFMS".into());
            scan.profile = profile;
        }
        let file = auto.for_file(&mut idx).unwrap();
        assert!((file.half(centre, false) / centre * 1e6 - expected).abs() < 0.1);
        assert_eq!(fixed.for_file(&mut idx).unwrap().half(centre, false), 0.01);
    }
}
