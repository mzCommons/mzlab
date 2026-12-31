//! The replicate rule of `quant.targets` (`replicates` on): three treated files with the peak at the same time and a blank without it keep the
//! target with its evidence; a blank with the peak, a replicate without it, or a run with no blank keep nothing; off, the table and the log have no new
//! column or key. The pass of each file crosses as bytes (`run_both` of the main test is the same path).

use mzlab_core::idxread::Index;
use mzlab_core::json::Value;
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{run, Outcome, HEADER};

mod common_quant;
use common_quant::{mzml, Ion};

const TARGETS: &str = "id,mz,rt_min,rt_max\nprod,200.0,0.0,10.0\nnone,250.0,0.0,10.0\n";

fn index_of(ions: &[Ion], seed: u64) -> Index<Vec<u8>> {
    let m = mzml(ions, seed);
    let mut src = m.clone();
    let p = prepare(&mut src, m.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, &m, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn peak(rt: f64) -> Vec<Ion> {
    vec![Ion(200.0, rt, 20000.0, 0.1), Ion(300.0, 0.0, 0.0, 0.1)]
}

fn go(files: &[(&str, Vec<Ion>)], extra: &[(&str, &str)]) -> Outcome {
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let mut p: Vec<(String, Value)> = vec![("da".into(), Value::Str("0.2".into()))];
    p.extend(
        extra
            .iter()
            .map(|(k, v)| (k.to_string(), Value::Str(v.to_string()))),
    );
    let mut open = |k: usize| Ok(index_of(&files[k].1, k as u64 + 3));
    run(&mut open, &names, TARGETS.as_bytes(), &p).unwrap()
}

fn on() -> Vec<(&'static str, &'static str)> {
    vec![("replicates", "true"), ("blank_pattern", "blank*")]
}

#[test]
fn replicates_with_the_same_apex_and_a_clean_blank_are_kept_with_their_numbers() {
    let files = [
        ("s1.mzML", peak(5.0)),
        ("s2.mzML", peak(5.05)),
        ("s3.mzML", peak(4.95)),
        ("blank1.mzML", vec![Ion(300.0, 0.0, 0.0, 0.1)]),
    ];
    let o = go(&files, &on());
    let head = o.csv.lines().next().unwrap();
    assert!(
        head.starts_with(HEADER)
            && head
                .ends_with(",rep_group,rep_rt,rep_sn,rep_points,rep_height,rep_files,rep_blanks"),
        "{head}"
    );
    let line = |f: &str, id: &str| {
        o.csv
            .lines()
            .find(|l| l.starts_with(&format!("{f},{id},")))
            .unwrap()
            .to_string()
    };
    let kept = line("s2.mzML", "prod");
    assert!(kept.ends_with(",3/3,1"), "{kept}");
    assert!(
        line("s2.mzML", "none").ends_with(",,,,,,,")
            && line("blank1.mzML", "prod").ends_with(",,,,,,,")
    );
    assert!(
        o.log.contains("\"replicates\":{\"rule\":{\"min_sn\":5")
            && o.log.contains("\"target\":\"prod\",\"group\":1"),
        "{}",
        o.log
    );
    assert!(!o.log.contains("\"target\":\"none\",\"group\""));
}

#[test]
fn a_blank_with_the_peak_a_missing_replicate_or_no_blank_keep_nothing() {
    let no = |o: &Outcome| !o.log.contains("\"target\":\"prod\",\"group\"");
    let with_blank = [
        ("s1.mzML", peak(5.0)),
        ("s2.mzML", peak(5.0)),
        ("blank1.mzML", peak(5.05)),
    ];
    assert!(no(&go(&with_blank, &on())));
    let missing = [
        ("s1.mzML", peak(5.0)),
        ("s2.mzML", vec![Ion(300.0, 0.0, 0.0, 0.1)]),
        ("blank1.mzML", vec![Ion(300.0, 0.0, 0.0, 0.1)]),
    ];
    assert!(no(&go(&missing, &on())));
    let none = [("s1.mzML", peak(5.0)), ("s2.mzML", peak(5.0))];
    let o = go(&none, &[("replicates", "true")]);
    assert!(
        no(&o)
            && o.warnings
                .iter()
                .any(|w| w == "warn.quant.targets.replicatesNoBlank"),
        "{:?}",
        o.warnings
    );
}

#[test]
fn groups_are_named_by_globs_and_off_writes_nothing_new() {
    let files = [
        ("a1.mzML", peak(5.0)),
        ("a2.mzML", peak(5.0)),
        ("b1.mzML", peak(5.0)),
        ("b2.mzML", vec![Ion(300.0, 0.0, 0.0, 0.1)]),
        ("blank1.mzML", vec![Ion(300.0, 0.0, 0.0, 0.1)]),
    ];
    let mut p = on();
    p.push(("replicate_groups", "a*;b*"));
    let o = go(&files, &p);
    assert!(
        o.log.contains("\"target\":\"prod\",\"group\":1")
            && !o.log.contains("\"target\":\"prod\",\"group\":2"),
        "{}",
        o.log
    );
    let off = go(&files, &[("blank_pattern", "blank*")]);
    assert_eq!(off.csv.lines().next().unwrap(), HEADER);
    assert!(!off.log.contains("replicates"));
}

#[test]
fn the_passes_written_as_bytes_and_read_back_give_the_same_answer() {
    let files = [
        ("s1.mzML", peak(5.0)),
        ("s2.mzML", peak(5.05)),
        ("blank1.mzML", vec![Ion(300.0, 0.0, 0.0, 0.1)]),
    ];
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let p: Vec<(String, Value)> = [
        ("da", "0.2"),
        ("replicates", "true"),
        ("blank_pattern", "blank*"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), Value::Str(v.to_string())))
    .collect();
    let whole = go(&files, &on());
    let job = mzlab_feat::quant_targets::prepare(&names, TARGETS.as_bytes(), &p).unwrap();
    let mut parts: Vec<_> = (0..names.len())
        .rev()
        .map(|k| {
            let bytes = job
                .file(k, index_of(&files[k].1, k as u64 + 3))
                .unwrap()
                .to_bytes();
            mzlab_feat::quant_targets::FilePass::from_bytes(&bytes).unwrap()
        })
        .collect();
    parts.reverse();
    let joined = job.finish(parts);
    assert_eq!((whole.csv, whole.log), (joined.csv, joined.log));
}
