//! `flow steps --compact` leaves out what is the default (`version` 1, a port's `type` equal to its name or `report` when the name is no type, `params` and `algorithms` when empty,
//! `executable_native` when true): putting those keys back gives the same facts as the full listing (`flow steps --json`), step by step.

use crate::execute;
use mzlab_core::step::DataType;
use serde_json::Value;

fn json(args: &[&str]) -> Value {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    serde_json::from_slice(&o.stdout).expect("JSON on stdout")
}

#[test]
fn the_omitted_keys_restore_to_the_full_listing() {
    let (compact, full) = (
        json(&["flow", "steps", "--compact"]),
        json(&["flow", "steps", "--json"]),
    );
    let (c, f) = (
        compact["steps"].as_array().unwrap(),
        full.as_array().unwrap(),
    );
    assert_eq!(c.len(), f.len());
    let (mut empty, mut page_only, mut same) = (0, 0, 0);
    for (c, f) in c.iter().zip(f) {
        let id = f["id"].as_str().unwrap();
        assert_eq!(c["id"], f["id"], "{id}");
        assert_eq!(
            c.get("version").unwrap_or(&Value::from(1)),
            &f["version"],
            "{id} version"
        );
        assert_ne!(
            c.get("version"),
            Some(&Value::from(1)),
            "{id}: version 1 is left out"
        );
        assert_eq!(c["title"], f["title"], "{id} title");
        for k in ["in", "out"] {
            ports(&c[k], &f[k], &mut same, &format!("{id} {k}"));
        }
        params(c, f, id);
        let algs = c.get("algorithms").cloned().unwrap_or(Value::Array(vec![]));
        // the full descriptor leaves an empty list out too
        let want: Vec<Value> = f.get("algorithms").map_or(vec![], |a| {
            a.as_array()
                .unwrap()
                .iter()
                .map(|a| a["id"].clone())
                .collect()
        });
        assert_eq!(algs, Value::Array(want.clone()), "{id} algorithms");
        // an empty list is never written, so a present key always has an item
        assert!(
            c.get("algorithms")
                .is_none_or(|a| !a.as_array().unwrap().is_empty()),
            "{id}"
        );
        empty += usize::from(want.is_empty());
        let native = c
            .get("executable_native")
            .is_none_or(|v| v.as_bool().unwrap());
        assert_eq!(
            native,
            f["executable_native"].as_bool().unwrap(),
            "{id} executable_native"
        );
        assert!(
            c.get("executable_native")
                .is_none_or(|v| *v == Value::Bool(false)),
            "{id}: a true value is left out"
        );
        page_only += usize::from(!native);
    }
    // the rule is exercised on both sides: steps without algorithms exist, and so do steps only the page runs
    assert!(
        empty > 0 && page_only > 0 && same > 0,
        "empty={empty} page_only={page_only} same={same}"
    );
}

/// The ports of one side: the full descriptor keys them by name; same flags and types, a missing `type` being the port's name, or `report` when no type has that name; `same` counts the
/// types left out.
fn ports(c: &Value, f: &Value, same: &mut usize, at: &str) {
    let (c, f) = (c.as_array().unwrap(), f.as_object().unwrap());
    assert_eq!(c.len(), f.len(), "{at}");
    for p in c {
        let name = p["name"].as_str().unwrap();
        let q = &f[name];
        let default = DataType::from_name(name).map_or("report", DataType::name);
        assert_eq!(
            p.get("type").and_then(Value::as_str).unwrap_or(default),
            q["type"],
            "{at} {name} type"
        );
        assert_ne!(
            p.get("type"),
            Some(&Value::from(default)),
            "{at} {name}: the default type is left out"
        );
        *same += usize::from(p.get("type").is_none());
        for k in ["many", "optional"] {
            let full = q.get(k).and_then(Value::as_bool).unwrap_or(false);
            assert_eq!(p.get(k).is_some(), full, "{at} {name} {k}");
        }
    }
}

/// The parameter names of one step: `params` is left out when empty, and the full descriptor's parameters are the properties of its JSON schema.
fn params(c: &Value, f: &Value, id: &str) {
    // key order aside
    let mut want: Vec<&str> = f["params"]["properties"]
        .as_object()
        .map_or(vec![], |o| o.keys().map(String::as_str).collect());
    let mut got: Vec<&str> = c.get("params").map_or(vec![], |a| {
        a.as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect()
    });
    want.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, want, "{id} params");
    assert!(
        c.get("params")
            .is_none_or(|a| !a.as_array().unwrap().is_empty()),
        "{id}: an empty params is left out"
    );
}

/// The two big catalog answers keep their bytes and point to their compact form on the standard error; the compact forms stay small and quiet.
#[test]
fn the_big_answers_point_to_their_compact_form() {
    let run = |a: &[&str]| execute(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    for (full, small, cap) in [
        (
            &["flow", "steps", "--json"][..],
            &["flow", "steps", "--compact"][..],
            // 21_900 since the step `tp.fragscan` (21_600 before, `table.covariate`), like the cap in catalog_tests: a target rises only for a new function
            21_900,
        ),
        (&["llm", "tools"], &["llm", "tools", "--compact"], 5_000),
    ] {
        let (f, c) = (run(full), run(small));
        assert_eq!((f.code, c.code), (0, 0), "{full:?}");
        assert!(
            f.stdout.len() > 100_000,
            "{full:?} is {} bytes",
            f.stdout.len()
        );
        assert!(
            c.stdout.len() < cap,
            "{small:?} is {} bytes",
            c.stdout.len()
        );
        assert!(
            f.stderr.contains(&format!("{} bytes", f.stdout.len()))
                && f.stderr.contains("--compact gives"),
            "{full:?}: {}",
            f.stderr
        );
        assert_eq!(c.stderr, "", "{small:?}");
    }
    // one step is not a big answer
    assert_eq!(
        run(&["flow", "steps", "--json", "--id", "chrom.transitions"]).stderr,
        ""
    );
}
