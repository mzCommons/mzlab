//! A line break in a comment of the list editors: the CSV they write is the CSV they read.

use super::route;
use mzlab_core::json::{parse, Out, Value};

#[test]
fn a_comment_on_two_lines_reads_back() {
    for kind in ["adducts", "transitions"] {
        let row = if kind == "adducts" {
            r#"{"name":"[M+H]+","delta":"+H","charge":"1","comment":"two\nlines"}"#
        } else {
            r#"{"name":"A","q1":"300.1","q3":"150.2","note":"two\nlines"}"#
        };
        let text = |body: &str, key: &str| {
            let v = parse(route(body).unwrap().as_bytes()).unwrap();
            let s = v.get(key).and_then(Value::str);
            s.unwrap_or_else(|| panic!("{kind}: {}", route(body).unwrap()))
                .to_string()
        };
        let typed = format!(r#"{{"kind":"{kind}","rows":[{row}]}}"#);
        let mut again = Out::default();
        again.raw("{\"kind\":").str(kind).raw(",\"csv\":");
        again.str(&text(&typed, "csv")).raw("}");
        assert!(text(&typed, "json").contains("two\\nlines"));
        assert_eq!(text(&again.0, "sha256"), text(&typed, "sha256"));
    }
}
