//! The input schema of a generated tool, read from the same catalog data as `commands --json` (type, enum, repeat, required of every flag and
//! argument), never written by hand: `args` is the list of positional strings, `flags` has one typed property per flag. A tool with a required
//! flag or argument says so, so a client sees `ion_mz --adduct A` before it calls. The flags that only the command's own `--help` names follow with their
//! type alone except for required duration units, so that `tools/list` stays under its cap.

use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, Obj};

use crate::catalog::full::{self, form_usages};
use crate::catalog::{help_of, usage_of, Flag, Usage};
use crate::cmd::Entry;

/// The JSON schema of the value of one flag, with `note` as its description.
fn flag_value(f: &Flag, note: &str) -> Value {
    let base = |t: &str| Obj::new().put("type", text(t));
    let one = match f.kind {
        "bool" => base("boolean"),
        "number" => base("number"),
        "int" => base("integer"),
        "enum" => base("string").put(
            "enum",
            Value::Arr(f.values.iter().map(|v| text(v)).collect()),
        ),
        // A positive number (including fractional seconds) with a required duration suffix.
        _ if f.duration_help.is_some() => {
            let pattern =
                r"^[+]?(?:0*[1-9][0-9]*(?:\.[0-9]*)?|0*\.0*[1-9][0-9]*)(?:[eE][+-]?[0-9]+)?[smh]$";
            base("string").put("pattern", text(pattern))
        }
        _ => base("string"),
    };
    let note = f.duration_help.unwrap_or(note);
    if f.repeat {
        let o = Obj::new()
            .put("type", text("array"))
            .put("items", one.done());
        described(o, note)
    } else {
        described(one, note)
    }
}

fn described(o: Obj, note: &str) -> Value {
    if note.is_empty() {
        o.done()
    } else {
        o.put("description", text(note)).done()
    }
}

/// The flags that mean the same in most tools, with their whole note: `rpc::INSTRUCTIONS` says it once for all. The same flag with another note keeps it.
pub(crate) const SAID_ONCE: [(&str, &str); 4] = [
    ("out", "output [path]"),
    ("json", "JSON on stdout"),
    ("dry-run", "check only"),
    ("sample", "ids: 1,3 or 2-4"),
];

/// `flags`: an object with one typed property per flag of the command, named without the dashes.
fn flags_schema(e: &Entry) -> Option<(Value, bool)> {
    let u = usage_of(e);
    let all = full::flags(e, &u);
    if all.is_empty() {
        return None;
    }
    let (mut props, mut required) = (Obj::new(), Vec::new());
    for (i, f) in all.iter().enumerate() {
        let name = f.name.trim_start_matches('-');
        if i >= u.flags.len() {
            props = props.put(name, flag_value(f, ""));
            continue;
        }
        let mut note = f
            .help
            .clone()
            .unwrap_or_else(|| help_of(&f.name).to_string());
        match (f.kind, f.unit) {
            ("set", _) if !note.contains("NAME=VALUE") => note += " (NAME=VALUE)",
            (_, Some(unit)) => note += &format!(" ({unit})"),
            _ => {}
        }
        if let Some(d) = &f.default {
            note += &format!(" [default {d}]");
        }
        if f.kind == "path" {
            note += " [path]";
        }
        // a note that is only the name says nothing more than the key, and one of `SAID_ONCE` is in the instructions
        let note = Some(note.trim())
            .filter(|n| *n != name && !SAID_ONCE.contains(&(name, *n)))
            .unwrap_or_default();
        props = props.put(name, flag_value(f, note));
        if f.required {
            required.push(name.to_string());
        }
    }
    let mut o = Obj::new()
        .put("type", text("object"))
        .put("properties", props.done());
    if !required.is_empty() {
        o = o.put(
            "required",
            Value::Arr(required.iter().map(|r| text(r)).collect()),
        );
    }
    Some((o.done(), !required.is_empty()))
}

/// How many arguments every call needs: a command with more than one usage form (`spectrum match --spectrum FILE` takes no argument) needs those of the
/// form with fewest.
fn least_args(e: &Entry, table: &Usage) -> usize {
    let count = |u: &Usage| u.args.iter().filter(|a| a.required && !a.repeat).count();
    form_usages(e)
        .iter()
        .map(count)
        .fold(count(table), usize::min)
}

/// The `inputSchema` of the generated tool of `e`.
pub(crate) fn input_schema(e: &Entry) -> Value {
    let u = usage_of(e);
    let names: Vec<String> = u
        .args
        .iter()
        .map(|a| {
            format!(
                "{}{}{}",
                a.name,
                if a.required { "" } else { "?" },
                if a.repeat { "..." } else { "" }
            )
        })
        .collect();
    let min = least_args(e, &u);
    let mut args = Obj::new()
        .put("type", text("array"))
        .put("items", Obj::new().put("type", text("string")).done())
        .put(
            "description",
            text(&match names.join(" ") {
                none if none.is_empty() => "none".to_string(),
                names => names,
            }),
        );
    if min > 0 {
        args = args.put("minItems", Value::Num(min as f64));
    }
    let mut props = Obj::new().put("args", args.done());
    let mut required: Vec<&str> = if min > 0 { vec!["args"] } else { vec![] };
    if let Some((flags, req)) = flags_schema(e) {
        props = props.put("flags", flags);
        if req {
            required.push("flags");
        }
    }
    super::tools::object(props, &required)
}
