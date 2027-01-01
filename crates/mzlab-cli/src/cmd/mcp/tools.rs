//! The tools: one per command of the table (named by its path, `flow_check`), generated, never listed by hand, minus `NOT_TOOLS`; the plan
//! flow and `read_output` are in `plan.rs`. A call builds the command line, keeps every path inside `--root` and runs `crate::execute`.

use std::path::Path;

use mzlab_core::error::Error;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, Obj};

use super::paths::{everyday, inside, looks_like_path, names_list, plain};
use super::{plan, share, Server};
use crate::catalog::{usage_of, Usage};
use crate::cmd::{entries, json_by_default, reads_json, Entry};

/// Commands that dump scan peaks. They are no tool unless the person who starts the server asks for them with `--peaks` (the consent of the
/// person, set at the command line and never by a call): the peaks then reach the assistant at the `--share` level of the server.
pub(crate) const PEAK_TOOLS: &[&str] = &["spectrum get", "spectrum ions", "raw ms2"];

/// Commands that are no generic tool. `mcp` itself; `serve` (it runs until Ctrl+C, so a call would never answer); `flow run` (a run goes through `plan_execute`, after a review); the network (`db normative`, `file fetch`);
/// the ones that dump scan peaks (raw spectra never leave); `completions` and `help-md` (nothing for a client); `sample roles` until the names file
/// has a file-kind rule (#5154: `--names FILE` would return the lines of any readable text file).
pub(crate) const NOT_TOOLS: &[&str] = &[
    "mcp",
    "serve",
    "flow run",
    "help-md",
    "completions bash",
    "completions zsh",
    "completions fish",
    "db normative build",
    "db normative pack",
    "db normative listings",
    "db normative import-official",
    "file fetch",
    "spectrum get",
    "spectrum export",
    "spectrum injections",
    "spectrum ions",
    "raw scan",
    "raw profile",
    "raw ms2",
    "dad spectrum",
    "sample preview",
    "sample roles",
];

/// Commands that print a text of mzLab itself and read no file of the user (`share::own`).
const OWN_DOCS: &[&str] = &[
    "commands",
    "schema",
    "flow steps",
    "flow defaults",
    "flow recipe",
    "llm tools",
];

/// What a call answers: the text, whether it is a failure and the exit code of the command (0 when it ran as it should).
pub(crate) struct Reply {
    pub text: String,
    pub is_error: bool,
    pub exit: u8,
    /// `review_id` of a plan review, for the result's metadata.
    pub review_id: Option<String>,
    /// The warnings, notes and hints the command wrote beside its answer, at the sharing level.
    pub notes: Option<String>,
}

impl Reply {
    pub(crate) fn ok(text: String) -> Reply {
        Reply {
            text,
            is_error: false,
            exit: 0,
            review_id: None,
            notes: None,
        }
    }

    /// A refusal of the server itself: one `error/1` with the exit code its key earns.
    pub(crate) fn refused(e: &Error, hint: &str) -> Reply {
        let code = crate::exit::code_of(e);
        Reply {
            text: crate::contract::error_line(code, e, hint, "mcp"),
            is_error: true,
            exit: code,
            review_id: None,
            notes: None,
        }
    }
}

#[cfg(test)]
pub(crate) fn tool_entries() -> impl Iterator<Item = &'static Entry> {
    tool_entries_with(false)
}

/// The tools of a server; `peaks` adds the commands of `PEAK_TOOLS`.
pub(crate) fn tool_entries_with(peaks: bool) -> impl Iterator<Item = &'static Entry> {
    entries()
        .filter(move |e| (peaks && PEAK_TOOLS.contains(&e.name)) || !NOT_TOOLS.contains(&e.name))
}

pub(crate) fn tool_name(e: &Entry) -> String {
    e.name.replace(' ', "_")
}

pub(crate) fn object_schema(props: Vec<(&str, Value)>, required: &[&str]) -> Value {
    let p = props.into_iter().fold(Obj::new(), |o, (k, v)| o.put(k, v));
    object(p, required)
}

/// The schema of an object; `required` only when something is (absent means the same as an empty list).
pub(crate) fn object(props: Obj, required: &[&str]) -> Value {
    let o = Obj::new()
        .put("type", text("object"))
        .put("properties", props.done());
    if required.is_empty() {
        return o.done();
    }
    let names = required.iter().map(|r| text(r)).collect();
    o.put("required", Value::Arr(names)).done()
}

pub(crate) fn typed(t: &str, d: &str) -> Value {
    Obj::new()
        .put("type", text(t))
        .put("description", text(d))
        .done()
}

pub(crate) fn string_list(d: &str) -> Value {
    Obj::new()
        .put("type", text("array"))
        .put("items", Obj::new().put("type", text("string")).done())
        .put("description", text(d))
        .done()
}

pub(crate) fn definition(name: &str, description: &str, input: Value) -> Value {
    Obj::new()
        .put("name", text(name))
        .put("description", text(description))
        .put("inputSchema", input)
        .done()
}

/// What a tool does and how it is called: the usage line without `mzlab-cli` and the words of the command, which are the name of the tool
/// (`rpc::INSTRUCTIONS` says so once for all), and without the optional flags that `input`, its schema, explains.
fn description(e: &Entry, input: &Value) -> String {
    let u = usage_of(e);
    let line = u.synopsis.strip_prefix(e.name).unwrap_or(&u.synopsis);
    match super::schema::short_usage(line, input).as_str() {
        "" => u.summary.to_string(),
        line => format!("{} Usage: {line}", u.summary).trim_start().into(),
    }
}

/// The `tools` of `tools/list`: the generated ones, then the plan flow and `read_output`.
#[cfg(test)]
pub(crate) fn list() -> Value {
    list_with(false)
}

/// `list` for a server started with or without `--peaks`.
pub(crate) fn list_with(peaks: bool) -> Value {
    let mut out: Vec<Value> = tool_entries_with(peaks)
        .map(|e| {
            let input = super::schema::input_schema(e);
            definition(&tool_name(e), &description(e, &input), input)
        })
        .collect();
    out.extend(plan::tools());
    Value::Arr(out)
}

fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::Str(s) => Some(s.clone()),
        Value::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => Some(format!("{}", *n as i64)),
        Value::Num(n) => Some(format!("{n}")),
        _ => None,
    }
}

pub(crate) fn bad(what: &str) -> Error {
    Error::new("err.cli.usage").with("message", what)
}

/// The keys of `args` are only those of `keys`: one that is not read is an error, never an option that was silently not applied.
pub(crate) fn only_keys(args: &Value, keys: &[&str], hint: &str) -> Result<(), Error> {
    match args
        .entries()
        .iter()
        .find(|(k, _)| !keys.contains(&k.as_str()))
    {
        Some((k, _)) => Err(bad(&format!(
            "unknown key {k}: this tool takes {}{hint}",
            keys.join(", ")
        ))),
        None => Ok(()),
    }
}

/// The positional words `args` asks for, each checked.
fn positional(root: &Path, e: &Entry, u: &Usage, args: &Value) -> Result<Vec<String>, Error> {
    let words = match args.get("args") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Arr(a)) => a,
        Some(_) => return Err(bad("args is a list of strings, as [\"run.mzML\"]")),
    };
    let mut v = Vec::new();
    for (i, a) in words.iter().enumerate() {
        let s = text_of(a).ok_or_else(|| bad("args holds strings"))?;
        // an option written as a positional word would skip the checks of the flags
        if s.starts_with("--names") {
            return Err(Error::new("err.mcp.names.positional"));
        }
        if s.starts_with("--") {
            return Err(bad("an option is not a positional argument; use `flags`"));
        }
        let declared = u.args.get(i).or(u.args.last());
        // The server runs in root. Keep SPEC as typed after confinement so the CLI can
        // distinguish a molfile from a SMILES with an unrelated file of the same name.
        let either = if e.name == "mol biot" {
            !s.ends_with(".csv")
        } else {
            declared.is_some_and(|a| a.name.contains('|')) && !root.join(&s).is_file()
        };
        // these take a name (a command, a schema, a recipe), never a file
        let name = matches!(e.name, "commands" | "schema" | "flow recipe");
        v.push(
            if declared.is_none_or(|a| a.kind == "value") || either || name {
                plain(root, &s)?
            } else {
                inside(root, &s)?
            },
        );
    }
    Ok(v)
}

/// One flag of a call (`name` with its dashes) added to `v`: a value for each item of a list.
fn push_flag(
    root: &Path,
    u: &Usage,
    flag: &str,
    val: &Value,
    v: &mut Vec<String>,
) -> Result<(), Error> {
    let declared = u.flags.iter().find(|f| f.name == flag).map(|f| f.kind);
    let items = match val {
        Value::Arr(a) => &a[..],
        other => std::slice::from_ref(other),
    };
    for item in items {
        match item {
            Value::Bool(false) | Value::Null => {}
            Value::Bool(true) if declared.is_some_and(|k| k != "bool") => {
                return Err(bad(&format!("{flag} needs a value, not true")));
            }
            Value::Bool(true) => v.push(flag.to_string()),
            _ if declared == Some("bool") => {
                return Err(bad(&format!("{flag} is a switch: true or false")));
            }
            other => {
                let s = text_of(other).ok_or_else(|| bad("a flag value is a string"))?;
                let path = match declared {
                    // JSON given in place of its file
                    Some(k) => k == "path" && !is_json(&s),
                    None => matches!(flag, "--cache" | "--names") || looks_like_path(&s),
                };
                let value = if path {
                    inside(root, &s)?
                } else if flag == "--polarity" && s == "-" {
                    s // the negative polarity, not the standard input
                } else {
                    plain(root, &s)?
                };
                if path && flag == "--names" {
                    names_list(&value)?;
                }
                v.extend([flag.to_string(), value]);
            }
        }
    }
    Ok(())
}

/// Whether `s` is a JSON object or list.
fn is_json(s: &str) -> bool {
    s.starts_with(['{', '['])
        && mzlab_core::json::parse(s.as_bytes())
            .is_ok_and(|v| matches!(v, Value::Obj(_) | Value::Arr(_)))
}

/// The command line of a call: path words, positional arguments, flags; the server's checks on every path.
fn argv_of(root: &Path, e: &Entry, args: &Value) -> Result<Vec<String>, Error> {
    only_keys(args, &["args", "flags"], "; an option goes inside flags")?;
    let u = usage_of(e);
    let mut v: Vec<String> = e.name.split(' ').map(String::from).collect();
    v.extend(positional(root, e, &u, args)?);
    let flags = match args.get("flags") {
        None | Some(Value::Null) => &[][..],
        Some(f @ Value::Obj(_)) => f.entries(),
        Some(_) => return Err(bad("flags is an object, as {\"rt\": \"1,2\"}")),
    };
    for (name, val) in flags {
        let flag = if name.starts_with('-') {
            name.clone()
        } else {
            format!("--{name}")
        };
        // a value written in the name (`out=PATH`) would skip the checks of the values
        if !flag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(bad(&format!("{flag} is not the name of a flag")));
        }
        if matches!(flag.as_str(), "--events" | "--root" | "--share") {
            return Err(bad(&format!("{flag} is not allowed through MCP")));
        }
        push_flag(root, &u, &flag, val, &mut v)?;
    }
    if (reads_json(e.name) || json_by_default(e.name))
        && !v.iter().any(|a| a == "--json")
        && super::answer::adds_json(e.name, &v)
    {
        v.push("--json".into());
    }
    Ok(v)
}

/// Runs the command line `argv` and turns its outcome into a reply at the server's sharing level.
pub(crate) fn run_argv(server: &Server, argv: &[String]) -> Reply {
    let argv: &[String] = &argv.iter().map(|a| everyday(a)).collect::<Vec<_>>();
    let found = crate::cmd::find(argv);
    let name = found.map_or("", |(e, _)| e.name);
    let help = found.is_some_and(|(_, n)| crate::cmd::wants_help(&argv[n..]));
    // the names inside a plan or a manifest stay in the root too
    let _fence = crate::fence::enter(&server.root);
    let (mut o, mut notes) = crate::said::listen(|| crate::execute(argv));
    if o.code != 0 && o.stdout.is_empty() {
        // a command without a JSON form fails with text: the client gets the same `error/1` as from the others
        o = crate::contract::as_error(name, o);
    }
    let body = if o.stdout.is_empty() {
        // the text of the answer is the stderr itself
        notes.clear();
        o.stderr.trim_end().as_bytes().to_vec()
    } else if o.stdout.starts_with(b"{\"schema\":\"error/1\"") {
        // a failure carries its own hint
        notes.clear();
        o.stdout
    } else {
        for l in crate::said::notable(&o.stderr) {
            if !notes.contains(&l) {
                notes.push(l);
            }
        }
        o.stdout
    };
    let shown = if help || (o.code == 0 && OWN_DOCS.contains(&name)) {
        share::own(server.share, &body)
    } else {
        share::filter(server.share, &body)
    };
    Reply {
        text: shown,
        is_error: o.code != 0,
        exit: o.code,
        review_id: None,
        notes: super::notes::shown(server.share, &notes),
    }
}

/// `tools/call`: one of the plan flow or a generated tool; `None` when no tool has that name.
pub(crate) fn call(server: &mut Server, name: &str, args: &Value) -> Option<Reply> {
    if let Some(r) = plan::call(server, name, args) {
        return Some(r);
    }
    let e = tool_entries_with(server.peaks).find(|e| tool_name(e) == name)?;
    Some(match argv_of(&server.root, e, args) {
        Ok(argv) => run_argv(server, &argv),
        Err(err) => Reply::refused(&err, "paths stay inside --root; arguments are strings"),
    })
}
