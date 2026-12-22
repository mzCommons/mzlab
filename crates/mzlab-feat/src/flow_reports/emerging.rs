//! Explicit history mapping, one representative sample per campaign and track.
//! settings.campaigns is chronological, never inferred from row or file order.
//! settings.mappings links track_id to row_uid and file_uid with evidence.
//! "rising" describes strictly increasing positive raw areas in >=3 comparable
//! campaigns, not a statistical trend, concentration change or identification.
use super::{array, bad, key, Result, Value};
use mzlab_core::jsonb::{text, Obj};
use std::collections::{BTreeMap, BTreeSet};

fn tag<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("").trim()
}
fn labels(s: &BTreeSet<&str>) -> Value {
    Value::Arr(s.iter().map(|v| text(v)).collect())
}
fn positive(v: &Value, k: &str) -> Option<f64> {
    v.get(k)?.f64().filter(|x| x.is_finite() && *x > 0.)
}
struct Hit<'a> {
    mapping: &'a Value,
    file: &'a Value,
    cell: &'a Value,
}
type Tracks<'a> = BTreeMap<&'a str, BTreeMap<(usize, &'a str, &'a str), Hit<'a>>>;
fn join<'a>(inputs: &'a Value, mappings: &'a [Value], order: &[&str]) -> Result<Tracks<'a>> {
    let mut files = BTreeMap::new();
    for (i, f) in array(inputs, "files")?.iter().enumerate() {
        if files.insert(key(f, "file_uid")?, (i, f)).is_some() {
            return Err(bad());
        }
    }
    let mut rows = BTreeMap::new();
    for r in array(inputs, "rows")? {
        if rows
            .insert(key(r, "row_uid")?, array(r, "cells")?)
            .is_some()
        {
            return Err(bad());
        }
    }
    let mut tracks = Tracks::new();
    for m in mappings {
        let id = key(m, "track_id")?;
        let uid = key(m, "row_uid")?;
        let fid = key(m, "file_uid")?;
        let &(i, file) = files.get(fid).ok_or_else(bad)?;
        let campaign = key(file, "campaign")?;
        let pos = order.iter().position(|x| *x == campaign).ok_or_else(bad)?;
        let cell = rows.get(uid).and_then(|v| v.get(i)).ok_or_else(bad)?;
        if key(cell, "file_uid")? != fid
            || m.get("campaign").is_some_and(|v| v.str() != Some(campaign))
        {
            return Err(bad());
        }
        let hit = Hit {
            mapping: m,
            file,
            cell,
        };
        if tracks
            .entry(id)
            .or_default()
            .insert((pos, uid, fid), hit)
            .is_some()
        {
            return Err(bad());
        }
    }
    Ok(tracks)
}

fn inspect(h: &Hit, issues: &mut BTreeSet<&'static str>) -> Option<f64> {
    let m = h.mapping;
    if tag(h.file, "role") != "sample" || !tag(h.file, "sample_exclusion").is_empty() {
        issues.insert("excluded_sample");
    }
    if tag(m, "match") != "unique"
        || m.get("alternatives")
            .is_some_and(|v| !matches!(v,Value::Arr(a) if a.is_empty()))
    {
        issues.insert("ambiguous_mapping");
    }
    for k in ["background", "drift"] {
        match m.get(k) {
            Some(Value::Bool(false)) => (),
            Some(Value::Bool(true)) => {
                issues.insert(k);
            }
            _ => {
                issues.insert("missing_controls");
            }
        }
    }
    if m.get("aligned_rt_min")
        .and_then(Value::f64)
        .is_none_or(|r| !r.is_finite() || r < 0.)
        || positive(m, "mz").is_none()
    {
        issues.insert("missing_alignment");
    }
    if !matches!(m.get("evidence"),Some(Value::Arr(a)) if a.iter().any(|e|matches!(e.str(),Some("isotope"|"adduct"|"spectrum"|"standard"))))
    {
        issues.insert("insufficient_evidence");
    }
    match tag(h.cell, "signal") {
        "absent" => None,
        "detected" if positive(h.cell, "area").is_some() => positive(h.cell, "area"),
        _ => {
            issues.insert("unassessable_channel");
            None
        }
    }
}
fn classify(areas: &[Option<f64>], flags: &BTreeSet<&str>) -> &'static str {
    if !flags.is_empty() {
        return "unassessable";
    }
    let count = areas.iter().flatten().count();
    if count == 0 {
        return "not_detected";
    }
    if count == areas.len() {
        if count >= 3 && areas.windows(2).all(|w| w[1] > w[0]) {
            return "rising";
        }
        return "persistent";
    }
    if count == 1 && areas.last().is_some_and(Option::is_some) {
        return "new";
    }
    if count > 1 {
        return "recurring";
    }
    "historical"
}

fn observation(h: &Hit, campaign: &str) -> Value {
    let mut item = Obj::new()
        .put("campaign", text(campaign))
        .put("signal", text(tag(h.cell, "signal")))
        .put("area", h.cell.get("area").cloned().unwrap_or(Value::Null));
    for k in [
        "row_uid",
        "file_uid",
        "method_version",
        "sensitivity_version",
        "match",
        "alternatives",
        "aligned_rt_min",
        "mz",
        "evidence",
        "spectrum_ref",
        "spectrum",
        "adduct",
        "isotope",
        "kendrick",
        "pfas",
        "trend",
        "background",
        "drift",
    ] {
        if let Some(v) = h.mapping.get(k) {
            item.set(k, v.clone());
        }
    }
    item.done()
}
fn summarize(
    id: &str,
    hits: &BTreeMap<(usize, &str, &str), Hit>,
    order: &[&str],
    shared: &BTreeSet<(&str, &str)>,
) -> Value {
    let mut flags = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut areas = vec![None; order.len()];
    let mut observations = vec![];
    let mut methods = BTreeSet::new();
    let mut sensitivity = BTreeSet::new();
    let mut matrices = BTreeSet::new();
    for (&(pos, row, file), h) in hits {
        if !seen.insert(pos) {
            flags.insert("split_or_multiple");
        }
        if shared.contains(&(row, file)) {
            flags.insert("merge");
        }
        methods.insert(tag(h.mapping, "method_version"));
        sensitivity.insert(tag(h.mapping, "sensitivity_version"));
        matrices.insert(tag(h.file, "matrix"));
        areas[pos] = inspect(h, &mut flags);
        observations.push(observation(h, order[pos]));
    }
    for (values, reason) in [
        (methods, "method_change"),
        (sensitivity, "sensitivity_change"),
        (matrices, "matrix_change"),
    ] {
        if values.contains("") {
            flags.insert("missing_metadata");
        }
        if values.len() > 1 {
            flags.insert(reason);
        }
    }
    if seen.len() != order.len() || order.len() < 2 {
        flags.insert("incomplete_history");
    }
    let status = classify(&areas, &flags);
    let detected = areas
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|_| text(order[i])))
        .collect::<Vec<_>>();
    let first = if flags.is_empty() {
        detected.first().cloned().unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    Obj::new()
        .put("track_id", text(id))
        .put("status", text(status))
        .put("flags", labels(&flags))
        .put("first_detected", first)
        .put("observations", Value::Arr(observations))
        .b("carry_decision", false)
        .done()
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let source = settings
        .get("sources")
        .map(|s| tag(s, "history"))
        .unwrap_or("");
    if source.is_empty()
        || settings.get("mappings").is_none()
        || settings.get("campaigns").is_none()
    {
        return Ok(Obj::new()
            .put("status", text("needs_explicit_history"))
            .done());
    }
    let order = array(settings, "campaigns")?
        .iter()
        .map(|v| v.str().filter(|s| !s.trim().is_empty()).ok_or_else(bad))
        .collect::<Result<Vec<_>>>()?;
    if order.iter().collect::<BTreeSet<_>>().len() != order.len() {
        return Err(bad());
    }
    let tracks = join(inputs, array(settings, "mappings")?, &order)?;
    let mut seen = BTreeSet::new();
    let mut shared = BTreeSet::new();
    for hits in tracks.values() {
        for &(_, row, file) in hits.keys() {
            if !seen.insert((row, file)) {
                shared.insert((row, file));
            }
        }
    }
    let mut reports = vec![];
    let mut candidates = vec![];
    for (id, hits) in tracks {
        let report = summarize(id, &hits, &order, &shared);
        if matches!(
            tag(&report, "status"),
            "new" | "recurring" | "persistent" | "rising"
        ) {
            if let Some(h) = hits
                .values()
                .rev()
                .find(|h| tag(h.cell, "signal") == "detected")
            {
                let mut target = Obj::new().put("track_id", text(id));
                for k in [
                    "row_uid",
                    "file_uid",
                    "mz",
                    "aligned_rt_min",
                    "spectrum_ref",
                    "spectrum",
                ] {
                    target.set(k, h.mapping.get(k).cloned().unwrap_or(Value::Null));
                }
                candidates.push(target.done());
            }
        }
        reports.push(report);
    }
    Ok(Obj::new()
        .put("history", text(source))
        .put("tracks", Value::Arr(reports))
        .put("review_candidates", Value::Arr(candidates))
        .put("metric", text("raw_area"))
        .done())
}

#[cfg(test)]
fn mapping(id: &str, track: &str, row: &str) -> Obj {
    Obj::new()
        .put("track_id", text(track))
        .put("row_uid", text(row))
        .put("file_uid", text(id))
        .put("match", text("unique"))
        .put("method_version", text("m1"))
        .put("sensitivity_version", text("s1"))
        .n("mz", 301.)
        .n("aligned_rt_min", 3.)
        .b("background", false)
        .b("drift", false)
        .put("evidence", Value::Arr(vec![text("isotope")]))
}
#[cfg(test)]
fn run(states: [&str; 3], changes: &str, reverse: bool) -> Value {
    let mut files = vec![];
    let mut cells = vec![];
    let mut mappings = vec![];
    for (i, id) in ["a", "b", "c"].iter().enumerate() {
        files.push(
            Obj::new()
                .put("file_uid", text(id))
                .put("role", text("sample"))
                .put("campaign", text(id))
                .put("matrix", text("water"))
                .done(),
        );
        cells.push(
            Obj::new()
                .put("file_uid", text(id))
                .put("signal", text(states[i]))
                .put(
                    "area",
                    if states[i] == "detected" {
                        mzlab_core::jsonb::num(i as f64 + 1.)
                    } else {
                        Value::Null
                    },
                )
                .done(),
        );
        let mut m = mapping(id, "ion", "r");
        if i == 2 {
            match changes {
                "split" => mappings.push(mapping(id, "ion", "r2").done()),
                "merge" => mappings.push(mapping(id, "other", "r").done()),
                "isomer" => m.set("alternatives", Value::Arr(vec![text("r2")])),
                "method" => m.set("method_version", text("m2")),
                "sensitivity" => m.set("sensitivity_version", text("s2")),
                "ambiguous" => m.set("match", text("ambiguous")),
                "drifting_blank" => {
                    m.set("background", Value::Bool(true));
                    m.set("drift", Value::Bool(true));
                }
                "linked" => {
                    m.set("spectrum_ref", text("c:scan:7"));
                    m.set(
                        "spectrum",
                        Obj::new()
                            .n("precursor_mz", 301.)
                            .put(
                                "peaks",
                                Value::Arr(vec![Value::Arr(vec![
                                    Value::Num(125.),
                                    Value::Num(80.),
                                ])]),
                            )
                            .done(),
                    );
                }
                "blank" => m.set("background", Value::Bool(true)),
                "drift" => m.set("drift", Value::Bool(true)),
                _ => (),
            }
        }
        mappings.push(m.done());
    }
    if reverse {
        files.reverse();
        cells.reverse();
        mappings.reverse();
    }
    let rows = ["r", "r2"]
        .iter()
        .map(|id| {
            Obj::new()
                .put("row_uid", text(id))
                .put("cells", Value::Arr(cells.clone()))
                .done()
        })
        .collect();
    let input = Obj::new()
        .put("files", Value::Arr(files))
        .put("rows", Value::Arr(rows))
        .done();
    let options = Obj::new()
        .put("sources", Obj::new().put("history", text("v1")).done())
        .put("mappings", Value::Arr(mappings))
        .put(
            "campaigns",
            Value::Arr(vec![text("a"), text("b"), text("c")]),
        )
        .done();
    evaluate(&input, &options).unwrap()
}
#[test]
fn stable_tracks() {
    for (states, expected) in [
        (["detected", "absent", "detected"], "recurring"),
        (["absent", "absent", "detected"], "new"),
        (["detected"; 3], "rising"),
    ] {
        let result = run(states, "", false);
        assert_eq!(result, run(states, "", true));
        let track = &array(&result, "tracks").unwrap()[0];
        assert_eq!(tag(track, "status"), expected);
        assert_eq!(tag(track, "track_id"), "ion");
        assert_eq!(array(&result, "review_candidates").unwrap().len(), 1);
    }
    assert_eq!(
        classify(&[Some(1.), Some(1.), Some(1.)], &BTreeSet::new()),
        "persistent"
    );
}
#[test]
fn reject_ambiguous_or_incomparable_history() {
    for change in [
        "split",
        "merge",
        "ambiguous",
        "drifting_blank",
        "isomer",
        "method",
        "sensitivity",
        "blank",
        "drift",
        "new_channel",
    ] {
        let mut states = ["detected"; 3];
        if change == "new_channel" {
            states[0] = "not_acquired";
        }
        let result = run(states, change, false);
        for track in array(&result, "tracks").unwrap() {
            assert_eq!(tag(track, "status"), "unassessable");
            assert_eq!(track.get("carry_decision"), Some(&Value::Bool(false)));
            let flags = array(track, "flags").unwrap();
            let reason = match change {
                "split" => "split_or_multiple",
                "isomer" | "ambiguous" => "ambiguous_mapping",
                "method" => "method_change",
                "sensitivity" => "sensitivity_change",
                "blank" | "drifting_blank" => "background",
                "new_channel" => "unassessable_channel",
                _ => change,
            };
            assert!(flags.contains(&text(reason)), "{change}: {flags:?}");
            assert_eq!(track.get("first_detected"), Some(&Value::Null));
        }
        assert!(array(&result, "review_candidates").unwrap().is_empty());
    }
}

#[test]
fn drifting_blank_keeps_both_warnings() {
    let v = run(["detected"; 3], "drifting_blank", false);
    let t = &array(&v, "tracks").unwrap()[0];
    assert_eq!(
        array(t, "flags").unwrap(),
        &[text("background"), text("drift")]
    );
}

#[test]
fn alternatives_survive_even_when_no_decision_can_transfer() {
    for case in ["isomer", "ambiguous"] {
        let v = run(["detected"; 3], case, true);
        let t = &array(&v, "tracks").unwrap()[0];
        let last = &array(t, "observations").unwrap()[2];
        if case == "isomer" {
            assert_eq!(array(last, "alternatives").unwrap(), &[text("r2")]);
        } else {
            assert_eq!(tag(last, "match"), "ambiguous");
        }
    }
}

#[test]
fn reacquisition_preserves_supplied_spectrum_and_source() {
    let v = run(["detected", "absent", "detected"], "linked", true);
    let t = &array(&v, "tracks").unwrap()[0];
    let last = &array(t, "observations").unwrap()[2];
    let target = &array(&v, "review_candidates").unwrap()[0];
    assert_eq!(tag(target, "file_uid"), "c");
    assert_eq!(tag(target, "spectrum_ref"), "c:scan:7");
    assert_eq!(target.get("spectrum"), last.get("spectrum"));
    let spectrum = target.get("spectrum").unwrap();
    assert_eq!(
        array(spectrum, "peaks").unwrap(),
        &[Value::Arr(vec![Value::Num(125.), Value::Num(80.)])]
    );
}
