//! The `presence` of a hit of `screen.suspects`: samples and blanks with the peak, the blank fold, the carry-over and the matrices. Invented areas and files.

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::facts::FileFacts;
use mzlab_feat::flow_screen_suspects::{screen_text, screen_text_in, Params};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA};

const LIST: &[u8] = b"name,inchikey,mass\nAlpha,AAAAAAAAAAAAAA,200.0\nBeta,BBBBBBBBBBBBBB,300.0\n";
const FILES: [&str; 6] = ["s1", "b1", "s2", "s3", "b2", "x"];

fn sha(k: usize) -> String {
    format!("{:02x}", k + 1).repeat(32)
}

/// Alpha is left in the first blank after a strong sample; Beta is as high in the blanks as in the samples.
fn table() -> Vec<u8> {
    let rows = [
        (200.0, [1000.0, 50.0, 500.0, 0.0, 0.0, 9.0]),
        (300.0, [100.0, 80.0, 120.0, 90.0, 120.0, 9.0]),
    ];
    let states = [
        [
            CELL_DETECTED,
            CELL_FILLED,
            CELL_DETECTED,
            CELL_ABSENT,
            CELL_NA,
            CELL_DETECTED,
        ],
        [CELL_DETECTED; 6],
    ];
    let mut t = Aligned::with_capacity(6, 2);
    for ((mass, areas), state) in rows.iter().zip(states) {
        t.mz.push(mass + 1.007_276_466);
        t.rt.push(5.0);
        for (a, s) in areas.iter().zip(state) {
            t.area.push(if s == CELL_NA { f64::NAN } else { *a });
            t.height.push(*a as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.2);
            t.state.push(s);
        }
    }
    let facts = FileFacts {
        polarity: 1,
        resolution: 60000.0,
        ..FileFacts::default()
    };
    let origin = Origin {
        inputs: (0..6)
            .map(|k| (format!("{}.mzML", FILES[k]), sha(k)))
            .collect(),
        facts: vec![facts; 6],
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

/// The document of the first five files, in reverse order: a role belongs to the file, not to the place of its row.
fn samples(order: [u32; 5]) -> String {
    let row = |k: usize| {
        let mut c = Sample::new(&format!("{}.mzML", FILES[k]), &sha(k), order[k]);
        let (kind, matrix) = match k {
            0 | 2 => ("sample", "river"),
            3 => ("sample", "soil"),
            _ => ("blank", ""),
        };
        (c.kind, c.matrix) = (kind.into(), matrix.into());
        c
    };
    to_json(&(0..5).rev().map(row).collect::<Vec<_>>())
}

fn screen(samples: Option<&str>) -> String {
    let p = Params::from_params(&[]);
    let lists: (&[(&str, &[u8])], &[(&str, &[u8])]) = (&[("list.csv", LIST)], &[]);
    screen_text_in(&p, &table(), lists, None, &[], samples.map(str::as_bytes)).unwrap()
}

fn presence(doc: &Value, k: usize) -> &Value {
    doc.get("hits").unwrap().arr()[k].get("presence").unwrap()
}

fn num(v: &Value, path: &[&str]) -> Option<f64> {
    path.iter().try_fold(v, |v, k| v.get(k))?.f64()
}

#[test]
fn a_hit_says_where_it_was_seen() {
    let text = screen(Some(&samples([1, 2, 3, 4, 5])));
    let doc = parse(text.as_bytes()).unwrap();
    assert_eq!(num(&doc, &["roles", "samples"]), Some(3.0));
    assert_eq!(num(&doc, &["roles", "blanks"]), Some(2.0));
    assert_eq!(num(&doc, &["roles", "unknown"]), Some(1.0));
    let alpha = presence(&doc, 0);
    assert_eq!(num(alpha, &["samples", "detected"]), Some(2.0));
    // an area only integrated in the blank is not a peak found there, and a run that ended before the row is not a clean blank
    assert_eq!(num(alpha, &["blanks", "detected"]), Some(0.0));
    assert_eq!(num(alpha, &["blanks", "filled"]), Some(1.0));
    assert_eq!(num(alpha, &["blanks", "not_measured"]), Some(1.0));
    assert_eq!(num(alpha, &["blank_fold"]), Some(20.0));
    assert_eq!(num(alpha, &["carryover", "pct"]), Some(5.0));
    let left = alpha.get("carryover").unwrap();
    assert_eq!(left.get("blank").and_then(Value::str), Some("b1.mzML"));
    assert_eq!(left.get("previous").and_then(Value::str), Some("s1.mzML"));
    let m = alpha.get("matrices").unwrap().arr();
    assert_eq!(m.len(), 2);
    assert_eq!(m[0].get("matrix").and_then(Value::str), Some("river"));
    assert_eq!(num(&m[0], &["seen", "detected"]), Some(2.0));
    assert_eq!(num(&m[1], &["seen", "detected"]), Some(0.0));
    // as high in the blank as in the samples: the fold says it, the hit stays with its level
    let beta = presence(&doc, 1);
    assert_eq!(num(beta, &["blank_fold"]), Some(1.2));
    assert_eq!(
        num(&doc.get("hits").unwrap().arr()[1], &["level"]),
        Some(5.0)
    );
}

#[test]
fn without_a_sequence_there_is_no_carry_over() {
    let text = screen(Some(&samples([1, 1, 3, 4, 5])));
    let doc = parse(text.as_bytes()).unwrap();
    let roles = doc.get("roles").unwrap();
    assert_eq!(roles.get("sequence").and_then(Value::bool), Some(false));
    assert!(matches!(
        presence(&doc, 0).get("carryover"),
        Some(Value::Null)
    ));
    assert_eq!(num(presence(&doc, 0), &["blank_fold"]), Some(20.0));
}

#[test]
fn no_samples_no_change_and_unknown_samples_are_refused() {
    let p = Params::from_params(&[]);
    let old = screen_text(&p, &table(), (&[("list.csv", LIST)], &[]), None, &[]).unwrap();
    assert_eq!(old, screen(None));
    assert!(!old.contains("presence") && !old.contains("roles"));
    let other = samples([1, 2, 3, 4, 5]).replace(".mzML", ".raw");
    let other = (0..5).fold(other, |s, k| s.replace(&sha(k), &sha(k + 40)));
    let list: (&[(&str, &[u8])], &[(&str, &[u8])]) = (&[("list.csv", LIST)], &[]);
    let e = screen_text_in(&p, &table(), list, None, &[], Some(other.as_bytes()));
    assert_eq!(e.unwrap_err().key, "error.badSamples");
}
