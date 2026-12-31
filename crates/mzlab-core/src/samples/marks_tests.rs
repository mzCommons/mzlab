//! The table round trip: a stated missing value, the origin of each value, free columns added by the
//! table and replicate labels. Invented values only.

use super::{route_all, table_from_value, Sample, Table};
use crate::json::{parse, Out, Value};

/// Two files nothing is known about yet.
fn empty() -> String {
    super::table_to_json(&Table {
        samples: vec![Sample::new("a.mzML", "", 1), Sample::new("b.mzML", "", 2)],
        columns: Vec::new(),
    })
}

fn import(samples: &str, text: &str, add: bool) -> Value {
    let mut input = Out::default();
    input.raw(r#"{"samples":"#).raw(samples);
    input.raw(r#","name":"notes.csv","add_columns":"#);
    input.raw(if add { "true" } else { "false" });
    input.raw(r#","text":"#).str(text).raw("}");
    parse(route_all("import", &input.0).unwrap().as_bytes()).unwrap()
}

fn export(samples: &str, separator: &str) -> String {
    let mut input = Out::default();
    input.raw(r#"{"samples":"#).raw(samples);
    input.raw(r#","separator":"#).str(separator).raw("}");
    let out = route_all("export", &input.0).unwrap();
    let out = parse(out.as_bytes()).unwrap();
    out.get("text").and_then(|t| t.str()).unwrap().to_owned()
}

fn samples_of(doc: &Value) -> String {
    let table = table_from_value(doc.get("samples").unwrap()).unwrap();
    super::table_to_json(&table)
}

#[test]
fn a_stated_missing_value_is_kept_apart_from_zero_and_from_an_empty_cell() {
    let doc = import(
        &empty(),
        "file,time,concentration\na.mzML,0,NA\nb.mzML,n.d.,0\n",
        false,
    );
    let table = table_from_value(doc.get("samples").unwrap()).unwrap();
    let (a, b) = (&table.samples[0], &table.samples[1]);
    assert_eq!(a.time, Some(0.0));
    assert_eq!(a.conc, None);
    assert_eq!(super::marks::of(&a.missing, "concentration"), Some("NA"));
    assert_eq!(b.time, None);
    assert!(!b.time_confirmed);
    assert_eq!(super::marks::of(&b.missing, "time"), Some("n.d."));
    assert_eq!(b.conc, Some(0.0));
}

#[test]
fn new_columns_replicate_labels_and_origins_survive_export_and_import() {
    let doc = import(
        &empty(),
        "file,replicate,operator\na.mzML,A,invented\nb.mzML,2,n/a\n",
        true,
    );
    let first = samples_of(&doc);
    assert!(first.contains(r#""replicate_group":"A""#), "{first}");
    assert!(first.contains(r#""operator":"invented""#), "{first}");
    assert!(first.contains(r#""operator":"n/a""#), "{first}");
    assert!(first.contains(r#""operator":"notes.csv row 2""#), "{first}");
    for separator in [",", ";", "\t"] {
        let text = export(&first, separator);
        let again = import(&first, &text, true);
        assert_eq!(samples_of(&again), first, "{separator:?}: {text}");
    }
}

#[test]
fn a_column_is_left_out_unless_the_caller_asks_to_add_it() {
    let doc = import(&empty(), "file,operator\na.mzML,invented\n", false);
    assert!(!samples_of(&doc).contains("invented"));
    assert!(doc.get("report").unwrap().get("added_columns").is_none());
    let doc = import(&empty(), "file,operator\na.mzML,invented\n", true);
    assert!(doc.get("report").unwrap().get("added_columns").is_some());
}
