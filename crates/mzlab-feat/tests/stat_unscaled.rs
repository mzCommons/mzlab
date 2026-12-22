//! A file whose areas are not known (no normalisation factor, nothing measured) is left out of the statistics and named: read as 0 it would be a file
//! where every feature is absent, with a false fold change and a false outlier in the PCA. All numbers are invented.

use mzlab_core::design::{self, Condition, Design, DesignComparison};
use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{self as core_samples, Sample};
use mzlab_feat::flow_compare::compare_text;
use mzlab_feat::flow_stat::{pca_text, stats_text};
use mzlab_feat::flow_trend::trend_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::stat::pca_json;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_NA};

/// A file: its condition, its sample ID, whether it is a re-injection, its time and whether its areas are known.
#[derive(Clone, Copy)]
struct File(&'static str, &'static str, bool, Option<f64>, bool);

const PLAIN: [File; 8] = [
    File("A", "a1", false, None, true),
    File("A", "a2", false, None, true),
    File("A", "a3", false, None, true),
    File("A", "a4", false, None, true),
    File("B", "b1", false, None, true),
    File("B", "b2", false, None, true),
    File("B", "b3", false, None, true),
    File("B", "b4", false, None, true),
];

fn samples(files: &[File]) -> Vec<u8> {
    let list: Vec<Sample> = files
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let mut s = Sample::new(&format!("f{k}.mzML"), &format!("{k:064x}"), k as u32 + 1);
            s.series = f.0.into();
            s.sample_id = f.1.into();
            s.reinjection = f.2;
            s.set_time(f.3, "min");
            s
        })
        .collect();
    core_samples::to_json(&list).into_bytes()
}

/// Five features near 1e5 x their number, a little different in every file; a file without known areas has peaks and NaN areas.
fn table_with(files: &[File], cell: impl Fn(usize, usize) -> Option<(f64, u8)>) -> Vec<u8> {
    let mut t = Aligned::with_capacity(files.len(), 5);
    for r in 0..5 {
        t.mz.push(200.0 + r as f64);
        t.rt.push(5.0);
        for (f, file) in files.iter().enumerate() {
            let wave = ((f * 7 + r * 3) % 5) as f64;
            let known = (r + 1) as f64 * 1e5 * (1.0 + 0.02 * wave);
            let (a, s) = cell(r, f).unwrap_or(match file.4 {
                true => (known, CELL_DETECTED),
                false => (f64::NAN, CELL_DETECTED),
            });
            t.area.push(a);
            t.height.push(10.0);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state.push(s);
        }
    }
    let inputs = (0..files.len()).map(|k| (format!("f{k}.mzML"), format!("{k:064x}")));
    let origin = Origin {
        inputs: inputs.collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn table(files: &[File]) -> Vec<u8> {
    table_with(files, |_, _| None)
}

fn design_ab() -> Vec<u8> {
    let c = |n: &str| Condition {
        name: n.into(),
        replicates: 3,
        levels: Vec::new(),
    };
    design::to_json(&Design {
        conditions: vec![c("A"), c("B")],
        reference: Some("A".into()),
        comparisons: vec![DesignComparison::VsReference],
        factors: Vec::new(),
        batches: Vec::new(),
    })
    .into_bytes()
}

fn mean() -> Vec<(String, Value)> {
    vec![("reinjections".to_string(), Value::Str("mean".into()))]
}

fn stats(params: &[(String, Value)], files: &[File], table: &[u8]) -> Value {
    let text = stats_text(params, table, &samples(files), &design_ab()).unwrap();
    parse(text.as_bytes()).unwrap()
}

fn warnings(doc: &Value) -> Vec<(String, f64, f64)> {
    let num = |w: &Value, k: &str| w.get(k).unwrap().f64().unwrap();
    let all = doc.get("warnings").unwrap().arr().iter();
    all.map(|w| {
        let code = w.get("code").unwrap().str().unwrap();
        (code.to_string(), num(w, "group"), num(w, "n"))
    })
    .collect()
}

fn row(doc: &Value, k: usize) -> &Value {
    let c = &doc.get("comparisons").unwrap().arr()[0];
    &c.get("rows").unwrap().arr()[k]
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).unwrap().f64()
}

#[test]
fn an_unscaled_file_is_left_out_of_the_comparison_and_named() {
    let mut files = PLAIN;
    files[7].4 = false;
    let doc = stats(&[], &files, &table(&files));
    assert_eq!(warnings(&doc), [("unscaledLeftOut".into(), 1.0, 1.0)]);
    let groups = doc.get("groups").unwrap().arr();
    assert_eq!(num(&groups[1], "n"), Some(3.0));
    for k in 0..5 {
        let r = row(&doc, k);
        assert_eq!((num(r, "nA"), num(r, "nB")), (Some(4.0), Some(3.0)));
        assert!(num(r, "log2fc").unwrap().abs() < 0.1, "row {k}");
        assert!(num(r, "p").is_some());
    }
}

#[test]
fn a_condition_left_with_two_files_is_refused() {
    let mut files = PLAIN;
    files[6].4 = false;
    files[7].4 = false;
    let doc = stats(&[], &files, &table(&files));
    let c = &doc.get("comparisons").unwrap().arr()[0];
    assert_eq!(c.get("refused").unwrap().str(), Some("fewReplicates"));
    assert!(warnings(&doc).contains(&("unscaledLeftOut".into(), 1.0, 2.0)));
}

#[test]
fn a_cell_never_measured_leaves_its_row_and_not_the_file() {
    // row 0: one file of B not covered; row 1: two of them, so no test; row 2: all of them, so no fold either
    let na = |r: usize, f: usize| {
        let gone = [1, 2, 4].get(r).is_some_and(|n| f >= 8 - n);
        gone.then_some((0.0, CELL_NA))
    };
    let doc = stats(&[], &PLAIN, &table_with(&PLAIN, na));
    assert!(warnings(&doc).is_empty());
    let r = row(&doc, 0);
    assert_eq!((num(r, "nA"), num(r, "nB")), (Some(4.0), Some(3.0)));
    assert!(num(r, "log2fc").unwrap().abs() < 0.1 && num(r, "p").is_some());
    let r = row(&doc, 1);
    assert!(num(r, "log2fc").unwrap().abs() < 0.1);
    assert_eq!((num(r, "nB"), num(r, "p")), (Some(2.0), None));
    let r = row(&doc, 2);
    assert_eq!((num(r, "nB"), num(r, "log2fc")), (Some(0.0), None));
    let anova = doc.get("anova").unwrap().get("rows").unwrap().arr();
    assert!(num(&anova[0], "p").is_some() && num(&anova[1], "p").is_none());
    assert_eq!(num(&anova[0], "df2"), Some(5.0));
    let heat = doc.get("heat").unwrap().get("z").unwrap().arr();
    assert_eq!(heat[2].arr()[0].f64(), Some(0.0));
    assert!(heat[2].arr()[1].is_null());
}

#[test]
fn an_absent_cell_still_counts_as_zero() {
    let gone = |_: usize, f: usize| (f >= 4).then_some((0.0, CELL_ABSENT));
    let params = [("pseudocount".to_string(), Value::Num(1000.0))];
    let doc = stats(&params, &PLAIN, &table_with(&PLAIN, gone));
    assert!(warnings(&doc).is_empty());
    assert_eq!(num(row(&doc, 0), "nB"), Some(4.0));
    assert!(num(row(&doc, 0), "log2fc").unwrap() < -3.0);
}

#[test]
fn a_reinjection_stands_for_its_sample_when_the_first_injection_is_not_there() {
    let mut files = PLAIN;
    files[3].2 = true;
    let doc = stats(&[], &files, &table(&files));
    assert!(warnings(&doc).is_empty());
    assert_eq!(num(row(&doc, 0), "nA"), Some(4.0));
    // two re-injections of one lost injection are still one sample
    files[2] = File("A", "a4", true, None, true);
    let doc = stats(&[], &files, &table(&files));
    assert_eq!(warnings(&doc), [("reinjectionLeftOut".into(), 0.0, 1.0)]);
    assert_eq!(num(row(&doc, 0), "nA"), Some(3.0));
    let doc = stats(&mean(), &files, &table(&files));
    assert!(warnings(&doc).is_empty());
    assert_eq!(num(row(&doc, 0), "nA"), Some(3.0));
}

#[test]
fn a_reinjection_with_no_sample_is_named_in_the_mean_too() {
    let mut files = PLAIN;
    files[3] = File("A", "", true, None, true);
    let doc = stats(&mean(), &files, &table(&files));
    assert_eq!(warnings(&doc), [("reinjectionLeftOut".into(), 0.0, 1.0)]);
}

#[test]
fn the_mean_takes_the_injection_that_has_areas() {
    let mut files = PLAIN;
    files[2] = File("A", "a4", true, None, true);
    files[3].4 = false;
    let doc = stats(&mean(), &files, &table(&files));
    assert!(warnings(&doc).is_empty());
    let r = row(&doc, 0);
    assert_eq!((num(r, "nA"), num(r, "detA")), (Some(3.0), Some(3.0)));
}

#[test]
fn a_condition_at_more_than_one_time_is_named() {
    let mut files = PLAIN;
    for (f, t) in files.iter_mut().zip([10.0, 10.0, 30.0, 60.0]) {
        f.3 = Some(t);
    }
    let doc = stats(&[], &files, &table(&files));
    assert_eq!(warnings(&doc), [("mixedTimes".into(), 0.0, 3.0)]);
}

fn pca(params: &[(String, Value)], files: &[File], table: &[u8]) -> Value {
    parse(pca_text(params, table, &samples(files)).unwrap().as_bytes()).unwrap()
}

fn ints(doc: &Value, k: &str) -> Vec<usize> {
    let all = doc.get(k).unwrap().arr().iter();
    all.map(|v| v.f64().unwrap() as usize).collect()
}

#[test]
fn the_pca_leaves_an_unscaled_file_out_and_names_it() {
    let doc = pca(&[], &PLAIN, &table(&PLAIN));
    assert!(doc.get("unscaled").is_none(), "nothing left out: no key");
    let mut files = PLAIN;
    files[7].4 = false;
    let doc = pca(&[], &files, &table(&files));
    assert_eq!(ints(&doc, "samples"), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(ints(&doc, "unscaled"), [7]);
    assert_eq!(num(&doc, "imputed"), Some(0.0));
    assert_eq!(num(&doc, "unscaled_features"), Some(0.0));
}

#[test]
fn the_pca_does_not_impute_a_cell_without_a_factor() {
    // one row has no factor in one file (a table scaled by the nearest standard)
    let part = |r: usize, f: usize| (r == 1 && f == 2).then_some((f64::NAN, CELL_DETECTED));
    let doc = pca(&[], &PLAIN, &table_with(&PLAIN, part));
    assert_eq!(ints(&doc, "features"), [0, 2, 3, 4]);
    assert!(ints(&doc, "unscaled").is_empty());
    assert_eq!(num(&doc, "unscaled_features"), Some(1.0));
}

#[test]
fn a_time_zero_injected_again_is_no_sample_of_its_own() {
    let mut files = PLAIN;
    files[0].3 = Some(0.0);
    files[1] = File("A", "a1", true, Some(0.0), true);
    for params in [Vec::new(), mean()] {
        let doc = pca(&params, &files, &table(&files));
        assert_eq!(ints(&doc, "samples"), [0, 2, 3, 4, 5, 6, 7]);
    }
}

#[test]
fn the_replicates_of_the_pca_are_of_one_condition() {
    let names = |files: &[File]| -> Vec<String> {
        let doc = pca(&[], files, &table(files));
        match doc.get("ellipses").unwrap() {
            Value::Obj(e) => e.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        }
    };
    assert_eq!(names(&PLAIN), ["sample|||A", "sample|||B"]);
    let mut files = PLAIN;
    files.iter_mut().for_each(|f| f.3 = Some(30.0));
    assert_eq!(names(&files), ["sample|30||A", "sample|30||B"]);
}

fn left_out(doc: &Value) -> Vec<String> {
    let all = doc.get("choices").unwrap().arr().iter();
    all.filter(|c| c.get("key").unwrap().str() == Some("file_left_out"))
        .map(|c| c.get("value").unwrap().str().unwrap().to_string())
        .collect()
}

#[test]
fn compare_and_trend_do_not_read_an_unscaled_file_as_absent() {
    // f0 is the time zero without a factor: every feature would look absent before the treatment
    let mut files = PLAIN;
    for (f, t) in files
        .iter_mut()
        .zip([0.0, 0.0, 10.0, 10.0, 30.0, 30.0, 60.0, 60.0])
    {
        *f = File("A", f.1, false, Some(t), true);
    }
    files[0].4 = false;
    let (tab, sm) = (table(&files), samples(&files));
    let text = compare_text(&[], "t.mzfeat", &tab, Some(&sm)).unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    assert_eq!(left_out(&doc), ["f0"]);
    let table_of = doc.get("table").unwrap();
    assert_eq!(num(table_of, "columns"), Some(7.0));
    let text = trend_text(&[], "t.mzfeat", &tab, Some(&sm), None).unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    assert_eq!(left_out(&doc), ["f0"]);
    for r in doc.get("rows").unwrap().arr() {
        assert_eq!(r.get("direction").unwrap().str(), Some("flat"));
        assert!(num(r, "log2fc").unwrap().abs() < 0.2);
    }
}

#[test]
fn a_feature_absent_at_both_ends_has_no_trend_without_a_pseudocount() {
    let mut files = PLAIN;
    for (k, f) in files.iter_mut().enumerate() {
        *f = File("A", f.1, false, Some(if k < 4 { 10.0 } else { 60.0 }), true);
    }
    let gone = |r: usize, _: usize| (r == 0).then_some((0.0, CELL_ABSENT));
    let params = [("pseudocount".to_string(), Value::Num(0.0))];
    let tab = table_with(&files, gone);
    let text = trend_text(&params, "t.mzfeat", &tab, Some(&samples(&files)), None).unwrap();
    let doc = parse(text.as_bytes()).unwrap();
    let r = &doc.get("rows").unwrap().arr()[0];
    assert_eq!((num(r, "log2fc"), num(r, "rank")), (None, Some(5.0)));
    assert_eq!(num(r.get("parts").unwrap(), "trend"), Some(0.0));
}

#[test]
fn a_constant_feature_never_enters_the_pca() {
    // the mean of equal values misses them by a rounding step for some values: none of them varies
    let varying = "[1000,1200,900,1500,1100,1300,800],[2000,1800,2500,2100,1900,2600,2200]";
    for k in 0..60 {
        let v = 1000.0 + 137.31 * f64::from(k);
        let same = vec![v.to_string(); 7].join(",");
        let roles = vec!["\"sample\""; 7].join(",");
        let input = format!("{{\"matrix\":[[{same}],{varying}],\"roles\":[{roles}]}}");
        let doc = parse(pca_json(input.as_bytes()).unwrap().as_bytes()).unwrap();
        assert_eq!(ints(&doc, "features"), [1, 2], "{v}");
    }
}
