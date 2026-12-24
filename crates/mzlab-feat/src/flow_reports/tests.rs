use super::*;
use mzlab_core::samples::{self, Cell, Sample, Table};

fn sample(name: &str, role: &str, order: u32) -> Sample {
    let mut s = Sample::new(name, "", order);
    s.kind = role.into();
    s.sample_id = "physical".into();
    s.group = "group".into();
    s.set_extra("vial", Cell::Text("portion".into()));
    s
}

fn request(mut samples: Vec<Sample>, signals: &[(&str, &str)], reports: &str, q: &str) -> String {
    let mut files = Vec::new();
    let mut cells = Vec::new();
    for (s, (state, area)) in samples.iter().zip(signals) {
        let uid = input::file_uid(s);
        files.push(format!(r#"{{"file":"{}","file_uid":"{uid}"}}"#, s.file));
        cells.push(format!(r#"{{"state":"{state}","area":{area}}}"#));
    }
    samples.reverse();
    let table = samples::table_to_json(&Table {
        samples,
        columns: vec![],
    });
    format!(
        r#"{{"schema":"flow-report-input/1","reports":{reports},
 "provenance":{{"schema":"prov/1","plan_sha256":"test"}},
 "columns":{{"aliquot":"vial"}},"samples":{table},"quantities":{q},
 "attrib":{{"schema":"attrib/1","files":[{}],
 "rows":[{{"id":7,"row_uid":"r","evidence":"proof","level":null}}],
 "measures":[{{"id":7,"cells":[{}]}}]}}}}"#,
        files.join(","),
        cells.join(",")
    )
}

fn result(s: &str) -> Value {
    parse(run(s.as_bytes()).unwrap().as_bytes()).unwrap()
}
fn status<'a>(v: &'a Value, id: &str) -> &'a str {
    key(
        array(v, "nodes")
            .unwrap()
            .iter()
            .find(|n| key(n, "id").ok() == Some(id))
            .unwrap(),
        "status",
    )
    .unwrap()
}

#[test]
fn registry_without_table() {
    let v = result(r#"{"schema":"flow-report-input/1","reports":{}}"#);
    assert_eq!(array(&v, "registry").unwrap().len(), 12);
    assert!(array(&v, "nodes").unwrap().is_empty());
}

#[test]
fn shuffle_files_and_preserve_zero_and_roles() {
    let a = sample("first", "sample", 2);
    let mut b = sample("again", "sample", 1);
    b.reinjection = true;
    let c = sample("control", "qc", 3);
    let d = sample("reference", "blank", 4);
    let reports = r#"{"blank":{},"quality":{},"libraries":{},"occurrence":{},"paired":false}"#;
    let mut samples = vec![a, b, c, d];
    let mut signals = vec![
        ("detected", "0"),
        ("filled", "1"),
        ("targeted", "2"),
        ("absent", "null"),
    ];
    let v = result(&request(samples.clone(), &signals, reports, "{}"));
    samples.reverse();
    signals.reverse();
    assert_eq!(v, result(&request(samples, &signals, reports, "{}")));
    let inputs = field(&v, "inputs").unwrap();
    let files = array(inputs, "files").unwrap();
    let cells = array(&array(inputs, "rows").unwrap()[0], "cells").unwrap();
    for (f, c) in files.iter().zip(cells) {
        assert_eq!(key(f, "file_uid").unwrap(), key(c, "file_uid").unwrap());
        assert_eq!(key(f, "aliquot").unwrap(), "portion");
        let (reason, signal, area) = match key(f, "file").unwrap() {
            "first" => ("", "detected", Some(0.)),
            "again" => ("technical", "filled", Some(1.)),
            "control" => ("control", "targeted", Some(2.)),
            "reference" => ("blank", "absent", None),
            _ => panic!(),
        };
        assert_eq!(field(f, "sample_exclusion").unwrap().str(), Some(reason));
        assert_eq!(key(c, "signal").unwrap(), signal);
        assert_eq!(field(c, "area").unwrap().f64(), area);
    }
    assert_eq!(status(&v, "blank"), "ready");
    assert_eq!(status(&v, "quality"), "ready");
    assert_eq!(status(&v, "libraries"), "unavailable");
    assert_eq!(status(&v, "occurrence"), "partial");
    assert_eq!(status(&v, "paired"), "failed");
}

fn single(q: &str) -> String {
    request(
        vec![sample("one", "sample", 1)],
        &[("detected", "0")],
        r#"{"blank":{},"mixtures":{},"follow_up":{}}"#,
        q,
    )
}

#[test]
fn missing_is_never_zero() {
    for state in ["detected", "not acquired", "error", "not processed"] {
        let req = single("{}").replace(
            r#""detected","area":0"#,
            &format!(r#""{state}","area":null"#),
        );
        let v = result(&req);
        let r = &array(field(&v, "inputs").unwrap(), "rows").unwrap()[0];
        let c = &array(r, "cells").unwrap()[0];
        assert!(field(c, "area").unwrap().is_null());
        assert_eq!(key(c, "signal").unwrap(), state);
        assert_eq!(status(&v, "follow_up"), "unavailable");
    }
}

fn quant(validity: &str, censor: &str) -> String {
    let uid = input::file_uid(&sample("one", "sample", 1));
    format!(
        r#"{{"r":{{"{uid}":{{"unit":"counts","method_version":"v1","limit_source":"standard","lod":1,"loq":2,"validity":"{validity}","censor":"{censor}","exclusion":"review"}}}}}}"#
    )
}

#[test]
fn preserve_censoring_and_validity() {
    for (validity, censor) in [
        ("invalid", "none"),
        ("missing", "none"),
        ("valid", "below_detection"),
        ("valid", "below_quantification"),
    ] {
        let q = quant(validity, censor);
        let v = result(&single(&q));
        assert_eq!(
            value_text(field(field(&v, "inputs").unwrap(), "quantities").unwrap()),
            value_text(&parse(q.as_bytes()).unwrap())
        );
    }
}

#[test]
fn cache_is_local_to_each_setting_and_dependency() {
    let mut cache = Cache::default();
    let original = single("{}");
    let first = cache.run(original.as_bytes()).unwrap();
    assert_eq!(
        status(&parse(first.as_bytes()).unwrap(), "blank"),
        "partial"
    );
    let before = cache.slots.clone();
    let changed = original.replace(r#""blank":{}"#, r#""blank":{"statistic":"mean"}"#);
    assert_eq!(
        cache.run(changed.as_bytes()).unwrap(),
        run(changed.as_bytes()).unwrap()
    );
    assert_ne!(before[0], cache.slots[0]);
    assert_eq!(before[1..], cache.slots[1..]);
    let q = single(&quant("valid", "below_detection"));
    let _ = cache.run(q.as_bytes()).unwrap();
    for (i, (id, _)) in REPORTS.iter().enumerate() {
        assert_eq!(before[i] != cache.slots[i], *id == "mixtures");
    }
    assert_eq!(cache.run(original.as_bytes()).unwrap(), first);
}

#[test]
fn refuse_stale_or_invalid_joins() {
    let req = single("{}");
    for bad in [
        req.replace("file_uid", "unknown"),
        req.replace("detected", "not acquired"),
        req.replace("attrib/1", "report/2"),
        single(&quant("invalid", "none").replace("loq\":2", "loq\":0")),
    ] {
        assert!(run(bad.as_bytes()).is_err());
    }
}

#[test]
fn external_inputs_are_specific_to_the_requested_node() {
    let req = single("{}").replace(r#""blank":{}"#,r#""libraries":{"sources":{"library_before":"old","library_after":"new"}},"blank":{"sources":{"blank":"pretend"}}"#);
    let v = result(&req);
    assert_eq!(status(&v, "libraries"), "ready");
    assert_eq!(status(&v, "blank"), "failed");
    assert_eq!(status(&v, "follow_up"), "ready");
    assert!(!run(req.as_bytes()).unwrap().ends_with('\n'));
}

#[test]
fn changing_notes_does_not_change_scientific_bytes() {
    let a = single("{}");
    let b = a.replace(r#""note":"""#, r#""note":"free text""#);
    assert_ne!(a, b);
    assert_eq!(result(&a), result(&b));
}

#[test]
fn optional_sources_invalidate_only_their_consumers() {
    fn build(method: &str, instrument: &str, kind: &str, tag: &str) -> String {
        let mut f = sample("one", "sample", 1);
        f.file_data = Some(samples::FileData {
            method: method.into(),
            instrument: instrument.into(),
            ..Default::default()
        });
        f.set_extra("qc_kind", Cell::Text(kind.into()));
        let mut req = request(
            vec![f],
            &[("detected", "0")],
            r#"{"blank":{},"quality":{},"mixtures":{}}"#,
            "{}",
        );
        req.pop();
        format!(r#"{req},"known_background":{{"r":{{"source":"ref","bg_level":"{tag}"}}}}}}"#)
    }
    let mut cache = Cache::default();
    let original = build("M", "I", "pool", "low");
    let first = cache.run(original.as_bytes()).unwrap();
    let v = parse(first.as_bytes()).unwrap();
    let inputs = field(&v, "inputs").unwrap();
    let f = &array(inputs, "files").unwrap()[0];
    assert_eq!(key(f, "method").unwrap(), "M");
    assert_eq!(key(f, "instrument").unwrap(), "I");
    assert_eq!(key(f, "qc_kind").unwrap(), "pool");
    assert_eq!(
        key(
            field(field(inputs, "known_background").unwrap(), "r").unwrap(),
            "source"
        )
        .unwrap(),
        "ref"
    );
    let before = cache.slots.clone();
    for (req, blank, quality) in [
        (build("N", "I", "pool", "low"), true, true),
        (build("M", "J", "pool", "low"), false, true),
        (build("M", "I", "spike", "low"), false, true),
        (build("M", "I", "pool", "high"), true, false),
    ] {
        assert_eq!(
            cache.run(req.as_bytes()).unwrap(),
            run(req.as_bytes()).unwrap()
        );
        assert_eq!(before[0] != cache.slots[0], blank);
        assert_eq!(before[1] != cache.slots[1], quality);
        assert_eq!(before[2..], cache.slots[2..]);
        assert_eq!(cache.run(original.as_bytes()).unwrap(), first);
    }
    assert!(run(original
        .replace(r#""r":{"source""#, r#""unknown":{"source""#)
        .as_bytes())
    .is_err());
    assert!(run(original
        .replace(r#""source":"ref""#, r#""source":"""#)
        .as_bytes())
    .is_err());
}

#[test]
fn unknown_engine_is_not_an_empty_report() {
    let empty = Value::Obj(vec![]);
    assert!(report_payload("unknown", &empty, &empty).is_err());
}

#[test]
fn invalid_selections_do_not_replace_cache_slots() {
    let original = single("{}");
    let mut cache = Cache::default();
    let answer = cache.run(original.as_bytes()).unwrap();
    let before = cache.slots.clone();
    for (replacement, expected) in [
        (r#""unknown":{}"#, "err.flow.report.unknown"),
        (r#""blank":{"typo":1}"#, "err.flow.report.setting"),
        (
            r#""blank":{"statistic":"mean"},"coverage":{"typo":1}"#,
            "err.flow.report.setting",
        ),
    ] {
        let req = original.replace(r#""blank":{}"#, replacement);
        let err = cache.run(req.as_bytes()).unwrap_err();
        assert_eq!(err.key, expected);
        assert_eq!(cache.slots, before);
        assert_eq!(cache.run(original.as_bytes()).unwrap(), answer);
    }
}

#[test]
fn every_report_rejects_a_typo_even_for_direct_payload_calls() {
    let empty = parse(b"{}").unwrap();
    let options = parse(br#"{"typo":true}"#).unwrap();
    for &(id, _) in REPORTS {
        let err = report_payload(id, &empty, &options).unwrap_err();
        assert_eq!(err.key, "err.flow.report.setting");
        assert!(err.params.contains(&("report", id.into())));
        assert!(err.params.contains(&("setting", "typo".into())));
        assert!(err
            .params
            .iter()
            .any(|(k, v)| *k == "valid" && !v.is_empty()));
    }
    assert_eq!(
        report_payload("unknown", &empty, &empty).unwrap_err().key,
        "err.flow.report.unknown"
    );
}

#[test]
fn duplicate_names_are_reported_before_uid_join() {
    let good = request(
        vec![sample("one", "sample", 1), sample("two", "sample", 2)],
        &[("detected", "1"), ("detected", "2")],
        r#"{"blank":{}}"#,
        "{}",
    );
    let (before, after) = good.split_once("\"attrib\":").unwrap();
    for req in [
        format!("{}\"attrib\":{after}", before.replace("\"two\"", "\"one\"")),
        format!("{before}\"attrib\":{}", after.replace("\"two\"", "\"one\"")),
    ] {
        let err = run(req.as_bytes()).unwrap_err();
        assert_eq!(err.key, "err.flow.report.duplicateFile");
        assert_eq!(err.params, [("file", "one".into())]);
    }
}

/// Two instruments of one run: the same aliquot, one table each.
fn two_tables(settings: &str, unit: &str, value: &str, matrix: &str) -> String {
    let table = |file: &str, method: &str, unit: &str, value: &str, matrix: &str, reports: &str| {
        let mut s = sample(file, "sample", 1);
        s.matrix = matrix.into();
        let limits = if unit == "ug/L" {
            r#""lod":0.001,"loq":0.002,"cal_min":0.002,"cal_max":0.02"#
        } else {
            r#""lod":1,"loq":2,"cal_min":2,"cal_max":20"#
        };
        let q = format!(
            r#"{{"r":{{"{}":{{"method_version":"{method}","validity":"valid","kind":"calibrated","approved":true,"limit_source":"lab","dilution":1,{limits},"value":{value},"unit":"{unit}","censor":"none"}}}}}}"#,
            input::file_uid(&s)
        );
        request(vec![s], &[("detected", "1")], reports, &q)
            .replace(r#""level":null"#, r#""level":"L1""#)
    };
    let uid = |file: &str, matrix: &str| {
        let mut s = sample(file, "sample", 1);
        s.matrix = matrix.into();
        input::file_uid(&s)
    };
    let reports = format!(
        r#"{{"coverage":{{}},"agreement":{{"sources":{{"methods":"m"}},{settings}"targets":{{"analyte":{{"unit":"ng/L","rows":{{"a":"r","b":"r"}}}}}},"file_methods":{{"{}":"a","{}":"b"}}}}}}"#,
        uid("low", "water"),
        uid("high", matrix)
    );
    let mut main = table("low", "a", "ng/L", "9", "water", &reports);
    let other = table("high", "b", unit, value, matrix, "{}");
    main.pop();
    format!(r#"{main},"tables":{{"HRMS":{other}}}}}"#)
}

fn agreement(req: &str) -> Value {
    let v = parse(
        with_payloads(&run(req.as_bytes()).unwrap())
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let nodes = array(&v, "nodes").unwrap();
    nodes
        .iter()
        .find(|n| key(n, "id").ok() == Some("agreement"))
        .unwrap()
        .clone()
}

#[test]
fn agreement_joins_the_tables_of_two_instruments() {
    let strata = |node: &Value| {
        let a = field(field(field(node, "payload")?, "targets")?, "analyte")?;
        Ok::<_, Error>(array(a, "strata")?.to_vec())
    };
    let ab = r#""first":"a","second":"b","tables":{"b":"HRMS"},"#;
    let ba = r#""first":"b","second":"a","tables":{"b":"HRMS"},"#;
    // the units differ, and the order of the methods sets the sign
    for (settings, bias) in [(ab, 4.), (ba, -4.)] {
        let s = strata(&agreement(&two_tables(settings, "ug/L", "0.005", "water"))).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].get("bias"), Some(&Value::Num(bias)));
    }
    // another matrix is another stratum: no pair
    let s = strata(&agreement(&two_tables(ab, "ng/L", "5", "soil"))).unwrap();
    assert_eq!(s.len(), 2);
    assert!(s.iter().all(|s| s.get("bias") == Some(&Value::Null)));
    // without the name of the table the second method has no injection
    let alone = r#""first":"a","second":"b","#;
    let s = strata(&agreement(&two_tables(alone, "ng/L", "5", "water"))).unwrap();
    assert_eq!(s[0].get("quantitative_n"), Some(&Value::Num(0.)));
    for wrong in [r#"{"c":"HRMS"}"#, r#"{"b":"absent"}"#, "3"] {
        let node = agreement(&two_tables(
            &ab.replace(r#"{"b":"HRMS"}"#, wrong),
            "ng/L",
            "5",
            "water",
        ));
        assert_eq!(key(&node, "status").unwrap(), "failed");
    }
}

#[test]
fn a_second_table_changes_only_the_report_that_reads_it() {
    let ab = r#""first":"a","second":"b","tables":{"b":"HRMS"},"#;
    let hash = |v: &Value, id: &str| {
        let nodes = array(v, "nodes").unwrap();
        let n = nodes
            .iter()
            .find(|n| key(n, "id").ok() == Some(id))
            .unwrap();
        key(n, "cache_key").unwrap().to_owned()
    };
    let one = result(&two_tables(ab, "ng/L", "5", "water"));
    let two = result(&two_tables(ab, "ng/L", "6", "water"));
    assert_eq!(hash(&one, "coverage"), hash(&two, "coverage"));
    assert_ne!(hash(&one, "agreement"), hash(&two, "agreement"));
    // the aliquot column is missing from the second table only
    let lost = two_tables(ab, "ng/L", "5", "water");
    let at = lost.rfind(r#""columns":{"aliquot":"vial"}"#).unwrap();
    let lost = format!("{}{}", &lost[..at], lost[at..].replacen("vial", "none", 1));
    assert_eq!(status(&result(&lost), "agreement"), "partial");
    assert_eq!(status(&one, "agreement"), "ready");
    assert!(run(lost.replace(r#""HRMS""#, r#"" ""#).as_bytes()).is_err());
}
