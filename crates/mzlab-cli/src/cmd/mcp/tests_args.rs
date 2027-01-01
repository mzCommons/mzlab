//! What a client that knows only `tools/list` sends and what it must get back: a wrong shape is an error that says the right one, mzLab's own
//! texts come whole, a failure is always one `error/1`, and a value that a command reads as a file stays inside the root.

use mzlab_core::json::{parse, Value};

use super::tests::{call, exit_of, server, text_of};
use super::{Server, Share};

fn error_of(s: &mut Server, tool: &str, args: &str) -> Value {
    let r = call(s, tool, args);
    assert_eq!(
        r.get("isError").unwrap().bool(),
        Some(true),
        "{tool} {args}"
    );
    let e = parse(text_of(&r).as_bytes()).unwrap_or_else(|_| panic!("{tool}: {}", text_of(&r)));
    assert_eq!(e.get("schema").unwrap().str(), Some("error/1"));
    e
}

fn key(e: &Value) -> &str {
    e.get("error_key").unwrap().str().unwrap()
}

#[test]
fn a_call_of_the_wrong_shape_says_the_right_one() {
    let mut s = server("args_shape", Share::Summary);
    for (tool, args, says) in [
        (
            "trace_xic",
            r#"{"args":["x.mzML"],"rt":"2,3"}"#,
            "unknown key rt",
        ),
        ("trace_xic", r#"{"args":"x.mzML"}"#, "args is a list"),
        (
            "trace_xic",
            r#"{"args":["x.mzML"],"flags":["--mz","200"]}"#,
            "flags is an object",
        ),
        (
            "trace_xic",
            r#"{"args":["x.mzML"],"flags":{"mz":true}}"#,
            "--mz needs a value",
        ),
        (
            "trace_xic",
            r#"{"args":["x.mzML"],"flags":{"ions":"yes"}}"#,
            "--ions is a switch",
        ),
        (
            "trace_xic",
            r#"{"args":["x.mzML"],"flags":{"mz":["200","300"]}}"#,
            "--mz is given twice",
        ),
        (
            "trace_xic",
            r#"{"args":["x.mzML"],"flags":{"out=/x":true}}"#,
            "not the name of a flag",
        ),
        (
            "plan_review",
            r#"{"name":"p","input":["data"]}"#,
            "unknown key input",
        ),
        ("plan_review", r#"{"name":"p","inputs":"data"}"#, "unknown"),
    ] {
        if tool == "plan_review" && args.contains("inputs") {
            let plan = r#"{"name":"p","plan":{"schema":"mzflow/2","steps":[]}}"#;
            call(&mut s, "plan_propose", plan);
            let e = error_of(&mut s, tool, args);
            let m = e.get("message").unwrap().str().unwrap();
            assert!(m.contains("inputs is a list"), "{m}");
            continue;
        }
        let e = error_of(&mut s, tool, args);
        let m = e.get("message").unwrap().str().unwrap();
        assert!(m.contains(says), "{tool} {args}: {m}");
    }
}

#[test]
fn a_command_without_a_json_form_fails_with_error_1_at_every_level() {
    for share in [Share::None, Share::Summary] {
        let mut s = server("args_error", share);
        let e = error_of(&mut s, "raw_mdf", r#"{"args":["no.raw"]}"#);
        assert!(key(&e).starts_with("err"), "{}", key(&e));
    }
}

#[test]
fn the_texts_that_teach_the_tools_come_whole_at_every_level() {
    for share in [Share::None, Share::Summary] {
        let mut s = server("args_own", share);
        for (tool, args, holds) in [
            ("schema", r#"{"args":["error/1"]}"#, "\"$schema\""),
            ("commands", r#"{"args":["trace","xic"]}"#, "\"synopsis\""),
            (
                "flow_steps",
                r#"{"flags":{"compact":true}}"#,
                "features.detect",
            ),
            ("flow_recipe", r#"{"args":["tp-study"]}"#, "\"steps\""),
            (
                "flow_defaults",
                r#"{"args":["features.detect"]}"#,
                "\"params\"",
            ),
            ("trace_xic", r#"{"flags":{"help":true}}"#, "usage:"),
        ] {
            let t = text_of(&call(&mut s, tool, args));
            assert!(
                t.contains(holds) && !t.contains("\"digest\""),
                "{share:?} {tool}: {t}"
            );
        }
        // a text over the cap is a digest that says how to ask for a part
        let t = text_of(&call(&mut s, "flow_steps", "{}"));
        assert!(parse(t.as_bytes()).unwrap().get("part").is_some(), "{t}");
    }
}

#[test]
fn a_name_or_a_structure_is_not_turned_into_a_path() {
    let mut s = server("args_names", Share::Tables);
    let r = call(&mut s, "mol_biot", r#"{"args":["CCO"]}"#);
    assert_eq!(
        r.get("isError").unwrap().bool(),
        Some(false),
        "{}",
        text_of(&r)
    );
    // the bond marks of a SMILES are no folders
    for smiles in ["F/C=C/F", "/C=C/C", "C/C(F)=C(/C)Cl", "C[C@@H](N)C(=O)O"] {
        let args = format!(r#"{{"args":["{smiles}"],"flags":{{"sub":"C"}}}}"#);
        let t = text_of(&call(&mut s, "mol_search", &args));
        assert!(!t.contains("err.mcp.path"), "{smiles}: {t}");
    }
    // the flags are written last: the query is still the one of `sub`
    let t = text_of(&call(
        &mut s,
        "mol_search",
        r#"{"args":["CCO"],"flags":{"sub":"CO"}}"#,
    ));
    assert!(t.contains(r#""hits":[{"i":0"#), "{t}");
}

/// A value the usage line does not call a path but a command reads as one: out of the root in any of its forms it is refused before the command.
#[test]
fn a_value_that_names_a_file_out_of_the_root_is_refused() {
    let out = std::env::temp_dir().join(format!("mzlab_mcp_out_{}.json", std::process::id()));
    std::fs::write(&out, "{}").unwrap();
    let o = out.to_str().unwrap().replace('\\', "\\\\");
    let mut s = server("args_out", Share::Summary);
    for v in [
        o.clone(),
        format!("edit=@{o}"),
        format!("a.json,{o}"),
        "x=../y".into(),
        "@../y".into(),
    ] {
        let args = format!(r#"{{"args":["CCO"],"flags":{{"set":["{v}"]}}}}"#);
        assert_eq!(
            key(&error_of(&mut s, "mol_draw", &args)),
            "err.mcp.path.outside",
            "{v}"
        );
    }
    for (tool, args) in [
        ("mol_draw", format!(r#"{{"args":["{o}"]}}"#)),
        ("mol_draw", r#"{"args":["mcp-log.jsonl"]}"#.into()),
        (
            "campaign_decide",
            format!(r#"{{"args":["{o}"],"flags":{{"decision":"{{}}"}}}}"#),
        ),
    ] {
        assert_eq!(
            key(&error_of(&mut s, tool, &args)),
            "err.mcp.path.outside",
            "{tool} {args}"
        );
    }
    std::fs::remove_file(&out).ok();
}

#[test]
fn the_catalog_names_every_command_also_when_it_outgrows_the_cap() {
    use super::share::{own, SUMMARY_CAP};
    let rows = |t: &str| {
        let d = parse(t.as_bytes()).unwrap();
        assert!(d.get("digest").is_none(), "a digest: {}", &t[..200]);
        match d.get("commands") {
            Some(Value::Arr(a)) => a.len(),
            _ => panic!("no commands"),
        }
    };
    for share in [Share::None, Share::Summary] {
        let mut s = server("args_catalog", share);
        let now = text_of(&call(&mut s, "commands", "{}"));
        let n = rows(&now);
        assert!(
            now.len() <= SUMMARY_CAP && n > 100,
            "{} bytes, {n} commands",
            now.len()
        );
    }
    // the real catalog sits near the cap, so both sides are built here: a part of it that is smaller, and each of the two made larger than the cap
    let whole = crate::execute(&["commands".to_string(), "--json".to_string()]).stdout;
    let mut part: serde_json::Value = serde_json::from_slice(&whole).unwrap();
    part["commands"].as_array_mut().unwrap().truncate(50);
    let (whole, part) = (String::from_utf8(whole).unwrap(), part.to_string());
    assert!(part.len() < SUMMARY_CAP);
    let json = |x: &str| match serde_json::from_str(x).unwrap() {
        serde_json::Value::Object(m) => m,
        v => panic!("not an object: {v}"),
    };
    for share in [Share::None, Share::Summary] {
        assert_eq!(own(share, part.as_bytes()), part, "under the cap: as it is");
        for catalog in [whole.trim_end(), &part] {
            let head = format!("{},\"padding\":\"", &catalog[..catalog.len() - 1]);
            let fill = (SUMMARY_CAP + 1).saturating_sub(head.len() + 2);
            let longer = format!("{head}{}\"}}", "x".repeat(fill));
            assert!(longer.len() > SUMMARY_CAP);
            let t = own(share, longer.as_bytes());
            assert_eq!(rows(&t), rows(catalog));
            assert!(t.len() <= SUMMARY_CAP, "{} bytes", t.len());
            assert!(t.contains("flag_help is left out"));
            // only the help of the flags is gone, and `part` says how to get it
            let (mut want, mut got) = (json(&longer), json(&t));
            assert!(want.remove("flag_help").is_some() && got.remove("part").is_some());
            assert_eq!(got, want);
        }
    }
}

/// `-` is the negative polarity, not the standard input.
#[test]
fn the_negative_polarity_is_a_value() {
    let mut s = server("args_polarity", Share::Summary);
    std::fs::write(s.root.join("a.mzML"), crate::tests::mzml(10.0)).unwrap();
    let args = r#"{"args":["a.mzML"],"flags":{"mz":"241.3","da":"0.4","polarity":"-"}}"#;
    let r = call(&mut s, "trace_xic", args);
    assert_eq!(exit_of(&r), 0.0, "{}", text_of(&r));
}

/// `lock-mass` and `function` are in no schema (`tools/list` has a size limit): the instructions name them, and a call passes them to the command.
#[test]
fn the_global_reading_flags_are_told_and_reach_the_command() {
    for flag in ["`lock-mass`", "`function`"] {
        assert!(super::rpc::INSTRUCTIONS.contains(flag), "{flag}");
    }
    let mut s = server("args_global", Share::Summary);
    let args = r#"{"args":["no.mzML"],"flags":{"lock-mass":"maybe"}}"#;
    let e = error_of(&mut s, "file_items", args);
    let m = e.get("message").unwrap().str().unwrap();
    assert!(m.contains("--lock-mass needs on or off"), "{m}");
}
