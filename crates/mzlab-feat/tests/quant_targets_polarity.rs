//! `quant.targets` on runs that switch polarity: a target that names none has the numbers of the same target with its polarity, one polarity for the
//! whole run, and the log says which. Runs of one polarity, or of one after the other, are read as they were.

use mzlab_core::idxread::Index;
use mzlab_core::json::{self, Value};
use mzlab_core::mzidx::build_mzml_to_vec;
use mzlab_core::upload::prepare;
use mzlab_feat::quant_targets::{run, Outcome};

#[allow(dead_code)]
mod common_quant;
use common_quant::{mzml_pol, Ion, STEP};

const WARN: &str = "warn.quant.targets.bothPolarities";

/// A run of 400 scans, each with the ions of its own polarity (`true` = positive) on a small uneven background.
fn file(pols: &[i8], ions: &[(bool, Ion)]) -> Vec<u8> {
    let scans: Vec<(Vec<f64>, Vec<f64>)> = (0..pols.len())
        .map(|i| {
            let rt = i as f64 * STEP;
            let mut p: Vec<(f64, f64)> = (ions.iter())
                .filter(|(positive, _)| *positive == (pols[i] > 0))
                .map(|(_, o)| {
                    let g = o.2 * (-(rt - o.1).powi(2) / (2.0 * o.3 * o.3)).exp();
                    (o.0, g + 20.0 + (i * 7 % 5) as f64)
                })
                .collect();
            p.sort_by(|a, b| a.0.total_cmp(&b.0));
            p.into_iter().unzip()
        })
        .collect();
    mzml_pol(&scans, pols)
}

fn turns(cycle: &[i8]) -> Vec<i8> {
    cycle.iter().copied().cycle().take(400).collect()
}

fn index(mzml: &[u8]) -> Index<Vec<u8>> {
    let mut src = mzml.to_vec();
    let p = prepare(&mut src, mzml.len() as u64, "x.mzML").unwrap();
    let bytes = build_mzml_to_vec(&p.table, mzml, 64 << 20).unwrap().0;
    let n = bytes.len() as u64;
    Index::open(bytes, n).unwrap()
}

fn go(files: &[(&str, Vec<u8>)], targets: &str, params: &[(&str, &str)]) -> Outcome {
    let names: Vec<String> = files.iter().map(|f| f.0.to_string()).collect();
    let params: Vec<(String, Value)> = (params.iter())
        .map(|(k, v)| (k.to_string(), Value::Str(v.to_string())))
        .collect();
    let mut open = |k: usize| Ok(index(&files[k].1));
    run(&mut open, &names, targets.as_bytes(), &params).unwrap()
}

/// The table without its ids, so that the rows of two lists compare.
fn numbers(o: &Outcome) -> Vec<String> {
    let cells = |l: &str| l.splitn(3, ',').nth(2).unwrap().to_string();
    o.csv.lines().map(cells).collect()
}

fn choices(o: &Outcome) -> Vec<(String, String)> {
    let v = json::parse(o.log.as_bytes()).unwrap();
    let text = |c: &Value, k: &str| c.get(k).and_then(Value::str).unwrap().to_string();
    (v.get("choices").unwrap().arr().iter())
        .map(|c| (text(c, "key"), text(c, "value")))
        .filter(|c| c.0.starts_with("polarity"))
        .collect()
}

const FREE: &str = "id,mz,rt_min,rt_max\na,301,8,12\nb,205,4,8\n";
const NAMED: &str = "id,mz,rt_min,rt_max,polarity\na,301,8,12,+\nb,205,4,8,-\n";

fn ions(k: f64) -> Vec<(bool, Ion)> {
    vec![
        (true, Ion(301.0, 10.0, 1e5 * k, 0.3)),
        (false, Ion(205.0, 6.0, 4e4 * k, 0.3)),
        (false, Ion(301.0, 10.4, 9e2, 0.3)),
        (true, Ion(205.0, 6.2, 9e2, 0.3)),
    ]
}

#[test]
fn a_target_without_a_polarity_has_the_numbers_of_its_own_one() {
    // one scan each, two each (two scan events), and a few negative scans along a positive run
    for cycle in [&[1, -1][..], &[1, 1, -1, -1], &[1, 1, 1, -1]] {
        let files = [
            ("t0.mzML", file(&turns(cycle), &ions(1.0))),
            ("t1.mzML", file(&turns(cycle), &ions(0.5))),
        ];
        for p in [
            &[][..],
            &[("ions", "true"), ("scan_type", "sim"), ("dwell_ms", "50")],
        ] {
            let (free, named) = (go(&files, FREE, p), go(&files, NAMED, p));
            assert_eq!(numbers(&free), numbers(&named), "{cycle:?}");
            assert!(
                free.csv
                    .lines()
                    .skip(1)
                    .all(|l| l.contains(",ok,detected,")),
                "{}",
                free.csv
            );
            assert_eq!(free.warnings, [WARN]);
            assert!(named.warnings.is_empty(), "{:?}", named.warnings);
            let said = [("polarity.+", "a"), ("polarity.-", "b")];
            assert_eq!(choices(&free), said.map(|(k, v)| (k.into(), v.into())));
            assert!(choices(&named).is_empty());
            // the files of the log are those of the run that names the polarities
            let files = |o: &Outcome| {
                let v = json::parse(o.log.as_bytes()).unwrap();
                format!("{:?}", v.get("files").unwrap())
            };
            assert_eq!(files(&free), files(&named));
        }
    }
}

#[test]
fn the_run_keeps_one_polarity_for_a_target() {
    // in the second file the product is gone and only the small negative ion is left: its row stays the positive one
    let gone = vec![
        (true, Ion(301.0, 10.0, 0.0, 0.3)),
        (false, Ion(301.0, 10.4, 9e2, 0.3)),
    ];
    let files = [
        ("t0.mzML", file(&turns(&[1, -1]), &ions(1.0))),
        ("t9.mzML", file(&turns(&[1, -1]), &gone)),
    ];
    let list = "id,mz,rt_min,rt_max\na,301,8,12\n";
    let o = go(&files, list, &[]);
    let named = go(&files, "id,mz,rt_min,rt_max,polarity\na,301,8,12,+\n", &[]);
    assert_eq!(numbers(&o), numbers(&named));
    // a blank does not decide
    let loud = vec![
        (false, Ion(301.0, 10.4, 9e6, 0.3)),
        (true, Ion(301.0, 10.0, 0.0, 0.3)),
    ];
    let with_blank = [
        files[0].clone(),
        ("blank.mzML", file(&turns(&[1, -1]), &loud)),
    ];
    let o = go(&with_blank, list, &[("blank_pattern", "blank*")]);
    assert_eq!(choices(&o), [("polarity.+".to_string(), "a".to_string())]);
}

#[test]
fn the_standards_decide_the_polarity_and_a_louder_sample_does_not() {
    // positive in the standards; the matrix of the samples has a peak 90 times larger at the same m/z and time in negative
    let std = |k: f64| {
        vec![
            (true, Ion(301.0, 10.0, 1e5 * k, 0.3)),
            (false, Ion(301.0, 10.4, 9e2, 0.3)),
        ]
    };
    let mut dirty = std(0.2);
    dirty.push((false, Ion(301.0, 10.4, 9e6, 0.3)));
    let run = |ions: &[(bool, Ion)]| file(&turns(&[1, -1]), ions);
    let named = "id,mz,rt_min,rt_max,polarity\na,301,8,12,+\nb,205,4,8,-\n";
    // the names tell the standards, or the parameter does
    for (first, p) in [
        ("STD_1ppm.mzML", &[][..]),
        ("mix1.mzML", &[("standards", "mix*")]),
    ] {
        let mut low = std(1.0);
        low.push((false, Ion(205.0, 6.0, 0.0, 0.3)));
        let mut sample = dirty.clone();
        sample.push((false, Ion(205.0, 6.0, 4e4, 0.3)));
        let files = [(first, run(&low)), ("w1.mzML", run(&sample))];
        let o = go(&files, FREE, p);
        assert_eq!(numbers(&o), numbers(&go(&files, named, p)));
        // `b` is in no standard: the samples decide
        let said = [("polarity.+", "a"), ("polarity.-", "b")];
        assert_eq!(choices(&o), said.map(|(k, v)| (k.into(), v.into())));
    }
}

#[test]
fn the_references_are_measured_in_their_own_polarity() {
    let list = |pol: &str| {
        format!("id,mz,rt_min,rt_max,polarity,role\nis,301,8,12,{pol},standard\na,301,8.5,11.5,{pol},\n")
    };
    let mut moved = ions(1.0);
    for (_, o) in moved.iter_mut() {
        (o.0, o.1, o.3) = (o.0 + 0.2, o.1 + 0.3, 0.12);
    }
    let files = [("t0.mzML", file(&turns(&[1, -1]), &moved))];
    let p = [("offset", "auto"), ("rt_ref", "auto@10"), ("da", "0.3")];
    let (free, named) = (go(&files, &list(""), &p), go(&files, &list("+"), &p));
    assert_eq!(numbers(&free), numbers(&named));
    assert_eq!(free.warnings, [WARN]);
    assert!(
        free.csv.lines().skip(1).all(|l| l.ends_with(",0.2,0.3")),
        "{}",
        free.csv
    );
}

#[test]
fn a_run_that_does_not_switch_is_read_whole() {
    let one = file(&turns(&[1]), &ions(1.0));
    let mut halves = vec![1; 200];
    halves.extend([-1; 200]);
    let two = file(
        &halves,
        &[
            (true, Ion(301.0, 5.0, 1e5, 0.3)),
            (false, Ion(205.0, 15.0, 1e5, 0.3)),
        ],
    );
    let o = go(
        &[("one.mzML", one), ("two.mzML", two)],
        "id,mz,rt_min,rt_max\na,301,3,12\nb,205,4,18\n",
        &[],
    );
    assert!(!o.warnings.contains(&WARN.to_string()) && choices(&o).is_empty());
    assert!(o.csv.contains("two.mzML,b,") && o.log.contains("\"polarity\":\"any\""));
}
