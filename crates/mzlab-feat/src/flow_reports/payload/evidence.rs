//! Readiness describes the inputs. This separate summary describes the actual
//! result. Keep one example per diagnostic, even for a large coverage grid.
use super::messages::action;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, Obj};
use std::collections::BTreeMap;

fn label<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}
fn rows<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).map_or(&[], Value::arr)
}
fn positive(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::f64).is_some_and(|x| x > 0.)
}

// Test denominators, not positive findings. A measured zero is evidence.
fn usable(id: &str, v: &Value) -> bool {
    match id {
        "libraries" => matches!(label(v, "status"), "compared" | "partial"),
        "fingerprint" => label(v, "status") == "exploratory",
        "coverage" => rows(v, "grid")
            .iter()
            .any(|r| label(r, "status") == "comparable"),
        "paired" => rows(v, "rows").iter().any(|r| positive(r, "n")),
        "mixtures" => rows(v, "pairs").iter().any(|p| positive(p, "eligible")),
        "agreement" => v.get("targets").is_some_and(|t| {
            t.entries().iter().any(|(_, r)| {
                rows(r, "strata")
                    .iter()
                    .any(|s| positive(s, "binary_n") || positive(s, "quantitative_n"))
            })
        }),
        "occurrence" => rows(v, "targets").iter().any(|r| {
            r.get("counts")
                .is_some_and(|c| positive(c, "detection_eligible"))
        }),
        "campaigns" => rows(v, "targets").iter().any(|r| {
            rows(r, "strata").iter().any(|s| {
                rows(s, "rates").iter().any(|rate| {
                    rate.get("harmonized")
                        .is_some_and(|h| positive(h, "eligible"))
                })
            })
        }),
        "follow_up" => {
            !rows(v, "ranked").is_empty()
                || rows(v, "rejected")
                    .iter()
                    .any(|r| label(r, "reason") == "no_new_question")
        }
        "quality" => rows(v, "series").iter().any(|s| {
            rows(s, "points")
                .iter()
                .any(|p| p.get("observed").and_then(Value::f64).is_some())
        }),
        "blank" => rows(v, "rows").iter().any(|r| {
            rows(r, "groups").iter().any(|g| {
                g.get("blanks").is_some_and(|b| {
                    b.entries()
                        .iter()
                        .any(|(_, s)| s.get("counts").is_some_and(|c| positive(c, "eligible")))
                })
            })
        }),
        "emerging" => rows(v, "tracks").iter().any(|r| {
            !matches!(
                label(r, "status"),
                "" | "unassessable" | "insufficient_evidence"
            )
        }),
        _ => false,
    }
}

type Notes = BTreeMap<(&'static str, String), Value>;

fn note(notes: &mut Notes, item: &Value, side: &'static str, code: &str) {
    let Some(message) = action(code) else { return };
    notes.entry((side, code.into())).or_insert_with(|| {
        let mut o = Obj::new()
            .put("code", text(code))
            .put("action", text(message));
        if !side.is_empty() {
            o.set("partner", text(side));
        }
        for k in [
            "row_uid",
            "track_id",
            "method_version",
            "matrix",
            "batch",
            "first",
            "second",
            "aliquot",
            "id",
            "file_uid",
        ] {
            if let Some(s) = item.get(k).and_then(Value::str) {
                o.set(k, text(s));
            }
        }
        if let Some(t) = item.get("threshold") {
            if let Some(s) = t.get("unit").and_then(Value::str) {
                o.set("unit", text(s));
            }
            if let Some(s) = t
                .get("rule")
                .and_then(|r| r.get("kind"))
                .and_then(Value::str)
            {
                o.set("rule", text(s));
            }
        }
        o.done()
    });
}

fn collect(v: &Value, notes: &mut Notes) {
    for item in v.arr() {
        collect(item, notes);
    }
    for (k, child) in v.entries() {
        match k.as_str() {
            // Input metadata may contain arbitrary fields named status or reason.
            "settings" | "threshold" | "provenance" | "evidence_before" | "evidence_after" => {
                continue
            }
            "truncated" if child.bool() == Some(true) => note(notes, v, "", "truncated"),
            "unresolved_group_or_order" if !child.arr().is_empty() => {
                note(notes, v, "", "unresolved_group_or_order")
            }
            "exclusions" => {
                for (code, count) in child.entries() {
                    if count.f64().is_some_and(|x| x > 0.) {
                        note(notes, v, "", code)
                    }
                }
            }
            "first_reason" => note(notes, v, "first", child.str().unwrap_or("")),
            "second_reason" => note(notes, v, "second", child.str().unwrap_or("")),
            "status" | "reason" | "limits_unavailable" | "exclusion" => {
                note(notes, v, "", child.str().unwrap_or(""))
            }
            "flags" | "reasons" => {
                for reason in child.arr().iter().filter_map(Value::str) {
                    note(notes, v, "", reason)
                }
            }
            _ => collect(child, notes),
        }
    }
}

// The engine already identifies fit samples. Inspect only excluded rows,
// retaining the first affected batch for each distinct measurement problem.
fn fingerprint(notes: &mut Notes, v: &Value, inputs: &Value) {
    let left_out = rows(v, "excluded").iter();
    let left_out = left_out.filter(|r| label(r, "reason") == "incomplete_or_nonpositive");
    let mut excluded = std::collections::BTreeSet::new();
    excluded.extend(left_out.map(|r| label(r, "row_uid")));
    for row in rows(inputs, "rows") {
        if !excluded.contains(label(row, "row_uid")) {
            continue;
        }
        for (cell, score) in rows(row, "cells").iter().zip(rows(v, "scores")) {
            if score.get("fit_sample").and_then(Value::bool) != Some(true)
                || label(cell, "file_uid") != label(score, "file_uid")
            {
                continue;
            }
            let code = match cell.get("area").and_then(Value::f64) {
                None => "missing_area",
                Some(0.) => "zero_area",
                Some(x) if x < 0. => "negative_area",
                _ if label(cell, "signal") != "detected" => "missing_signal",
                _ => continue,
            };
            let context = Obj::new()
                .put("row_uid", text(label(row, "row_uid")))
                .put("batch", text(label(score, "batch")))
                .put("file_uid", text(label(score, "file_uid")))
                .done();
            note(notes, &context, "", code);
        }
    }
}

pub(super) fn summary(id: &str, fields: &[(String, Value)], v: &Value, inputs: &Value) -> Value {
    let mut notes = Notes::new();
    collect(v, &mut notes);
    if id == "fingerprint" {
        fingerprint(&mut notes, v, inputs);
    }
    if id == "campaigns"
        && rows(v, "targets").iter().any(|r| {
            rows(r, "strata")
                .iter()
                .any(|s| s.get("threshold") == Some(&Value::Null))
        })
    {
        note(&mut notes, v, "", "missing_comparison");
    }
    let ready = fields
        .iter()
        .any(|(k, s)| k == "status" && s.str() == Some("ready"));
    let evidence = if !usable(id, v) {
        "missing"
    } else if !ready
        || !notes.is_empty()
        || label(v, "status") == "partial"
        || v.get("truncated").and_then(Value::bool) == Some(true)
    {
        "partial"
    } else {
        "complete"
    };
    Obj::new()
        .put("ran", Value::Bool(true))
        .put("evidence", text(evidence))
        .put("guidance", Value::Arr(notes.into_values().collect()))
        .done()
}

#[cfg(test)]
fn read(s: &str) -> Value {
    mzlab_core::json::parse(s.as_bytes()).unwrap()
}
#[cfg(test)]
fn result(id: &str, body: &str) -> Value {
    summary(
        id,
        &[("status".into(), text("ready"))],
        &read(body),
        &Value::Null,
    )
}
#[test]
fn readiness_is_not_evidence() {
    let r = result(
        "libraries",
        r#"{"status":"unavailable","reason":"missing_archive_inputs"}"#,
    );
    assert_eq!(r.get("ran"), Some(&Value::Bool(true)));
    assert_eq!(label(&r, "evidence"), "missing");
    assert_eq!(
        label(&rows(&r, "guidance")[0], "code"),
        "missing_archive_inputs"
    );
    let r = result(
        "occurrence",
        r#"{"targets":[{"counts":{"detection_eligible":4,"detected":0}}],"settings":{"reason":"no_aliquot"}}"#,
    );
    assert_eq!(label(&r, "evidence"), "complete");
    assert!(rows(&r, "guidance").is_empty());
}

#[test]
fn examples_are_bounded_and_specific() {
    let r = result(
        "mixtures",
        r#"{"pairs":[{"first":"x","second":"y","eligible":0,"status":"no_common_coverage"},{"eligible":1},{"status":"no_common_coverage"}]}"#,
    );
    assert_eq!(label(&r, "evidence"), "partial");
    let g = rows(&r, "guidance");
    assert_eq!(g.len(), 1);
    assert_eq!(label(&g[0], "second"), "y");
    let r = result(
        "agreement",
        r#"{"targets":{"x":{"strata":[{"pairs":[{"aliquot":"p","second_reason":"missing_method"}]}]}}}"#,
    );
    assert_eq!(label(&rows(&r, "guidance")[0], "partner"), "second");
    let r = result(
        "coverage",
        r#"{"grid":[{"status":"comparable","matrix":"water","method_version":"a","threshold":{"unit":"ng/L"},"reason":"missing_rule"}]}"#,
    );
    assert_eq!(label(&rows(&r, "guidance")[0], "unit"), "ng/L");
}

#[test]
fn distinct_actions() {
    for (id, input) in [
        (
            "follow_up",
            r#"{"rejected":[{"reason":"no_aliquot"},{"reason":"no_new_question"}]}"#,
        ),
        (
            "emerging",
            r#"{"tracks":[{"flags":["incomplete_history","drift"],"status":"unassessable"}]}"#,
        ),
    ] {
        let r = result(id, input);
        let notes = rows(&r, "guidance");
        assert_eq!(notes.len(), 2);
        assert_ne!(label(&notes[0], "action"), label(&notes[1], "action"));
    }
}

#[test]
fn missing_and_zero_keep_their_batch() {
    let v = read(
        r#"{"excluded":[{"row_uid":"x","reason":"incomplete_or_nonpositive"}],"scores":[{"fit_sample":true,"file_uid":"a","batch":"A"},{"fit_sample":true,"file_uid":"b","batch":"B"}]}"#,
    );
    let inputs = read(
        r#"{"rows":[{"row_uid":"x","cells":[{"file_uid":"a","area":null},{"file_uid":"b","area":0}]}]}"#,
    );
    let r = summary("fingerprint", &[], &v, &inputs);
    for (code, batch) in [("missing_area", "A"), ("zero_area", "B")] {
        assert!(rows(&r, "guidance")
            .iter()
            .any(|g| label(g, "code") == code && label(g, "batch") == batch));
    }
}
