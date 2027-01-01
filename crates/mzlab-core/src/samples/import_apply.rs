//! Lays one row of an imported table over its sample: each value it changes is logged and keeps the table and row
//! as its provenance.

use super::*;
use crate::samples::csv::{fixed, FIXED};

/// Lays the row `r` over the sample `s`, logging each value it changes and recording `source` (the table and row) as its provenance;
/// false when the role word is not a role.
pub(super) fn apply(s: &mut Sample, r: &Row, source: &str, log: &mut Vec<String>) -> bool {
    let (mut changed, mut given) = (Vec::new(), Vec::new());
    let concentration = s.conc;
    let known = lay(s, r, &mut changed, &mut given, log);
    if r.study.bare() && s.conc != concentration {
        // the unit is assumed, not read: say which one
        log.push(obj(&[
            ("what", "bare_concentration".into()),
            ("row", r.n.to_string()),
            ("file", s.file.clone()),
            ("from", String::new()),
            ("to", s.unit.clone().unwrap_or_default()),
        ]));
    }
    for field in changed {
        marks::set(&mut s.provenance, &field, source);
    }
    // The record the table carries says where its values came from before this table. It speaks for the values this row gives, and for
    // what the sample holds nothing of: a value kept because its column is ignored, absent or empty keeps its own source.
    if let Some(p) = &r.rest.provenance {
        for key in &given {
            match marks::of(p, key) {
                Some(from) => marks::set(&mut s.provenance, key, from),
                None => marks::remove(&mut s.provenance, key),
            }
        }
        for (key, from) in p {
            if !given.contains(key) && marks::of(&s.provenance, key).is_none() && !holds(s, key) {
                marks::set(&mut s.provenance, key, from);
            }
        }
    }
    known
}

fn holds(s: &Sample, key: &str) -> bool {
    s.extra_of(key).is_some()
        || marks::of(&s.missing, key).is_some()
        || (FIXED.contains(&key) && !matches!(fixed(s, key).as_str(), "" | "false"))
}

/// `changed`: the fields whose value the row changes; `given`: every field it states, changed or not.
fn lay(
    s: &mut Sample,
    r: &Row,
    changed: &mut Vec<String>,
    given: &mut Vec<String>,
    log: &mut Vec<String>,
) -> bool {
    let file = s.file.clone();
    let mut change = |what: &str, from: &str, to: &str| {
        let key = match what {
            "role" => "kind",
            "sample_name" => "sample_id",
            w => w.strip_prefix("extra:").unwrap_or(w),
        };
        given.push(key.to_string());
        if from != to {
            changed.push(key.to_string());
            log.push(obj(&[
                ("what", what.into()),
                ("row", r.n.to_string()),
                ("file", file.clone()),
                ("from", from.into()),
                ("to", to.into()),
            ]));
        }
    };
    if !r.name.is_empty() {
        change("sample_name", &s.sample_id, &r.name);
        s.sample_id = r.name.clone();
    }
    if !r.group.is_empty() {
        change("group", &s.group, &r.group);
        s.group = r.group.clone();
    }
    for (name, value) in &r.extra {
        let before = s.extra_of(name).map_or_else(String::new, display);
        change(&format!("extra:{name}"), &before, &display(value));
        s.set_extra(name, value.clone());
    }
    for (name, word) in &r.missing {
        let before = s.extra_of(name).map_or_else(String::new, display);
        let before = marks::of(&s.missing, name).map_or(before, String::from);
        change(&format!("extra:{name}"), &before, word);
        s.mark_missing(name, word);
    }
    if let Some(label) = r.study.label() {
        let before = s
            .extra_of(REPLICATE_GROUP)
            .map_or_else(String::new, display);
        change(&format!("extra:{REPLICATE_GROUP}"), &before, label);
        s.set_extra(REPLICATE_GROUP, Cell::Text(label.to_string()));
    }
    rest::apply(s, &r.rest, &mut change);
    phase::apply(s, &r.phase, &mut change);
    study::apply(s, &r.study, &mut change);
    if r.role.is_empty() {
        return true;
    }
    let Some((kind, blank)) = role_of(&r.role) else {
        return false;
    };
    if kind == "blank" && s.kind == "blank" && blank.is_none() {
        change("role", kind, kind); // stated, unchanged
        return true;
    }
    let label = |role: &str, subtype: Option<&str>| match subtype {
        Some(b) => format!("{role}/{b}"),
        None => role.to_string(),
    };
    let before = label(&s.kind, s.blank_kind.as_deref());
    change("role", &before, &label(kind, blank));
    s.kind = kind.into();
    s.blank_kind = blank.map(String::from);
    true
}
