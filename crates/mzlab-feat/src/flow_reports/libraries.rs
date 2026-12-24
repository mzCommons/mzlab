//! Compare supplied search evidence without opening archives or integrating peaks.
//! settings.sources holds library_before and library_after content keys. Each of
//! settings.before and settings.after repeats its fingerprint, a profile with
//! preprocessing, identity and parameters keys, and rows keyed by row_uid.
//! A row supplies the source spectrum key, evidence, level, optional review,
//! and candidates with a stable key, a name to show, reference spectrum key, score and rank.
//! A review is bound to the row_uid and evidence of the original decision.
//! Ranks come from the locked search method. Equal top scores also count as a
//! tie when a search broke that tie by accession. Empty candidates means the
//! search ran without a hit. Missing candidates means no search evidence.
use super::{array, bad, field, key, value_text, Result, Value};
use mzlab_core::sortc;

fn obj<const N: usize>(items: [(&str, Value); N]) -> Value {
    Value::Obj(items.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn text(s: &str) -> Value {
    Value::Str(s.into())
}
fn optional<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)?.str().filter(|s| !s.trim().is_empty())
}
// annot.level stores bare labels. Reviewed exports can prefix the same scale with L.
// Zero is an unrated clue, so it cannot support confirmation.
fn has_search_level(row: &Value) -> bool {
    optional(row, "level").is_some_and(|label| {
        matches!(
            label.strip_prefix('L').unwrap_or(label),
            "1" | "2" | "2a" | "2b" | "3" | "3a" | "3b" | "4" | "5"
        )
    })
}
fn stopped(reason: &str) -> Value {
    obj([("status", text("unavailable")), ("reason", text(reason))])
}

type Index<'a> = Vec<(&'a str, &'a Value)>;
fn indexed<'a>(items: &'a [Value], name: &str) -> Result<Index<'a>> {
    let mut entries: Index = items
        .iter()
        .map(|v| Ok((key(v, name)?, v)))
        .collect::<Result<_>>()?;
    sortc::slice_by(&mut entries, |a, b| a.0.cmp(b.0));
    if entries.windows(2).any(|p| p[0].0 == p[1].0) {
        return Err(bad());
    }
    Ok(entries)
}
fn lookup<'a>(index: &Index<'a>, id: &str) -> Option<&'a Value> {
    index
        .binary_search_by(|e| e.0.cmp(id))
        .ok()
        .map(|i| index[i].1)
}

fn hits(row: &Value) -> Result<(Index<'_>, bool)> {
    let items = indexed(array(row, "candidates")?, "key")?;
    let mut top = None;
    let mut leaders = 0;
    for (_, v) in &items {
        key(v, "spectrum")?;
        if v.get("evidence").is_some() {
            key(v, "evidence")?;
        }
        let score = field(v, "score")?
            .f64()
            .filter(|v| v.is_finite())
            .ok_or_else(bad)?;
        let rank = field(v, "rank")?.f64().ok_or_else(bad)?;
        if rank < 1. || rank != f64::from(rank as u32) {
            return Err(bad());
        }
        if rank == 1. {
            top = Some(score);
            leaders += 1;
        }
    }
    if !items.is_empty() && top.is_none() {
        return Err(bad());
    }
    let tied = leaders > 1
        || items
            .iter()
            .filter(|(_, v)| v.get("score").and_then(Value::f64) == top)
            .take(2)
            .count()
            > 1;
    Ok((items, tied))
}

fn snapshot(hit: Option<&Value>) -> Value {
    let Some(h) = hit else { return Value::Null };
    obj(["rank", "score", "spectrum", "evidence"]
        .map(|k| (k, h.get(k).cloned().unwrap_or(Value::Null))))
}

fn changes(before: &Index, after: &Index) -> (Value, bool) {
    let mut keys: Vec<_> = before.iter().chain(after).map(|p| p.0).collect();
    sortc::slice_ord(&mut keys);
    keys.dedup();
    let mut changed = false;
    let mut entries = Vec::new();
    for id in keys {
        let a = lookup(before, id);
        let b = lookup(after, id);
        let different = |k: &str| matches!((a,b),(Some(x),Some(y)) if x.get(k)!=y.get(k));
        let class = match (a, b) {
            (None, _) => "gained",
            (_, None) => "lost",
            _ if different("rank") => "rank_changed",
            _ => "stable",
        };
        let name = [b, a].into_iter().flatten();
        let name = name.filter_map(|h| optional(h, "name")).next().unwrap_or(id);
        let score = different("score");
        let evidence = different("spectrum") || different("evidence");
        changed |= class != "stable" || score || evidence;
        entries.push(obj([
            ("key", text(id)),
            ("name", text(name)),
            ("membership", text(class)),
            ("score_changed", Value::Bool(score)),
            ("evidence_changed", Value::Bool(evidence)),
            ("before", snapshot(a)),
            ("after", snapshot(b)),
        ]));
    }
    (Value::Arr(entries), changed)
}

fn compare(original: &Value, a: &Value, b: &Value) -> Result<Value> {
    let (Some(source), Some(next)) = (
        optional(a, "source_spectrum"),
        optional(b, "source_spectrum"),
    ) else {
        return Ok(stopped("missing_source_spectrum"));
    };
    if source != next {
        return Ok(stopped("different_source_spectrum"));
    }
    if optional(a, "evidence") != Some(key(original, "evidence")?) {
        return Ok(stopped("stale_evidence"));
    }
    if [a, b].iter().any(|r| {
        r.get("candidates").is_none_or(|v| v == &Value::Null)
            || optional(r, "evidence").is_none()
            || !has_search_level(r)
    }) {
        return Ok(stopped("missing_search_evidence"));
    }
    let (old, was_tied) = hits(a)?;
    let (new, tied) = hits(b)?;
    let (candidates, changed) = changes(&old, &new);
    let evidence = a.get("evidence") != b.get("evidence");
    let level = a.get("level") != b.get("level");
    // Decisions are bound to what the reviewer saw, including the alternatives.
    let previous = a.get("review").unwrap_or(&Value::Null);
    let bound = previous.get("row_uid") == original.get("row_uid")
        && previous.get("evidence") == a.get("evidence");
    let stale = (changed || evidence || level || !bound) && previous != &Value::Null;
    let review = if stale { Value::Null } else { previous.clone() };
    Ok(obj([
        ("status", text("compared")),
        ("source_spectrum", text(source)),
        ("newly_ambiguous", Value::Bool(tied && !was_tied)),
        ("ambiguous", Value::Bool(tied)),
        ("evidence_before", field(a, "evidence")?.clone()),
        ("evidence_after", field(b, "evidence")?.clone()),
        ("evidence_changed", Value::Bool(evidence)),
        ("level_before", field(a, "level")?.clone()),
        ("level_after", field(b, "level")?.clone()),
        ("level_changed", Value::Bool(level)),
        ("review_before", previous.clone()),
        ("review_after", review),
        ("review_invalidated", Value::Bool(stale)),
        ("candidates", candidates),
    ]))
}

fn revision(original: &[Value], a: &Value, b: &Value) -> Result<Value> {
    let base = indexed(original, "row_uid")?;
    let before = indexed(array(a, "rows")?, "row_uid")?;
    let after = indexed(array(b, "rows")?, "row_uid")?;
    if before
        .iter()
        .chain(&after)
        .any(|(id, _)| lookup(&base, id).is_none())
    {
        return Err(bad());
    }
    let mut rows = Vec::new();
    let mut compared = 0;
    for (uid, row) in base {
        let result = match (lookup(&before, uid), lookup(&after, uid)) {
            (Some(x), Some(y)) => compare(row, x, y)?,
            _ => stopped("missing_archive_row"),
        };
        if optional(&result, "status") == Some("compared") {
            compared += 1;
        }
        rows.push(obj([("row_uid", text(uid)), ("comparison", result)]));
    }
    let status = if compared == 0 {
        "unavailable"
    } else if compared < rows.len() {
        "partial"
    } else {
        "compared"
    };
    Ok(obj([
        ("schema", text("library-revision/1")),
        ("status", text(status)),
        ("library_before", field(a, "fingerprint")?.clone()),
        ("library_after", field(b, "fingerprint")?.clone()),
        ("profile", field(a, "profile")?.clone()),
        ("rows", Value::Arr(rows)),
    ]))
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let (Some(sources), Some(a), Some(b)) = (
        settings.get("sources"),
        settings.get("before"),
        settings.get("after"),
    ) else {
        return Ok(stopped("missing_archive_inputs"));
    };
    for (v, k) in [(a, "library_before"), (b, "library_after")] {
        if optional(sources, k).is_none()
            || optional(v, "fingerprint").is_none()
            || !matches!(v.get("rows"), Some(Value::Arr(_)))
        {
            return Ok(stopped("missing_archive_inputs"));
        }
        if optional(sources, k) != optional(v, "fingerprint") {
            return Ok(stopped("fingerprint_mismatch"));
        }
        if v.get("profile").is_none_or(|p| {
            ["preprocessing", "identity", "parameters"]
                .iter()
                .any(|k| optional(p, k).is_none())
        }) {
            return Ok(stopped("missing_search_profile"));
        }
    }
    if value_text(field(a, "profile")?) != value_text(field(b, "profile")?) {
        return Ok(stopped("incompatible_search_profiles"));
    }
    revision(array(inputs, "rows")?, a, b)
}

#[cfg(test)]
fn json(s: &str) -> Value {
    super::parse(s.as_bytes()).unwrap()
}
#[cfg(test)]
fn at<'a>(mut v: &'a Value, path: &str) -> &'a Value {
    for part in path.split('.') {
        v = v.get(part).or_else(|| v.at(part.parse().ok()?)).unwrap();
    }
    v
}

#[cfg(test)]
const FIRST: &str = r#"{"key":"a","score":0.8,"rank":1,"spectrum":"A"}"#;
#[cfg(test)]
const SECOND: &str = r#"{"key":"b","score":0.7,"rank":2,"spectrum":"B"}"#;

#[cfg(test)]
fn fixture(after: &str) -> (Value, String) {
    let input =
        json(r#"{"rows":[{"row_uid":"r","evidence":"e","cells":[{"area":0},{"area":9}]}]}"#);
    let params=r#"{
        "sources":{"library_before":"old","library_after":"new"},
        "before":{"fingerprint":"old","profile":{"identity":"i","parameters":"p","preprocessing":"f"},
            "rows":[{"row_uid":"r","evidence":"e","source_spectrum":"s","level":"L2",
            "review":{"row_uid":"r","evidence":"e","level":"L1"},"candidates":[FIRST,SECOND]}]},
        "after":{"fingerprint":"new","profile":{"parameters":"p","identity":"i","preprocessing":"f"},
            "rows":[{"row_uid":"r","evidence":"e","source_spectrum":"s","level":"L2","candidates":[AFTER]}]}}"#
        .replace("AFTER",after).replace("FIRST",FIRST).replace("SECOND",SECOND);
    (input, params)
}

#[test]
fn reordered_hits_preserve_review_and_original_areas() {
    let (input, source) = fixture("SECOND,FIRST");
    let before = input.clone();
    let archive = json(&source);
    let result = super::report_payload("libraries", &input, &archive).unwrap();
    assert_eq!(input, before);
    assert_eq!(value_text(&archive), value_text(&json(&source)));
    assert_eq!(
        result,
        evaluate(&input, &json(&fixture("FIRST,SECOND").1)).unwrap()
    );
    assert_eq!(at(&result, "library_before"), &text("old"));
    assert_eq!(at(&result, "library_after"), &text("new"));
    let row = at(&result, "rows.0.comparison");
    assert_eq!(at(row, "review_after.level"), &text("L1"));
    assert_eq!(at(row, "candidates.1.membership"), &text("stable"));
}

#[test]
fn new_tie_and_withdrawal_do_not_transfer_confirmation() {
    let (input, source) = fixture(r#"FIRST,{"key":"c","score":0.8,"rank":2,"spectrum":"C"}"#);
    let mut revision = json(&source);
    let result = evaluate(&input, &revision).unwrap();
    let row = at(&result, "rows.0.comparison");
    assert_eq!(at(row, "newly_ambiguous"), &Value::Bool(true));
    assert_eq!(at(row, "candidates.1.membership"), &text("lost"));
    assert_eq!(at(row, "candidates.2.membership"), &text("gained"));
    assert_eq!(at(row, "review_after"), &Value::Null);
    assert_eq!(at(row, "review_before.level"), &text("L1"));
    revision = json(&fixture("").1);
    let empty = evaluate(&input, &revision).unwrap();
    assert_eq!(
        at(&empty, "rows.0.comparison.candidates.0.membership"),
        &text("lost")
    );
}

#[test]
fn distinct_evidence_score_rank_and_level_changes() {
    let (input, source) = fixture(
        r#"{"key":"b","score":0.7,"rank":1,"spectrum":"B"},
        {"key":"a","score":0.6,"rank":2,"spectrum":"different"}"#,
    );
    let source = source.replace(
        r#""level":"L2","candidates""#,
        r#""level":"L3","candidates""#,
    );
    let result = evaluate(&input, &json(&source)).unwrap();
    let row = at(&result, "rows.0.comparison");
    assert_eq!(at(row, "level_changed"), &Value::Bool(true));
    assert_eq!(at(row, "candidates.0.evidence_changed"), &Value::Bool(true));
    assert_eq!(at(row, "candidates.0.score_changed"), &Value::Bool(true));
    assert_eq!(at(row, "candidates.1.membership"), &text("rank_changed"));
    assert_eq!(at(row, "candidates.1.score_changed"), &Value::Bool(false));
    assert_eq!(at(row, "review_invalidated"), &Value::Bool(true));
}

#[test]
fn refuse_unmatched_inputs_before_interpreting_hits() {
    let (input, source) = fixture("FIRST,FIRST");
    assert!(evaluate(&input, &json(&source)).is_err());
    for (params, reason) in [
        ("{}".to_string(), "missing_archive_inputs"),
        (
            source.replace(r#""fingerprint":"new""#, r#""fingerprint":"other""#),
            "fingerprint_mismatch",
        ),
        (
            source.replacen(r#""parameters":"p""#, r#""parameters":"different""#, 1),
            "incompatible_search_profiles",
        ),
    ] {
        assert_eq!(
            at(&evaluate(&input, &json(&params)).unwrap(), "reason"),
            &text(reason)
        );
    }
    for (replacement, reason) in [
        ("", "missing_source_spectrum"),
        ("other", "different_source_spectrum"),
    ] {
        let params = source.replacen(r#""s""#, &format!(r#""{replacement}""#), 1);
        assert_eq!(
            at(
                &evaluate(&input, &json(&params)).unwrap(),
                "rows.0.comparison.reason"
            ),
            &text(reason)
        );
    }
}

#[test]
fn missing_or_invalid_search_levels_cannot_carry_a_review() {
    let (input, source) = fixture("FIRST,SECOND");
    let level = r#""level":"L2","#;
    let (before, after) = source.split_once(level).unwrap();
    for invalid in [
        "", "null", "2", "false", "[]", "{}", r#"" ""#, r#""L9""#, r#""0""#, r#""L0""#, r#""L2x""#,
    ] {
        let field = if invalid.is_empty() {
            String::new()
        } else {
            format!(r#""level":{invalid},"#)
        };
        for params in [
            source.replace(level, &field),
            source.replacen(level, &field, 1),
            format!("{before}{level}{}", after.replace(level, &field)),
        ] {
            let result = evaluate(&input, &json(&params)).unwrap();
            assert_eq!(
                at(&result, "rows.0.comparison"),
                &stopped("missing_search_evidence")
            );
        }
    }
}

#[test]
fn search_levels_accept_annot_and_review_labels() {
    let (input, source) = fixture("FIRST,SECOND");
    for level in ["1", "2a", "2b", "3a", "3b", "4", "5", "L2a", "L3b"] {
        let result = evaluate(&input, &json(&source.replace("L2", level))).unwrap();
        assert_eq!(
            at(&result, "rows.0.comparison.review_after.level"),
            &text("L1")
        );
    }
}
