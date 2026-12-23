//! Review-only plan. settings supplies upstream payload snapshots and explicit
//! candidates. Each action costs one aliquot from its named inventory, and
//! covers questions identified by (row_uid, question). Recompute marginal
//! coverage after every choice. Never emit instrument commands or files. A
//! recommended MS2 action keeps its targets: `follow_list` writes the reviewed one.
use super::{array, bad, input::rows_by_uid, key, Result, Value};
use mzlab_core::jsonb::{text, Obj};
use std::collections::{BTreeMap, BTreeSet};

fn label<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}
fn qty(v: &Value, k: &str) -> Option<f64> {
    v.get(k)?.f64().filter(|n| n.is_finite() && *n >= 0.)
}
fn count(v: &Value, k: &str) -> Option<usize> {
    qty(v, k)
        .filter(|n| n.fract() == 0. && *n <= u32::MAX as f64)
        .map(|x| x as usize)
}
fn many<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).map(Value::arr).unwrap_or_default()
}
fn questions(settings: &Value) -> BTreeSet<(&str, &str)> {
    let mut open = BTreeSet::new();
    if let Some(q) = settings.get("quality") {
        for s in many(q, "series") {
            if !many(s, "reasons").is_empty()
                || ["points", "intervals"]
                    .iter()
                    .any(|k| many(s, k).iter().any(|v| !many(v, "reasons").is_empty()))
            {
                open.insert((label(s, "row_uid"), "qc"));
            }
        }
    }
    if let Some(c) = settings.get("coverage") {
        for g in many(c, "grid") {
            if label(g, "decision") == "inconclusive" {
                open.insert((label(g, "row_uid"), "coverage"));
            }
        }
    }
    if let Some(b) = settings.get("blank") {
        let kind = label(settings, "blank_kind");
        if !kind.is_empty() {
            for r in many(b, "rows") {
                if many(r, "groups").iter().any(|g| {
                    g.get("blanks")
                        .and_then(|v| v.get(kind))
                        .is_some_and(|v| label(v, "reason") == "no_eligible_blank")
                }) {
                    open.insert((label(r, "row_uid"), "blank"));
                }
            }
        }
    }
    open
}

type Question<'a> = (&'a str, &'a str);
fn links(set: &BTreeSet<Question<'_>>) -> Value {
    Value::Arr(
        set.iter()
            .map(|(r, q)| {
                Obj::new()
                    .put("row_uid", text(r))
                    .put("question", text(q))
                    .done()
            })
            .collect(),
    )
}
struct Choice<'a> {
    id: &'a str,
    action: &'a str,
    stock: &'a str,
    cost: f64,
    covers: BTreeSet<Question<'a>>,
    targets: Vec<Value>,
}
/// The checked targets of an MS2 action, with the name the table gives each row.
fn kept(targets: &[Value], rows: &BTreeMap<&str, &Value>) -> Vec<Value> {
    let copy = |t: &Value| {
        let mut o = Obj::new().put("row_uid", text(label(t, "row_uid")));
        let row = rows.get(label(t, "row_uid"));
        if let Some(name) = row.and_then(|r| r.get("name")?.str()) {
            o.set("name", text(name));
        }
        for k in ["mz", "charge", "start_min", "end_min"] {
            if let Some(v) = t.get(k) {
                o.set(k, v.clone());
            }
        }
        o.done()
    };
    targets.iter().map(copy).collect()
}
fn assessment(candidate: &Value, s: &Value) -> &'static str {
    if !matches!(
        label(candidate, "action"),
        "blank" | "qc" | "dilution" | "standard" | "repeat" | "ms2"
    ) {
        return "unsupported_action";
    }
    if qty(candidate, "cost").is_none() {
        return "missing_cost";
    }
    if label(s, "mode").is_empty() || label(candidate, "mode") != label(s, "mode") {
        return "incompatible_mode";
    }
    if label(candidate, "action") != "ms2" {
        return "";
    }
    let Some(max) = count(s, "cycle_capacity").filter(|n| *n > 0) else {
        return "unknown_capacity";
    };
    let targets = many(candidate, "targets");
    if targets.is_empty() {
        return "missing_targets";
    }
    let mut windows = vec![];
    for t in targets {
        let (Some(l), Some(h), Some(mz)) = (qty(t, "start_min"), qty(t, "end_min"), qty(t, "mz"))
        else {
            return "missing_window";
        };
        // The charge is optional, a wrong one is not dropped in silence.
        let charge = t.get("charge").is_none() || count(t, "charge").is_some_and(|z| z > 0);
        if l >= h || mz <= 0. || !charge || label(t, "row_uid").is_empty() {
            return "invalid_target";
        }
        windows.push((l, h));
    }
    for (start, _) in &windows {
        if windows
            .iter()
            .filter(|(l, h)| l <= start && start <= h)
            .count()
            > max
        {
            return "cycle_capacity";
        }
    }
    ""
}
fn reject(id: &str, reason: &str) -> Value {
    Obj::new()
        .put("id", text(id))
        .put("reason", text(reason))
        .done()
}

fn rank(
    mut pool: BTreeMap<&str, Choice<'_>>,
    mut remaining: BTreeSet<Question<'_>>,
    mut stock: BTreeMap<&str, usize>,
    mut rejected: Vec<Value>,
) -> Value {
    let mut plan = vec![];
    loop {
        let mut next = None;
        for c in pool.values() {
            let gain = c.covers.intersection(&remaining).count();
            if gain == 0 || stock.get(c.stock).copied().unwrap_or(0) == 0 {
                continue;
            }
            if next.is_none_or(|(n, cost, _)| gain > n || (gain == n && c.cost < cost)) {
                next = Some((gain, c.cost, c.id));
            }
        }
        let Some((_, _, id)) = next else { break };
        let Some(c) = pool.remove(id) else { break };
        if let Some(n) = stock.get_mut(c.stock) {
            *n -= 1;
        }
        let added: BTreeSet<_> = remaining.intersection(&c.covers).copied().collect();
        remaining.retain(|q| !added.contains(q));
        let mut o = Obj::new()
            .put("id", text(id))
            .put("action", text(c.action))
            .put("stock", text(c.stock))
            .n("cost", c.cost)
            .put("new_questions", links(&added))
            .i("remaining", remaining.len() as i64);
        if !c.targets.is_empty() {
            o.set("targets", Value::Arr(c.targets));
        }
        plan.push(o.done());
    }
    for c in pool.values() {
        rejected.push(reject(
            c.id,
            if remaining.is_disjoint(&c.covers) {
                "no_new_question"
            } else {
                "no_aliquot"
            },
        ));
    }
    Obj::new()
        .put(
            "policy",
            text("most_new_questions_then_lowest_cost_then_id"),
        )
        .b("review_required", true)
        .put("ranked", Value::Arr(plan))
        .put("uncovered", links(&remaining))
        .put("rejected", Value::Arr(rejected))
        .done()
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let rows = rows_by_uid(inputs)?;
    let mut open = questions(settings);
    for q in many(settings, "questions") {
        open.insert((key(q, "row_uid")?, key(q, "question")?));
    }
    if open.iter().any(|(id, _)| !rows.contains_key(id)) {
        return Err(bad());
    }
    let mut stock = BTreeMap::new();
    for a in many(settings, "aliquots") {
        if stock
            .insert(key(a, "id")?, count(a, "count").ok_or_else(bad)?)
            .is_some()
        {
            return Err(bad());
        }
    }
    let mut pool = BTreeMap::new();
    let mut ids = BTreeSet::new();
    let mut rejected = vec![];
    for c in many(settings, "candidates") {
        let id = key(c, "id")?;
        if !ids.insert(id) {
            return Err(bad());
        }
        let reason = assessment(c, settings);
        if !reason.is_empty() {
            rejected.push(reject(id, reason));
            continue;
        }
        let action = label(c, "action");
        let mut covers = BTreeSet::new();
        for q in array(c, "covers")? {
            covers.insert((key(q, "row_uid")?, key(q, "question")?));
        }
        if action == "ms2" {
            let targets: BTreeSet<_> = many(c, "targets")
                .iter()
                .map(|t| label(t, "row_uid"))
                .collect();
            if targets.iter().any(|r| !rows.contains_key(r))
                || covers.iter().any(|(r, _)| !targets.contains(r))
            {
                rejected.push(reject(id, "unlinked_target"));
                continue;
            }
        }
        let targets = if action == "ms2" {
            kept(many(c, "targets"), &rows)
        } else {
            vec![]
        };
        pool.insert(
            id,
            Choice {
                id,
                action,
                stock: label(c, "stock"),
                cost: qty(c, "cost").ok_or_else(bad)?,
                covers,
                targets,
            },
        );
    }
    Ok(rank(pool, open, stock, rejected))
}

#[cfg(test)]
fn plan(settings: &str) -> Value {
    let inputs = super::parse(br#"{"rows":[{"row_uid":"r"}]}"#).unwrap();
    evaluate(&inputs, &super::parse(settings.as_bytes()).unwrap()).unwrap()
}
#[test]
fn duplicate_evidence_and_competing_actions() {
    let p = plan(
        r#"{
 "quality":{"series":[{"row_uid":"r","reasons":["step"]}]},
 "coverage":{"grid":[{"row_uid":"r","decision":"inconclusive"}]},
 "blank_kind":"field","blank":{"rows":[{"row_uid":"r","groups":[{"blanks":{"field":{"reason":"no_eligible_blank"}}}]}]},
 "mode":"dda","cycle_capacity":2,
 "questions":[{"row_uid":"r","question":"blank"},{"row_uid":"r","question":"spectrum"}],
 "aliquots":[{"id":"a","count":1},{"id":"b","count":1}],
 "candidates":[
 {"id":"z","action":"blank","cost":1,"stock":"b","mode":"dda","covers":[{"row_uid":"r","question":"blank"}]},
 {"id":"a","action":"blank","cost":1,"stock":"b","mode":"dda","covers":[{"row_uid":"r","question":"blank"},{"row_uid":"r","question":"blank"}]},
 {"id":"s","action":"ms2","cost":2,"stock":"a","mode":"dda","targets":[{"row_uid":"r","mz":200,"start_min":1,"end_min":2}],"covers":[{"row_uid":"r","question":"spectrum"},{"row_uid":"r","question":"coverage"}]},
 {"id":"x","action":"qc","cost":0,"stock":"a","mode":"dda","covers":[{"row_uid":"r","question":"qc"}]}
 ]}"#,
    );
    let ranked = many(&p, "ranked");
    assert_eq!(ranked.len(), 2);
    assert_eq!(label(&ranked[0], "id"), "s");
    assert_eq!(label(&ranked[1], "id"), "a");
    assert_eq!(many(&ranked[1], "new_questions").len(), 1);
    assert_eq!(many(&p, "uncovered").len(), 1);
    let rejected = many(&p, "rejected");
    assert_eq!(label(&rejected[0], "reason"), "no_aliquot");
    assert_eq!(label(&rejected[1], "reason"), "no_new_question");
    assert!(p.get("commands").is_none());
}
#[test]
fn require_mode_windows_and_capacity() {
    let c = super::parse(
        br#"{"action":"ms2","mode":"dda","cost":1,"targets":[
 {"row_uid":"r","mz":11,"start_min":1,"end_min":3},
 {"row_uid":"r","mz":12,"start_min":2,"end_min":4}]}"#,
    )
    .unwrap();
    for (s, expected) in [
        (r#"{"mode":"dia"}"#, "incompatible_mode"),
        (r#"{"mode":"dda"}"#, "unknown_capacity"),
        (r#"{"mode":"dda","cycle_capacity":1}"#, "cycle_capacity"),
        (r#"{"mode":"dda","cycle_capacity":2}"#, ""),
    ] {
        assert_eq!(
            assessment(&c, &super::parse(s.as_bytes()).unwrap()),
            expected
        );
    }
}
