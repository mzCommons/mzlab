//! A re-injection (`-R` in the sample ID) is the same vial injected again: `table.stats` leaves it out of the replicates (default `reinjections: leave_out`, with a
//! `reinjectionLeftOut` warning) or folds it into its first injection (`mean`). Synthetic table: 4 files of condition A (S1, S1-R, S2, S6) and 3 of B.

use mzlab_core::design::{self, Condition, Design, DesignComparison};
use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{self as core_samples, Sample};
use mzlab_feat::flow_compare::plan_text;
use mzlab_feat::flow_stat::stats_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

/// (file, condition, sample ID, re-injection, area of the single feature)
const FILES: [(&str, &str, &str, bool, f64); 7] = [
    ("a1.mzML", "A", "S1", false, 100.0),
    ("a1r.mzML", "A", "S1", true, 140.0),
    ("a2.mzML", "A", "S2", false, 110.0),
    ("a6.mzML", "A", "S6", false, 130.0),
    ("b3.mzML", "B", "S3", false, 300.0),
    ("b4.mzML", "B", "S4", false, 330.0),
    ("b5.mzML", "B", "S5", false, 310.0),
];

fn table(n: usize) -> Vec<u8> {
    let mut t = Aligned::with_capacity(n, 1);
    t.mz.push(200.0);
    t.rt.push(5.0);
    for f in &FILES[..n] {
        t.area.push(f.4);
        t.height.push((f.4 / 10.0) as f32);
        t.apex_rt.push(5.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let origin = Origin {
        inputs: FILES[..n]
            .iter()
            .map(|f| (f.0.to_string(), String::new()))
            .collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn samples(n: usize) -> Vec<u8> {
    let list: Vec<Sample> = FILES[..n]
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let mut s = Sample::new(f.0, &format!("{i:064x}"), i as u32 + 1);
            s.series = f.1.into();
            s.sample_id = f.2.into();
            s.reinjection = f.3;
            s
        })
        .collect();
    core_samples::to_json(&list).into_bytes()
}

fn design_json() -> Vec<u8> {
    let c = |n: &str, replicates| Condition {
        name: n.into(),
        replicates,
        levels: Vec::new(),
    };
    design::to_json(&Design {
        conditions: vec![c("A", 3), c("B", 3)],
        reference: Some("A".into()),
        comparisons: vec![DesignComparison::VsReference],
        factors: Vec::new(),
        batches: Vec::new(),
    })
    .into_bytes()
}

fn run(mode: Option<&str>) -> Value {
    let params: Vec<(String, Value)> = mode
        .map(|m| vec![("reinjections".to_string(), Value::Str(m.into()))])
        .unwrap_or_default();
    let text = stats_text(&params, &table(7), &samples(7), &design_json()).unwrap();
    parse(text.as_bytes()).unwrap()
}

fn warn_codes(doc: &Value) -> Vec<(String, f64)> {
    doc.get("warnings")
        .unwrap()
        .arr()
        .iter()
        .map(|w| {
            (
                w.get("code").unwrap().str().unwrap().to_string(),
                w.get("n").unwrap().f64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn the_default_leaves_the_reinjection_out_and_says_so() {
    let doc = run(None);
    assert_eq!(warn_codes(&doc), [("reinjectionLeftOut".to_string(), 1.0)]);
    // A has 3 samples (S1, S2, S6), B 3: the comparison runs on 3 against 3
    let g = doc.get("groups").unwrap().arr();
    assert_eq!(g[0].get("n").unwrap().f64(), Some(3.0));
}

#[test]
fn mean_folds_it_into_the_first_injection_with_no_warning() {
    let doc = run(Some("mean"));
    assert!(warn_codes(&doc).is_empty());
    assert_eq!(
        doc.get("groups").unwrap().arr()[0].get("n").unwrap().f64(),
        Some(3.0)
    );
    // S1 counts as the mean of 100 and 140: the group differs from the default run
    assert_ne!(
        stats_text(&[], &table(7), &samples(7), &design_json()).unwrap(),
        stats_text(
            &[("reinjections".to_string(), Value::Str("mean".into()))],
            &table(7),
            &samples(7),
            &design_json()
        )
        .unwrap()
    );
}

#[test]
fn two_injections_of_one_sample_do_not_pass_the_replicate_minimum() {
    // A = S1, S1-R, S2 (two samples) against B: three files before, two samples now
    let list = &samples(3);
    let mut t = Aligned::with_capacity(6, 1);
    t.mz.push(200.0);
    t.rt.push(5.0);
    for f in [
        &FILES[0], &FILES[1], &FILES[2], &FILES[4], &FILES[5], &FILES[6],
    ] {
        t.area.push(f.4);
        t.height.push(1.0);
        t.apex_rt.push(5.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let names = [0, 1, 2, 4, 5, 6];
    let origin = Origin {
        inputs: names
            .iter()
            .map(|&i| (FILES[i].0.to_string(), String::new()))
            .collect(),
        ..Origin::default()
    };
    let tab = write_table(&t, &Recipe::default(), &origin);
    let sm: Vec<Sample> = names
        .iter()
        .enumerate()
        .map(|(k, &i)| {
            let mut s = Sample::new(FILES[i].0, &format!("{k:064x}"), k as u32 + 1);
            s.series = FILES[i].1.into();
            s.sample_id = FILES[i].2.into();
            s.reinjection = FILES[i].3;
            s
        })
        .collect();
    let _ = list;
    let text = stats_text(
        &[],
        &tab,
        core_samples::to_json(&sm).as_bytes(),
        &design_json(),
    )
    .unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    let codes: Vec<String> = warn_codes(&doc).into_iter().map(|w| w.0).collect();
    assert!(codes.contains(&"fewReplicates".to_string()), "{text}");
    assert!(codes.contains(&"reinjectionLeftOut".to_string()), "{text}");
}

#[test]
fn an_unknown_mode_is_refused() {
    let params = vec![("reinjections".to_string(), Value::Str("sum".into()))];
    assert!(stats_text(&params, &table(7), &samples(7), &design_json()).is_err());
}

#[test]
fn a_sample_id_read_from_a_name_keeps_its_mark_and_is_still_the_same_vial() {
    let mut list: Vec<Sample> = (0..7)
        .map(|i| {
            let f = FILES[i];
            let mut s = Sample::new(f.0, &format!("{i:064x}"), i as u32 + 1);
            s.series = f.1.into();
            s.sample_id = f.2.into();
            s.reinjection = f.3;
            s
        })
        .collect();
    list[1].sample_id = "S1-R".into();
    let samples = core_samples::to_json(&list).into_bytes();
    let doc = parse(
        stats_text(&[], &table(7), &samples, &design_json())
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(warn_codes(&doc), [("reinjectionLeftOut".to_string(), 1.0)]);
}

#[test]
fn a_comparison_of_two_roles_gives_a_reinjection_no_role() {
    let mut list: Vec<Sample> = (0..7)
        .map(|i| {
            let f = FILES[i];
            let mut s = Sample::new(f.0, &format!("{i:064x}"), i as u32 + 1);
            s.kind = if f.1 == "A" { "dark" } else { "sample" }.into();
            s.set_time(Some(if f.1 == "A" { 0.0 } else { 10.0 }), "min");
            s.sample_id = f.2.into();
            s.reinjection = f.3;
            s
        })
        .collect();
    // two injections of one treated sample
    list[5].sample_id = "S3-R".into();
    list[5].reinjection = true;
    let samples = core_samples::to_json(&list).into_bytes();
    let plan = plan_text(&[], "t.mzfeat", &table(7), Some(&samples)).unwrap();
    let doc = parse(plan.as_bytes()).unwrap();
    let names = |role: &str| {
        let columns = doc
            .get("roles")
            .unwrap()
            .get(role)
            .unwrap()
            .get("columns")
            .unwrap();
        columns
            .arr()
            .iter()
            .map(|c| c.get("name").unwrap().str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(names("reference"), ["a1", "a2", "a6"]);
    assert_eq!(names("treated"), ["b3", "b5"]);
}
