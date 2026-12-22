//! The list of transformations the user edits in mzFinder (`parse_transformations` of mzFinder) and its rows as extra rules of the hypotheses (L5): the changes
//! of formula that `transformation_table` adds to the known ones and the `lit:` comments of `literature`. `merge` returns the rules
//! file with the new rows appended (a change that a rule already looks for in every parent is not added twice, nor is a row with the name and the change of a
//! shipped rule; a `lit:` comment turns the rule of that change into a literature rule).
//! The error texts are those of the Python.

use mzlab_core::json::{self, Out, Value};

use super::Res;
use crate::transf_base::delta_text;

/// The old path of the rows of the list, which live in `crate::transf_base` so that `lists` does not depend on `legacy`.
pub use crate::transf_base::{parse, parse_delta, Delta, Row};

/// The reference of a comment that starts with `lit:` (case does not matter), if it has one.
fn literature(comment: &str) -> Option<String> {
    let c = comment.trim_start();
    let head: String = c.chars().take(3).collect();
    let rest = c.get(3..).filter(|_| head.eq_ignore_ascii_case("lit"))?;
    let reference = rest.trim_start().strip_prefix(':')?.trim();
    (!reference.is_empty()).then(|| reference.to_string())
}

fn set(rule: &mut Value, key: &str, v: Value) {
    if let Value::Obj(o) = rule {
        match o.iter_mut().find(|(k, _)| k == key) {
            Some((_, old)) => *old = v,
            None => o.push((key.to_string(), v)),
        }
    }
}

fn new_rule(r: &Row) -> Value {
    let s = |x: &str| Value::Str(x.to_string());
    Value::Obj(vec![
        ("id".into(), s(&r.name)),
        ("name".into(), s(&r.name)),
        ("formula_delta".into(), Value::Str(delta_text(&r.delta))),
        (
            "max_steps".into(),
            Value::Num(f64::from(r.max_repeat.unwrap_or(2))),
        ),
        ("prediction_level".into(), Value::Num(4.0)),
        ("source".into(), s("transformation_table")),
        ("rt_direction".into(), s("free")),
    ])
}

fn emit(v: &Value, o: &mut Out) {
    match v {
        Value::Null => o.raw("null"),
        Value::Bool(b) => o.raw(if *b { "true" } else { "false" }),
        Value::Num(n) => o.num(*n),
        Value::Str(s) => o.str(s),
        Value::Arr(a) => {
            o.raw("[");
            for (i, x) in a.iter().enumerate() {
                o.raw(if i > 0 { "," } else { "" });
                emit(x, o);
            }
            o.raw("]")
        }
        Value::Obj(m) => {
            o.raw("{");
            for (i, (k, x)) in m.iter().enumerate() {
                o.raw(if i > 0 { "," } else { "" }).str(k).raw(":");
                emit(x, o);
            }
            o.raw("}")
        }
    };
}

/// The mutable member `key` of an object value.
fn member<'a>(v: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match v {
        Value::Obj(o) => o.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

/// Whether `rule` (its change `d`) is used on every parent that can lose the elements of the change: no functional group, no `fallback`, no element beyond
/// those the change itself takes away. The other rules are left out on some parents, so they cannot stand for a row that the user asked for.
fn always_used(rule: &Value, d: &Delta) -> bool {
    let lost = |e: &str| {
        d.iter()
            .find(|(x, _)| x == e)
            .map_or(0, |(_, n)| (-n).max(0))
    };
    let implied = |k: &str, v: &Value| match (k, v) {
        ("all", Value::Obj(o)) => o
            .iter()
            .all(|(e, n)| n.f64().is_some_and(|n| lost(e) as f64 >= n)),
        ("any", v) => v.arr().iter().filter_map(Value::str).any(|e| lost(e) > 0),
        _ => false,
    };
    let requires = match rule.get("requires") {
        Some(Value::Obj(o)) => o.iter().all(|(k, v)| implied(k, v)),
        _ => true,
    };
    requires && rule.get("fallback").and_then(Value::bool) != Some(true)
}

/// The id a shipped rule has for the name of a row: `loss of SO2` -> `loss_of_so2`.
fn rule_id(name: &str) -> String {
    let words = name.split(|c: char| !c.is_alphanumeric());
    words
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("_")
}

/// The `regole_tp` file `base` (its default profile) with the rows of `text` as rules.
pub fn merge(base: &[u8], text: &str) -> Res<Vec<u8>> {
    let rows = crate::lists::from_legacy_text(text)?.transformation_rows();
    let unreadable = || "the rules of Tabui cannot be read".to_string();
    let mut file = json::parse(base).map_err(|_| unreadable())?;
    // an old base file is refused with the stable key of the rules reader, never merged into
    if file.get("version").and_then(Value::f64) != Some(f64::from(crate::hypo::RULES_VERSION)) {
        return Err("error.hypo.rulesVersion".to_string());
    }
    let default = file
        .get("default_profile")
        .and_then(Value::str)
        .map(String::from);
    let holder = default
        .as_deref()
        .and_then(|d| member(&mut file, "profiles").and_then(|p| member(p, d)));
    let Some(Value::Arr(list)) = holder.and_then(|h| member(h, "rules")) else {
        return Err(unreadable());
    };
    // a row with the name and the change of a shipped rule is that rule, with its conditions: the default list changes nothing
    let shipped: Vec<(String, Delta)> = list
        .iter()
        .map(|r| {
            let of = |k: &str| r.get(k).and_then(Value::str).unwrap_or("");
            (
                of("id").to_string(),
                parse_delta(of("formula_delta")).unwrap_or_default(),
            )
        })
        .collect();
    // the change of every rule and whether it is used on every parent
    let mut known: Vec<(Delta, bool)> = list
        .iter()
        .map(|r| {
            let t = r.get("formula_delta").and_then(Value::str).unwrap_or("");
            let d = parse_delta(t).unwrap_or_default();
            let always = always_used(r, &d);
            (d, always)
        })
        .collect();
    for r in rows.iter().filter(|r| !r.delta.is_empty()) {
        let named = (rule_id(&r.name), r.delta.clone());
        if !shipped.contains(&named) && !known.iter().any(|(d, always)| *always && *d == r.delta) {
            list.push(new_rule(r));
            known.push((r.delta.clone(), true));
        }
        if let Some(l) = literature(&r.comment) {
            // the first rule of the change and the one that is always used: the same reference on both
            let first = known.iter().position(|(d, _)| *d == r.delta);
            let used = known.iter().position(|(d, a)| *a && *d == r.delta);
            for at in first.into_iter().chain(used) {
                set(&mut list[at], "prediction_level", Value::Num(2.0));
                set(&mut list[at], "source", Value::Str(format!("lit:{l}")));
            }
        }
    }
    let mut o = Out::default();
    emit(&file, &mut o);
    Ok(o.0.into_bytes())
}

/// Class of a change for the table of the page: `halogen` (a halogen changes), `oxidation` (oxygen gained), `loss` (the mass goes down), `gain`.
fn class_of(d: &Delta) -> &'static str {
    let n = |e: &str| d.iter().find(|(x, _)| x == e).map_or(0, |(_, k)| *k);
    if ["Cl", "Br", "F", "I"].iter().any(|e| n(e) != 0) {
        "halogen"
    } else if n("O") > 0 {
        "oxidation"
    } else if mass_delta(d) < 0.0 {
        "loss"
    } else {
        "gain"
    }
}

fn mass_delta(d: &Delta) -> f64 {
    d.iter()
        .map(|(e, k)| mzlab_core::elements::mass_of(e).unwrap_or(0.0) * *k as f64)
        .sum()
}

/// One line of the list as a row for the table: `{"line","on","name","change","dm","class","note","lit"}`, or `{"line","on","error"}` for an active line that is wrong.
/// A `#` line that reads as a row is an inactive row (`on` false); any other comment gives no row. Lines are those of `text.split('\n')`.
pub fn describe(text: &str) -> String {
    let mut o = Out::default();
    o.raw("{\"rows\":[");
    let mut first = true;
    for (i, raw) in text.split('\n').enumerate() {
        let ln = raw.trim();
        let (on, body) = match ln.strip_prefix('#') {
            Some(rest) => (false, rest.trim_start_matches('#').trim()),
            None => (true, ln),
        };
        if body.is_empty() {
            continue;
        }
        let parsed = parse(body).and_then(|mut r| match r.pop() {
            Some(row) if !row.delta.is_empty() => Ok(row),
            _ => Err("no change".to_string()),
        });
        let (sep, ok) = (if first { "" } else { "," }, parsed.is_ok() || on);
        if !ok {
            continue;
        }
        first = false;
        o.raw(sep);
        match parsed {
            Ok(r) => {
                o.raw("{\"line\":")
                    .int(i as i64)
                    .raw(",\"on\":")
                    .raw(if on { "true" } else { "false" });
                o.raw(",\"name\":")
                    .str(&r.name)
                    .raw(",\"change\":")
                    .str(&delta_text(&r.delta));
                o.raw(",\"dm\":")
                    .num(mzlab_core::elements::round_half_up(mass_delta(&r.delta), 4));
                o.raw(",\"class\":")
                    .str(class_of(&r.delta))
                    .raw(",\"note\":")
                    .str(&r.comment);
                o.raw(",\"lit\":").raw(if literature(&r.comment).is_some() {
                    "true}"
                } else {
                    "false}"
                });
            }
            Err(e) => {
                o.raw("{\"line\":")
                    .int(i as i64)
                    .raw(",\"on\":true,\"error\":")
                    .str(&e)
                    .raw("}");
            }
        }
    }
    o.raw("]}");
    o.0
}
