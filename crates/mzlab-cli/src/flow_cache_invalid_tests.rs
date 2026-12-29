//! What the cache of a run folder gives back after each kind of change, one kind at a time, on the synthetic kinetic series (`quant.targets` for the
//! areas of the parent, then `quant.kinetics`): a role of the sample table, the choice of the parent, the file of the acquisition links (the UV
//! reference), a parameter, a raw file. The step that reads the changed input and every step below it run again; the steps above it are taken from
//! the cache, and `probe_plan` says so before the run does.

use std::path::{Path, PathBuf};

use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::samples::{from_json, to_json};
use mzlab_core::upload::prepare;

use crate::flow_quant_targets_tests::common_quant::{mzml, Ion};

const NAMES: [&str; 6] = ["t0", "a_t5", "a_t10", "a_t20", "a_t30", "a_t45"];
const TIMES: [f64; 6] = [0.0, 5.0, 10.0, 20.0, 30.0, 45.0];

fn index(height: f64, seed: u64) -> Vec<u8> {
    let x = mzml(&[Ion(200.0, 5.0, height, 0.1)], seed);
    let mut src = x.clone();
    let p = prepare(&mut src, x.len() as u64, "x.mzML").unwrap();
    build_mzml_to_vec(&p.table, &x, 64 << 20).unwrap().0
}

fn write_index(d: &Path, i: usize, seed: u64) {
    let h = 100000.0 * (-0.04 * TIMES[i]).exp();
    std::fs::write(d.join(format!("{}.mzidx", NAMES[i])), index(h, seed)).unwrap();
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_cache_inv_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    let mut uv = String::from(
        "file,kind,rt_apex_min,rt_lo_min,rt_hi_min,fwhm_s,height_mau,area_mau_s,snr\n",
    );
    for (i, n) in NAMES.iter().enumerate() {
        write_index(&d, i, 1 + i as u64);
        uv += &format!("{n}.mzML,narrow,4.3,4.2,4.4,6,10,500,90\n");
    }
    std::fs::write(d.join("uv.csv"), uv).unwrap();
    std::fs::write(
        d.join("targets.csv"),
        "id,mz,rt_min,rt_max\nparent,200.0,4.0,6.0\n",
    )
    .unwrap();
    let files: Vec<(String, String, String)> = NAMES
        .iter()
        .map(|n| (format!("{n}.mzML"), String::new(), String::new()))
        .collect();
    std::fs::write(
        d.join("samples.json"),
        to_json(&mzlab_core::samples::propose(&files)),
    )
    .unwrap();
    d
}

fn plan(params: &str) -> String {
    let raws: Vec<String> = NAMES
        .iter()
        .map(|n| format!("{{\"name\":\"{n}.mzidx\",\"type\":\"mzidx\"}}"))
        .collect();
    let refs: Vec<String> = NAMES
        .iter()
        .map(|n| format!("\"file:{n}.mzidx\""))
        .collect();
    format!(
        r#"{{"format":"mzflow/2","inputs":[{},{{"name":"samples.json","type":"samples"}},{{"name":"uv.csv","type":"peaks"}},{{"name":"targets.csv","type":"report"}}],"steps":[
        {{"id":"q","step":"quant.targets@1","in":{{"raw":[{}],"targets":"file:targets.csv"}}}},
        {{"id":"k","step":"quant.kinetics@1","in":{{"areas":"q.table","samples":"file:samples.json","uv":"file:uv.csv"}},"params":{params}}}]}}"#,
        raws.join(","),
        refs.join(",")
    )
}

/// What a run of `params` in `d` reuses and what it computes, as `probe_plan` says it before the run, and the `k.json` it writes.
fn run(d: &Path, params: &str) -> ((usize, usize), String) {
    let text = plan(params);
    let probe = crate::flow::probe_plan(text.as_bytes(), d, &d.join("work")).unwrap();
    let (run, prov) =
        crate::flow::run_plan_cached(text.as_bytes(), d, &d.join("work"), 1, None, Some(false))
            .unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    (
        probe,
        std::fs::read_to_string(d.join("work/k.json")).unwrap(),
    )
}

/// A first run of `tag`, then the same run again: everything reused, the same bytes.
fn warm(tag: &str) -> (PathBuf, String) {
    let d = dir(tag);
    let (probe, first) = run(&d, "{}");
    assert_eq!(probe, (0, 2));
    let (probe, again) = run(&d, "{}");
    assert_eq!((probe, &again), ((2, 0), &first));
    (d, first)
}

#[test]
fn a_role_of_the_sample_table_runs_the_kinetics_and_not_the_areas() {
    let (d, first) = warm("role");
    let mut s = from_json(&std::fs::read(d.join("samples.json")).unwrap()).unwrap();
    s[2].kind = "blank".into();
    std::fs::write(d.join("samples.json"), to_json(&s)).unwrap();
    let (probe, changed) = run(&d, "{}");
    assert_eq!(probe, (1, 1), "the areas do not read the sample table");
    assert_ne!(changed, first, "a blank is not a point of the series");
    // the role back as it was: the cache keeps the last entry of a step, so the kinetics run again, to the first answer
    s[2].kind = "sample".into();
    std::fs::write(d.join("samples.json"), to_json(&s)).unwrap();
    assert_eq!(run(&d, "{}"), ((1, 1), first));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_choice_of_the_parent_runs_the_areas_and_the_kinetics() {
    let (d, first) = warm("parent");
    std::fs::write(
        d.join("targets.csv"),
        "id,mz,rt_min,rt_max\nparent,200.0,4.0,5.5\n",
    )
    .unwrap();
    let (probe, changed) = run(&d, "{}");
    assert_eq!(probe, (0, 2));
    assert!(!changed.is_empty());
    // the window as it was: both steps run again, to the first answer
    std::fs::write(
        d.join("targets.csv"),
        "id,mz,rt_min,rt_max\nparent,200.0,4.0,6.0\n",
    )
    .unwrap();
    assert_eq!(run(&d, "{}"), ((0, 2), first));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_file_of_the_acquisition_links_runs_the_kinetics_and_not_the_areas() {
    let (d, first) = warm("links");
    let uv = std::fs::read_to_string(d.join("uv.csv"))
        .unwrap()
        .replacen(",500,90", ",650,90", 1);
    std::fs::write(d.join("uv.csv"), uv).unwrap();
    let (probe, changed) = run(&d, "{}");
    assert_eq!(probe, (1, 1), "the areas do not read the UV reference");
    assert_ne!(changed, first, "one injection factor moved");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_parameter_runs_its_step_and_not_the_one_above() {
    let (d, first) = warm("param");
    let (probe, changed) = run(&d, r#"{"boot":50}"#);
    assert_eq!(probe, (1, 1), "the areas have no `boot`");
    assert_ne!(changed, first);
    // the parameter as the plan had it: the kinetics run again, to the first answer
    assert_eq!(run(&d, "{}"), ((1, 1), first));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_raw_file_that_changed_runs_every_step_below_it() {
    let (d, first) = warm("raw");
    write_index(&d, 3, 99);
    let (probe, changed) = run(&d, "{}");
    assert_eq!(probe, (0, 2));
    assert_ne!(changed, first, "other noise, other area");
    let _ = std::fs::remove_dir_all(&d);
}
