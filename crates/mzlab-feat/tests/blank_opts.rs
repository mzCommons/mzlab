//! The options of the blank rule (quantity, blank statistic, scope, subtraction) and the QC CV that counts the missing files as 0.

use mzlab_core::json::parse;
use mzlab_feat::filters::{self, Rule};
use mzlab_feat::filters_blank::{qc_cv_percent, BlankOpts, Quantity, Scope, Stat};
use mzlab_feat::norm::Method;
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::CELL_FILLED;
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_NA};
use mzlab_feat::view;

/// Files: two blanks, two samples, three QC. `cells[row][file]` = (area, height).
fn table(kinds: &[&str], cells: &[Vec<(f64, f32)>]) -> (Aligned, Vec<Sample>) {
    let names: Vec<(String, String)> = (0..kinds.len())
        .map(|k| (format!("f{k}.mzML"), "00".repeat(32)))
        .collect();
    let mut s = propose(&names);
    for (x, k) in s.iter_mut().zip(kinds) {
        x.kind = (*k).into();
    }
    let mut t = Aligned::with_capacity(kinds.len(), cells.len());
    for (row, r) in cells.iter().enumerate() {
        t.mz.push(200.0 + row as f64);
        t.rt.push(5.0);
        for &(a, h) in r {
            t.area.push(a);
            t.height.push(h);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    (t, s)
}

fn opts(quantity: Quantity, stat: Stat, scope: Scope, subtract: bool) -> BlankOpts {
    BlankOpts {
        quantity,
        stat,
        scope,
        subtract,
        ..BlankOpts::default()
    }
}

const KINDS: [&str; 4] = ["blank", "blank", "sample", "sample"];

#[test]
fn blank_max_versus_mean() {
    // blanks 100 and 0: mean 50, max 100; best sample 250
    let (t, s) = table(
        &KINDS,
        &[vec![(100.0, 1.0), (0.0, 0.0), (250.0, 1.0), (10.0, 1.0)]],
    );
    let run = |st| {
        filters::apply(
            &t,
            &s,
            &[Rule::BlankWith(
                3.0,
                opts(Quantity::Area, st, Scope::MaxFeature, false),
            )],
        )
        .unwrap()
    };
    assert_eq!(run(Stat::Mean), vec![0]); // 250 >= 3 * 50
    assert_eq!(run(Stat::Max), vec![1]); // 250 < 3 * 100
}

#[test]
fn a_blank_that_did_not_measure_the_row_is_left_out() {
    // the second blank ended before the row: the level is 100, not the mean of 100 and 0
    let (mut t, s) = table(
        &KINDS,
        &[vec![
            (100.0, 1.0),
            (f64::NAN, 0.0),
            (250.0, 1.0),
            (10.0, 1.0),
        ]],
    );
    t.state[1] = CELL_NA;
    let o = opts(Quantity::Area, Stat::Mean, Scope::MaxFeature, false);
    let kept = |t: &Aligned, rule| filters::apply(t, &s, &[rule]).unwrap() == [0];
    assert!(!kept(&t, Rule::BlankWith(3.0, o)));
    assert!(!kept(&t, Rule::Blank(3.0)));
    // with an area in no blank there is nothing to compare with
    (t.area[0], t.state[0]) = (f64::NAN, CELL_NA);
    assert!(kept(&t, Rule::BlankWith(3.0, o)));
}

#[test]
fn height_versus_area() {
    // by area the sample is 3 times the blank (kept), by height it is not
    let (t, s) = table(
        &KINDS,
        &[vec![
            (100.0, 50.0),
            (100.0, 50.0),
            (300.0, 60.0),
            (0.0, 0.0),
        ]],
    );
    let run = |q| {
        filters::apply(
            &t,
            &s,
            &[Rule::BlankWith(
                3.0,
                opts(q, Stat::Mean, Scope::MaxFeature, false),
            )],
        )
        .unwrap()
    };
    assert_eq!(run(Quantity::Area), vec![0]);
    assert_eq!(run(Quantity::Height), vec![1]);
}

#[test]
fn fold_three_and_fold_one_and_the_floor() {
    let (t, s) = table(
        &KINDS,
        &[vec![(100.0, 1.0), (100.0, 1.0), (200.0, 1.0), (0.0, 0.0)]],
    );
    let run = |f| {
        filters::apply(
            &t,
            &s,
            &[Rule::BlankWith(
                f,
                opts(Quantity::Area, Stat::Max, Scope::MaxFeature, false),
            )],
        )
        .unwrap()
    };
    assert_eq!(run(1.0), vec![0]);
    assert_eq!(run(3.0), vec![1]);
    assert_eq!(run(0.2), vec![0], "fold under 1 is read as 1");
    assert_eq!(run(2.0), vec![0], ">= at the limit");
}

#[test]
fn each_feature_needs_every_sample_to_clear_the_blank() {
    let (t, s) = table(
        &KINDS,
        &[vec![(100.0, 1.0), (100.0, 1.0), (500.0, 1.0), (150.0, 1.0)]],
    );
    let run = |sc| {
        filters::apply(
            &t,
            &s,
            &[Rule::BlankWith(
                2.0,
                opts(Quantity::Area, Stat::Mean, sc, false),
            )],
        )
        .unwrap()
    };
    assert_eq!(run(Scope::MaxFeature), vec![0]);
    assert_eq!(run(Scope::EachFeature), vec![1]);
}

#[test]
fn subtraction_takes_the_blank_once_and_leaves_the_blanks() {
    // blank 10 000, samples 60 000 and 120 000, fold 5: the rule needs 50 000, the view shows sample minus blank
    let (t, s) = table(
        &KINDS,
        &[
            vec![
                (10000.0, 1.0),
                (10000.0, 1.0),
                (60000.0, 1.0),
                (120000.0, 1.0),
            ],
            vec![
                (10000.0, 1.0),
                (10000.0, 1.0),
                (4000.0, 1.0),
                (120000.0, 1.0),
            ],
        ],
    );
    let rule = Rule::BlankWith(
        5.0,
        opts(Quantity::Area, Stat::Mean, Scope::MaxFeature, true),
    );
    let v = view::build(&t, &s, &Method::None, &[rule]).unwrap();
    assert_eq!(v.rows, vec![0, 1]);
    assert_eq!(v.area_at(&t, 0, 2), Some(50000.0));
    assert_eq!(v.area_at(&t, 0, 3), Some(110000.0));
    assert_eq!(
        v.area_at(&t, 0, 0),
        Some(10000.0),
        "blanks stay as they are"
    );
    assert_eq!(v.area_at(&t, 1, 2), Some(0.0), "never below 0");
    let (t, s) = table(
        &KINDS,
        &[vec![(100.0, 1.0), (100.0, 1.0), (350.0, 1.0), (250.0, 1.0)]],
    );
    // the subtraction on heights is accepted (it was refused before AU-7)
    let h = Rule::BlankWith(
        3.0,
        opts(Quantity::Height, Stat::Mean, Scope::MaxFeature, true),
    );
    let v = view::build(&t, &s, &Method::None, &[h]).unwrap();
    assert_eq!(
        v.height_at(&t, 0, 3),
        Some(0.0),
        "heights 1 - 1 are floored at 0"
    );
}

#[test]
fn defaults_are_the_plain_rules_in_json() {
    let v =
        parse(br#"[{"rule":"blank","value":3},{"rule":"qc_cv_max","value":20,"qc_min_files":3}]"#)
            .unwrap();
    let rules = filters::from_json(&v).unwrap();
    assert_eq!(rules, vec![Rule::Blank(3.0), Rule::QcCv(20.0, 3)]);
    let again = parse(filters::to_json(&rules).as_bytes()).unwrap();
    assert_eq!(filters::from_json(&again).unwrap(), rules);
    let v = parse(br#"[{"rule":"blank","value":0.5,"statistic":"max","subtract":true},{"rule":"qc_cv_max","value":20,"qc_zero":true}]"#).unwrap();
    let rules = filters::from_json(&v).unwrap();
    assert_eq!(
        rules[0],
        Rule::BlankWith(
            1.0,
            opts(Quantity::Area, Stat::Max, Scope::MaxFeature, true)
        )
    );
    assert_eq!(rules[1], Rule::QcCvZero(20.0, 3));
    let again = parse(filters::to_json(&rules).as_bytes()).unwrap();
    assert_eq!(filters::from_json(&again).unwrap(), rules);
}

#[test]
fn qc_cv_counts_a_missing_file_as_zero_and_needs_two_qc() {
    let kinds = ["qc", "qc", "qc", "sample"];
    let (t, _) = table(
        &kinds,
        &[vec![(100.0, 1.0), (100.0, 1.0), (0.0, 0.0), (1.0, 1.0)]],
    );
    // values 100, 100, 0: mean 66.67, sample sd 57.74 -> 86.6 %
    let cv = qc_cv_percent(&t, 0, &[0, 1, 2]).unwrap();
    assert!((cv - 86.602_540).abs() < 1e-4, "{cv}");
    assert_eq!(
        qc_cv_percent(&t, 0, &[0]),
        None,
        "one QC file: empty, not 0"
    );
    assert_eq!(qc_cv_percent(&t, 0, &[]), None);
    let (t, s) = table(
        &kinds,
        &[vec![(100.0, 1.0), (100.0, 1.0), (0.0, 0.0), (1.0, 1.0)]],
    );
    assert_eq!(
        filters::apply(&t, &s, &[Rule::QcCvZero(80.0, 3)]).unwrap(),
        vec![1]
    );
    assert_eq!(
        filters::apply(&t, &s, &[Rule::QcCvZero(90.0, 3)]).unwrap(),
        vec![0]
    );
    // the old rule needs 3 peaks and rejects the row regardless
    assert_eq!(
        filters::apply(&t, &s, &[Rule::QcCv(90.0, 3)]).unwrap(),
        vec![1]
    );
}

#[test]
fn detected_only_ignores_a_gap_filled_blank_cell() {
    // the blank at file 0 was filled (area 100), the one at file 1 was detected (100): every cell gives the mean 100 (250 < 3 x 100), detected only gives 50 (250 >= 3 x 50)
    let (mut t, s) = table(
        &KINDS,
        &[vec![(100.0, 1.0), (100.0, 1.0), (250.0, 1.0), (10.0, 1.0)]],
    );
    t.state[0] = CELL_FILLED;
    let run = |t: &Aligned, detected_only| {
        let o = BlankOpts {
            detected_only,
            ..BlankOpts::default()
        };
        filters::apply(t, &s, &[Rule::BlankWith(3.0, o)]).unwrap()
    };
    assert_eq!(run(&t, false), vec![1]); // 1: the row is dropped
    assert_eq!(run(&t, true), vec![0]); // 0: the row is kept
                                        // a detected blank cell still removes the row
    t.state[0] = CELL_DETECTED;
    assert_eq!(run(&t, true), vec![1]);
    // the option travels in the JSON of the rule
    let mut j = mzlab_core::json::Out::default();
    mzlab_feat::filters_blank::write_json(
        &mut j,
        &BlankOpts {
            detected_only: true,
            ..BlankOpts::default()
        },
    );
    let v = mzlab_core::json::parse(format!("{{{}}}", &j.0[1..]).as_bytes()).unwrap();
    assert!(
        mzlab_feat::filters_blank::read_json(&v)
            .unwrap()
            .detected_only
    );
}

#[test]
fn a_qc_that_did_not_measure_the_row_is_left_out_of_the_cv_with_zeros() {
    // the third QC run ended before the row: 100 and 110 have a CV of 6.7 %; with a 0 for the short run it would be 87 % and the row would go
    let (mut t, s) = table(
        &["qc", "qc", "qc", "sample"],
        &[vec![
            (100.0, 1.0),
            (110.0, 1.0),
            (f64::NAN, 0.0),
            (1.0, 1.0),
        ]],
    );
    t.state[2] = CELL_NA;
    let cv = qc_cv_percent(&t, 0, &[0, 1, 2]).unwrap();
    assert!((cv - 6.734_350).abs() < 1e-4, "{cv}");
    assert_eq!(
        filters::apply(&t, &s, &[Rule::QcCvZero(30.0, 3)]).unwrap(),
        vec![0]
    );
    // one QC file left says nothing about the spread
    t.state[1] = CELL_NA;
    assert_eq!(qc_cv_percent(&t, 0, &[0, 1, 2]), None);
}

#[test]
fn a_replicate_or_a_file_that_did_not_measure_the_row_is_not_a_miss() {
    // row 0: 2 of 3 replicates measured it and both found it; row 1: all three measured it and one found it
    let peak = (100.0, 1.0);
    let (mut t, s) = table(
        &["sample"; 3],
        &[
            vec![peak, peak, (f64::NAN, 0.0)],
            vec![peak, (0.0, 0.0), (0.0, 0.0)],
        ],
    );
    t.state[2] = CELL_NA;
    assert_eq!(
        filters::apply(&t, &s, &[Rule::MinReplicates(1.0)]).unwrap(),
        vec![0, 1]
    );
    let found = mzlab_feat::norm_propose::propose(&t, &s, 0.9, 20);
    let rates: Vec<(usize, f64)> = found.iter().map(|c| (c.row, c.rate)).collect();
    assert_eq!(rates, [(0, 1.0)]);
}

#[test]
fn replicates_the_blank_takes_to_zero_have_no_cv() {
    // row 0 is all blank: 0, 0 after the subtraction, so 0 / 0; row 1 keeps 80 and 100 (CV 15.7 %)
    let (t, s) = table(
        &["blank", "sample", "sample"],
        &[
            vec![(100.0, 1.0), (50.0, 1.0), (60.0, 1.0)],
            vec![(20.0, 1.0), (100.0, 1.0), (120.0, 1.0)],
        ],
    );
    let spec = br#"{"filter":[{"rule":"blank","value":1,"subtract":true}]}"#;
    let mut v = view::from_spec(&t, &s, spec).unwrap();
    v.rows = vec![0, 1];
    let g = mzlab_feat::qc::groups(&t, &s, Some(&v));
    let samples = g.iter().find(|g| g.kind == "sample").unwrap();
    assert_eq!(samples.rows, 1);
    assert!((samples.cv_median - 0.157_135).abs() < 1e-5);
}

#[test]
fn a_pool_counts_as_a_qc_file_and_does_not_make_the_sample_table_invalid() {
    let mut c = mzlab_core::samples::Sample::new("a.mzML", "", 1);
    c.kind = "pool".into();
    let doc = mzlab_core::samples::to_json(&[c]);
    let s = mzlab_feat::samples::from_json(doc.as_bytes()).unwrap();
    assert_eq!((s[0].kind.as_str(), s[0].group.as_str()), ("qc", "qc"));
}
