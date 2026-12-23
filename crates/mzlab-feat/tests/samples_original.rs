//! A table made from the copies `spectra.centroid` writes keeps the SHA-256 of the files before them (`Origin::originals`, #7113): the samples of those files
//! match by it, a file that was replaced under the same name is still named, and a table with no copy keeps its bytes. Every value is invented.
use mzlab_core::design::{self, Condition, Design, DesignComparison};
use mzlab_core::json::Value;
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::blank_fold::{by_name, roles};
use mzlab_feat::flow_compare::compare_text;
use mzlab_feat::flow_drift::drift_text;
use mzlab_feat::flow_stat::{pca_text, stats_text};
use mzlab_feat::flow_trend::trend_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::samples::inputs_in;
use mzlab_feat::store::{origin_from_meta, read_table, write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

/// (kind, condition, time) of every file.
const KINDS: [(&str, &str, Option<f64>); 12] = [
    ("blank", "", None),
    ("qc", "", None),
    ("qc", "", None),
    ("sample", "A", Some(10.0)),
    ("sample", "A", Some(20.0)),
    ("sample", "A", Some(30.0)),
    ("sample", "B", Some(10.0)),
    ("sample", "B", Some(20.0)),
    ("sample", "B", Some(30.0)),
    ("qc", "", None),
    ("qc", "", None),
    ("qc", "", None),
];
/// The file whose original was replaced after the table was made.
const REPLACED: usize = 4;

fn name(i: usize) -> String {
    format!("file{i}.mzML")
}

fn original(i: usize) -> String {
    format!("{:064x}", i + 1)
}

fn copy(i: usize) -> String {
    format!("{:064x}", i + 1001)
}

fn samples(sha: impl Fn(usize) -> String) -> Vec<u8> {
    let all: Vec<Sample> = KINDS
        .iter()
        .enumerate()
        .map(|(i, (kind, series, time))| {
            let mut s = Sample::new(&name(i), &sha(i), i as u32 + 1);
            s.kind = kind.to_string();
            s.series = series.to_string();
            s.set_time(*time, "min");
            s.sample_id = format!("S{i}");
            s
        })
        .collect();
    to_json(&all).into_bytes()
}

fn table(originals: Vec<String>) -> Vec<u8> {
    let n = KINDS.len();
    let mut t = Aligned::with_capacity(n, 4);
    for r in 0..4 {
        t.mz.push(200.0 + 10.0 * r as f64);
        t.rt.push(2.0 + r as f64);
        for f in 0..n {
            let v = 1000.0 * (1 + r + f * f) as f64;
            t.area.push(v);
            t.height.push(v as f32);
            t.apex_rt.push(2.0);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    let origin = Origin {
        inputs: (0..n).map(|i| (name(i), copy(i))).collect(),
        originals,
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn of_copies() -> Vec<u8> {
    table((0..KINDS.len()).map(original).collect())
}

fn design_json() -> Vec<u8> {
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

/// The text of every step that says when it took a file by name.
fn reports(t: &[u8], s: &[u8]) -> Vec<String> {
    let d = design_json();
    let sides = [("ref".to_string(), Value::Str("file1".into()))];
    vec![
        pca_text(&[], t, s).unwrap(),
        drift_text(&[], t, s, &d).unwrap(),
        stats_text(&[], t, s, &d).unwrap(),
        trend_text(&[], "t.mzfeat", t, Some(s), None).unwrap(),
        compare_text(&sides, "t.mzfeat", t, Some(s)).unwrap(),
    ]
}

#[test]
fn the_samples_of_the_originals_match_a_table_of_their_copies() {
    let t = of_copies();
    let by_original = reports(&t, &samples(original));
    for text in &by_original {
        assert!(!text.contains("files_by_name"), "{text}");
    }
    // a document written from the table itself holds the copies: it matches as it always did, with the same answers
    assert_eq!(reports(&t, &samples(copy)), by_original);
}

#[test]
fn a_file_replaced_under_the_same_name_is_still_named() {
    let replaced = samples(|i| {
        if i == REPLACED {
            format!("{:064x}", 9999)
        } else {
            original(i)
        }
    });
    for text in reports(&of_copies(), &replaced) {
        assert!(text.contains("files_by_name"), "{text}");
        let named = (0..KINDS.len()).filter(|&i| {
            text.contains(&format!("\"files_by_name\":[\"{}\"]", name(i)))
                || text.contains(&format!("\"value\":\"{}\"", name(i)))
        });
        assert_eq!(named.collect::<Vec<_>>(), [REPLACED], "{text}");
    }
}

#[test]
fn the_roles_of_the_blanks_follow_the_originals() {
    let (_, meta) = read_table(&of_copies()).unwrap();
    let count = |doc: &[u8]| {
        let inputs = inputs_in(origin_from_meta(&meta), doc);
        assert_eq!(roles(doc, &inputs).unwrap().0, [0]);
        by_name(doc, &inputs).unwrap()
    };
    assert_eq!(count(&samples(original)), 0);
    assert_eq!(count(&samples(copy)), 0);
    assert_eq!(
        count(&samples(|i| format!("{:064x}", i + 5001))),
        KINDS.len()
    );
}

/// Two originals with exchanged names: the row that has the name of a column holds the file of another one, so the SHA-256 decides.
#[test]
fn the_original_decides_over_an_exchanged_name() {
    let doc = samples(|i| original(if i < 2 { 1 - i } else { i }));
    let (_, meta) = read_table(&of_copies()).unwrap();
    let inputs = inputs_in(origin_from_meta(&meta), &doc);
    // the blank row now holds the second file
    assert_eq!(roles(&doc, &inputs).unwrap().0, [1]);
}

#[test]
fn a_table_without_copies_keeps_its_bytes_and_an_older_one_is_read() {
    let old = table(Vec::new());
    assert_eq!(table(vec![String::new(); KINDS.len()]), old);
    // a file of centroids goes through the step with the same bytes: it is no copy
    assert_eq!(table((0..KINDS.len()).map(copy).collect()), old);
    assert!(!String::from_utf8_lossy(&old).contains("\"original\""));
    let origin = origin_from_meta(&read_table(&old).unwrap().1);
    assert!((0..KINDS.len()).all(|k| origin.original(k).is_none()));
    // with nothing to match them by, the copies go by name and are named, as before
    assert!(reports(&old, &samples(original))
        .iter()
        .all(|text| text.contains("files_by_name")));
}

#[test]
fn the_original_survives_a_table_that_is_read_and_written_again() {
    let t = of_copies();
    let (al, meta) = read_table(&t).unwrap();
    let origin = origin_from_meta(&meta);
    assert_eq!(origin.original(3), Some(original(3).as_str()));
    assert_eq!(write_table(&al, &Recipe::default(), &origin), t);
    // a series put together from its files, one of them no copy
    let mut all = Origin {
        inputs: vec![("first.mzML".into(), copy(50))],
        ..Origin::default()
    };
    all.add_inputs(origin);
    assert_eq!(all.original(0), None);
    assert_eq!(all.original(4), Some(original(3).as_str()));
}
