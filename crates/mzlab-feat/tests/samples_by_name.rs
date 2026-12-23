//! A file that takes its role by name against its SHA-256 (a converted copy, or a file that was replaced) is named by every step that reads the roles
//! (#6748), and the numbers stay the same. Every value is invented.
use mzlab_core::design::{self, Condition, Design, DesignComparison};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::flow_drift::drift_text;
use mzlab_feat::flow_kinetic_class::kinetic_class_text;
use mzlab_feat::flow_stat::{pca_text, stats_text};
use mzlab_feat::flow_trend::trend_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

/// (kind, condition, time) of every file.
const KINDS: [(&str, &str, Option<f64>); 11] = [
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
/// The file whose SHA-256 differs between the table and the samples.
const COPY: usize = 4;

fn name(i: usize) -> String {
    format!("file{i}.mzML")
}

fn sha(i: usize) -> String {
    format!("{i:064x}")
}

fn samples(copy: bool) -> Vec<u8> {
    let all: Vec<Sample> = KINDS
        .iter()
        .enumerate()
        .map(|(i, (kind, series, time))| {
            let own = if copy && i == COPY { sha(99) } else { sha(i) };
            let mut s = Sample::new(&name(i), &own, i as u32 + 1);
            s.kind = kind.to_string();
            s.series = series.to_string();
            s.set_time(*time, "min");
            s.sample_id = format!("S{i}");
            s
        })
        .collect();
    to_json(&all).into_bytes()
}

fn table() -> Vec<u8> {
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
    let inputs = (0..n).map(|i| (name(i), sha(i))).collect();
    let origin = Origin {
        inputs,
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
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

/// The text of a step for the samples as they are and with one other SHA-256.
fn both(step: impl Fn(&[u8]) -> String) -> (String, String) {
    (step(&samples(false)), step(&samples(true)))
}

#[test]
fn the_reports_without_choices_name_the_file() {
    let (t, d) = (table(), design_json());
    let mark = format!(",\"files_by_name\":[\"{}\"]", name(COPY));
    for (same, copy) in [
        both(|s| pca_text(&[], &t, s).unwrap()),
        both(|s| drift_text(&[], &t, s, &d).unwrap()),
        both(|s| stats_text(&[], &t, s, &d).unwrap()),
    ] {
        assert!(!same.contains("files_by_name"), "{same}");
        assert!(copy.contains(&mark), "{copy}");
        assert_eq!(copy.replace(&mark, ""), same);
    }
}

#[test]
fn the_reports_with_choices_name_the_file_there() {
    let t = table();
    for (same, copy) in [
        both(|s| trend_text(&[], "t.mzfeat", &t, Some(s), None).unwrap()),
        both(|s| kinetic_class_text(&[], "t.mzfeat", &t, Some(s)).unwrap()),
    ] {
        assert!(!same.contains("files_by_name"));
        assert_eq!(copy.matches("files_by_name").count(), 1);
        assert!(
            copy.contains(&format!("\"value\":\"{}\"", name(COPY))),
            "{copy}"
        );
    }
}
