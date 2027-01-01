//! The input schema of a tool: typed flags from the catalog (an enum, a repeated flag, a required argument) and a `tools/list` that stays small.

use mzlab_core::json::Value;

fn tool(name: &str) -> Value {
    super::tools::list()
        .arr()
        .iter()
        .find(|t| t.get("name").and_then(Value::str) == Some(name))
        .unwrap_or_else(|| panic!("no tool {name}"))
        .get("inputSchema")
        .unwrap()
        .clone()
}

fn flag(schema: &Value, name: &str) -> Value {
    schema
        .get("properties")
        .and_then(|p| p.get("flags"))
        .and_then(|f| f.get("properties"))
        .and_then(|p| p.get(name))
        .unwrap_or_else(|| panic!("no flag {name}"))
        .clone()
}

#[test]
fn flags_are_typed_with_their_enum_repeat_and_required_argument() {
    // a flag with an enum
    let f = flag(&tool("features"), "centroid");
    assert_eq!(f.get("type").and_then(Value::str), Some("string"));
    let values: Vec<&str> = f
        .get("enum")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert_eq!(values, ["auto", "on", "off"]);
    // a repeated flag is a list of strings, a switch is a boolean
    let c = tool("flow_check");
    let set = flag(&c, "set");
    assert_eq!(set.get("type").and_then(Value::str), Some("array"));
    assert_eq!(
        set.get("items")
            .and_then(|i| i.get("type"))
            .and_then(Value::str),
        Some("string")
    );
    assert_eq!(
        flag(&tool("features"), "dry-run")
            .get("type")
            .and_then(Value::str),
        Some("boolean")
    );
    // a required argument: `ion_mz` takes TEXT, and `--adduct` is a flag of its own, not an argument
    let m = tool("ion_mz");
    let req: Vec<&str> = m
        .get("required")
        .unwrap()
        .arr()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert_eq!(req, ["args"]);
    let args = m.get("properties").and_then(|p| p.get("args")).unwrap();
    assert_eq!(args.get("minItems").and_then(Value::f64), Some(1.0));
    assert!(args
        .get("description")
        .and_then(Value::str)
        .unwrap()
        .contains("TEXT"));
    assert_eq!(
        flag(&m, "adduct").get("type").and_then(Value::str),
        Some("string")
    );
}

/// `mcp.md` promises a `tools/list` under 100 KB: one typed schema per tool must not push it over.
#[test]
fn the_tool_list_stays_under_100_kb() {
    let n = super::rpc::list_tools_text().len();
    assert!(n < 100_000, "{n} bytes");
}

/// A flag whose note is left out of the tools is explained in the instructions that the server gives at the start.
#[test]
fn the_notes_said_once_are_in_the_instructions() {
    for (name, _) in super::schema::SAID_ONCE {
        assert!(super::rpc::INSTRUCTIONS.contains(&format!("`{name}` ")));
    }
}

/// What is the same in every tool is said once, in the instructions of the server: the usage line starts after the words of the command, and an empty
/// `required` is left out.
#[test]
fn a_tool_does_not_repeat_its_name_or_an_empty_list() {
    let list = super::tools::list();
    for t in list.arr() {
        let of = |k: &str| t.get(k).and_then(Value::str).unwrap();
        let words = format!("mzlab-cli {}", of("name").replace('_', " "));
        assert!(!of("description").contains(&words), "{words}");
        let schema = t.get("inputSchema").unwrap();
        assert!(schema.get("required").is_none_or(|r| !r.arr().is_empty()));
        let flags = schema.get("properties").and_then(|p| p.get("flags"));
        let Some(Value::Obj(flags)) = flags.and_then(|f| f.get("properties")) else {
            continue;
        };
        for (name, f) in flags {
            let note = f.get("description").and_then(Value::str);
            assert_ne!(note, Some(name.as_str()), "{words}");
            let once = super::schema::SAID_ONCE;
            assert!(!once.iter().any(|(n, t)| n == name && note == Some(t)));
        }
    }
    let text = |n: &str| {
        let t = list
            .arr()
            .iter()
            .find(|t| t.get("name").and_then(Value::str) == Some(n));
        t.and_then(|t| t.get("description"))
            .and_then(Value::str)
            .unwrap()
    };
    // `--adduct` has a note in the schema; a required flag and a group stay in the line
    assert!(text("ion_mz").ends_with(" Usage: TEXT"));
    assert!(text("file_mzml").ends_with(" Usage: INPUT... --out DIR [...]"));
    assert!(!text("ion_elements").contains("Usage"));
}

/// `--share summary` promises an answer under 32 KB: every tool called with no arguments (most answer with their usage error, a few with a
/// big catalog) stays under it, and a cut says so and says how to get the rest.
#[test]
fn a_summary_answer_stays_under_the_cap_and_says_when_it_was_cut() {
    use super::share::SUMMARY_CAP;
    use super::tests::{call, server, text_of};
    use super::Share;
    let mut s = server("summarycap", Share::Summary);
    let names: Vec<String> = super::tools::tool_entries()
        .map(super::tools::tool_name)
        .collect();
    let mut cut = 0;
    for n in &names {
        let t = text_of(&call(&mut s, n, "{}"));
        assert!(t.len() <= SUMMARY_CAP, "{n}: {} bytes", t.len());
        cut += usize::from(t.contains("\"truncated\""));
    }
    assert!(
        cut >= 1,
        "no tool answered with a cut: the sweep proves nothing"
    );
    // the catalog of the steps: ten rows of about 4 KB each did not fit; now fewer rows are kept and the digest says how many
    let t = text_of(&call(&mut s, "flow_steps", "{}"));
    let d = mzlab_core::json::parse(t.as_bytes()).unwrap();
    assert_eq!(
        d.get("digest").and_then(Value::bool),
        Some(true),
        "{}",
        &t[..200.min(t.len())]
    );
    let cutnote = d.get("truncated").expect("a truncated note");
    assert!(cutnote.get("head_rows").and_then(Value::f64).unwrap() < 10.0);
    assert!(cutnote
        .get("more")
        .and_then(Value::str)
        .unwrap()
        .contains("--share tables"));
    // a small document is not cut and carries no note
    assert!(!text_of(&call(&mut s, "ion_mz", "{}")).contains("truncated"));
}

/// `spectrum match --spectrum FILE` takes no argument, so the schema must not ask for one.
#[test]
fn a_command_with_a_form_without_arguments_does_not_require_them() {
    let m = tool("spectrum_match");
    let args = m.get("properties").and_then(|p| p.get("args")).unwrap();
    assert!(args.get("minItems").is_none());
    let required = m.get("required").map_or(&[][..], Value::arr);
    assert!(!required.iter().any(|r| r.str() == Some("args")));
}

/// A client sees only what the schema lists: every flag that the command's own help writes in its usage is there, with its type.
#[test]
fn a_tool_lists_every_flag_of_its_command() {
    let list = super::tools::list();
    for (e, t) in super::tools::tool_entries().zip(list.arr()) {
        let u = crate::catalog::usage_of(e);
        let all = crate::catalog::full::flags(e, &u);
        if all.is_empty() {
            continue;
        }
        let schema = t.get("inputSchema").unwrap();
        for f in all {
            let one = flag(schema, f.name.trim_start_matches('-'));
            assert!(one.get("type").is_some(), "{} {}", e.name, f.name);
        }
    }
    // the options of the Flow button that the table line has no room for
    let batch = tool("flow_batch");
    for name in ["preset", "tp", "tp-adduct", "workers", "max-runtime"] {
        assert_eq!(
            flag(&batch, name).get("type").and_then(Value::str),
            Some("string"),
            "{name}"
        );
    }
    assert_eq!(
        flag(&batch, "dry-run").get("type").and_then(Value::str),
        Some("boolean")
    );
}

#[test]
fn msn_graph_grouping_flags_match_the_command() {
    let graph = tool("msn_graph");
    for (name, kind) in [("precursor-tol", "string"), ("merge-energies", "boolean")] {
        assert_eq!(
            flag(&graph, name).get("type").and_then(Value::str),
            Some(kind)
        );
    }
}

/// Leaving a flag out of the usage line never leaves it out of the tool: the schema has it, with a type that says enough or a note.
#[test]
fn a_flag_left_out_of_the_usage_line_is_explained_by_the_schema() {
    let mut left_out = 0;
    for e in super::tools::tool_entries() {
        let u = crate::catalog::usage_of(e);
        let input = super::schema::input_schema(e);
        let short = super::schema::short_usage(&u.synopsis, &input);
        let words = |s: &str| -> Vec<String> {
            s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .filter(|w| w.starts_with("--") && w.len() > 2)
                .map(str::to_string)
                .collect()
        };
        let kept = words(&short);
        for w in words(&u.synopsis).iter().filter(|w| !kept.contains(w)) {
            left_out += 1;
            let name = w.trim_start_matches('-');
            let f = flag(&input, name);
            let one = f.get("items").unwrap_or(&f);
            let bare = one.get("type").and_then(Value::str) == Some("string")
                && one.get("enum").is_none()
                && f.get("description").is_none();
            let once = super::schema::SAID_ONCE.iter().any(|(n, _)| *n == name);
            assert!(!bare || once, "{}: {w}", e.name);
        }
    }
    assert!(left_out > 100, "{left_out}");
}

/// `msn lib add` takes the options of `msn graph` that shape its entry: an agent has to see them to use them.
#[test]
fn msn_lib_add_lists_the_graph_options_of_its_entry() {
    let add = tool("msn_lib_add");
    for name in [
        "activation",
        "smiles",
        "molfile",
        "precursor-tol",
        "merge-energies",
    ] {
        flag(&add, name);
    }
}
