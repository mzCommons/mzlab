//! The tools: one per command of the table (named by its path, `flow_check`), generated, never listed by hand, minus `NOT_TOOLS`; the plan
//! flow and `read_output` are in `plan.rs`. A call builds the command line, keeps every path inside `--root` and runs `crate::execute`.

use std::path::{Component, Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{text, Obj};

use super::log::LOG_FILE;
use super::{plan, share, Server};
use crate::catalog::usage_of;
use crate::cmd::{entries, json_by_default, reads_json, Entry};

/// Commands that are no generic tool. `mcp` itself; `flow run` (a run goes through `plan_execute`, after a review); the network (`db normative`);
/// the ones that dump scan peaks (raw spectra never leave); `completions` and `help-md` (nothing for a client); `sample roles` until the names file
/// has a file-kind rule (#5154: `--names FILE` would return the lines of any readable text file).
pub(crate) const NOT_TOOLS: &[&str] = &[
    "mcp",
    "flow run",
    "help-md",
    "completions bash",
    "completions zsh",
    "completions fish",
    "db normative build",
    "db normative pack",
    "db normative listings",
    "db normative import-official",
    "spectrum get",
    "spectrum export",
    "raw scan",
    "raw profile",
    "raw ms2",
    "dad spectrum",
    "sample preview",
    "sample roles",
];

/// What a call answers: the text, whether it is a failure and the exit code of the command (0 when it ran as it should).
pub(crate) struct Reply {
    pub text: String,
    pub is_error: bool,
    pub exit: u8,
    /// `review_id` of a plan review, for the result's metadata.
    pub review_id: Option<String>,
}

impl Reply {
    pub(crate) fn ok(text: String) -> Reply {
        Reply {
            text,
            is_error: false,
            exit: 0,
            review_id: None,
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
        }
    }
}

pub(crate) fn tool_entries() -> impl Iterator<Item = &'static Entry> {
    entries().filter(|e| !NOT_TOOLS.contains(&e.name))
}

pub(crate) fn tool_name(e: &Entry) -> String {
    e.name.replace(' ', "_")
}

pub(crate) fn object_schema(props: Vec<(&str, Value)>, required: &[&str]) -> Value {
    let p = props.into_iter().fold(Obj::new(), |o, (k, v)| o.put(k, v));
    Obj::new()
        .put("type", text("object"))
        .put("properties", p.done())
        .put(
            "required",
            Value::Arr(required.iter().map(|r| text(r)).collect()),
        )
        .done()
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

/// The `tools` of `tools/list`: the generated ones, then the plan flow and `read_output`.
pub(crate) fn list() -> Value {
    let mut out: Vec<Value> = tool_entries()
        .map(|e| {
            let u = usage_of(e);
            let d = format!("{} Usage: mzlab-cli {}", u.summary, u.synopsis);
            definition(
                &tool_name(e),
                d.trim_start(),
                super::schema::input_schema(e),
            )
        })
        .collect();
    out.extend(plan::tools());
    Value::Arr(out)
}

/// `raw` as a path inside `root`: no `..`, no symlink out of the folder, a relative path read from `root`. The nearest existing parent decides.
pub(crate) fn confine(root: &Path, raw: &str) -> Result<PathBuf, Error> {
    let outside = || Error::new("err.mcp.path.outside").with("path", raw);
    if raw.is_empty() || raw.contains('\0') || raw == "-" {
        return Err(outside());
    }
    if raw.split(['/', '\\']).any(|c| c == "..") {
        return Err(outside());
    }
    let p = Path::new(raw);
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    };
    if full.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(outside());
    }
    let mut tail = Vec::new();
    let mut base = full.as_path();
    let real = loop {
        match base.canonicalize() {
            Ok(r) => break r,
            Err(_) => match (base.parent(), base.file_name()) {
                (Some(parent), Some(name)) => {
                    tail.push(name.to_os_string());
                    base = parent;
                }
                _ => return Err(outside()),
            },
        }
    };
    if !real.starts_with(root) {
        return Err(outside());
    }
    Ok(tail.into_iter().rev().fold(real, |a, n| a.join(n)))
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

/// Whether a value that no usage line calls a path still names a place out of `root`. A command may read a name, a SMILES or a list as a file
/// when a file of that name is there, so each part of the value (`NAME=PART`, `PART,PART`, `@PART`) is looked up as the command would.
fn leads_out(root: &Path, s: &str) -> bool {
    std::iter::once(s).chain(s.split(['=', ','])).any(|part| {
        let part = part.trim();
        let part = part.strip_prefix('@').unwrap_or(part);
        let p = Path::new(part);
        if part.is_empty() {
            return false;
        }
        // a network share would be contacted by the lookup itself
        if part.starts_with("//") || part.starts_with("\\\\") {
            return true;
        }
        if part.split(['/', '\\']).any(|c| c == "..") {
            return true;
        }
        // a file to be made counts by its folder; the root of the disk is no folder to protect (`/C=C/Cl` is a SMILES)
        let there = p.exists()
            || p.has_root()
                && p.parent()
                    .is_some_and(|d| d.parent().is_some() && d.exists());
        there
            && inside(
                root,
                &p.canonicalize().unwrap_or(p.into()).to_string_lossy(),
            )
            .is_err()
    })
}

/// A value that is no path: a lone `-` is refused (it would read the stream the client talks on), and so is a place out of the root.
fn plain(root: &Path, s: &str) -> Result<String, Error> {
    if s == "-" {
        return Err(bad(
            "a lone - (standard input) is not available through MCP",
        ));
    }
    if leads_out(root, s) {
        return Err(Error::new("err.mcp.path.outside").with("path", s));
    }
    Ok(s.to_string())
}

fn inside(root: &Path, s: &str) -> Result<String, Error> {
    let p = confine(root, s)?;
    // the log and the review records are the server's own: no command may read or overwrite them
    if p == root.join(LOG_FILE) || p.starts_with(root.join("reviews")) {
        return Err(Error::new("err.mcp.path.outside").with("path", s));
    }
    Ok(p.to_string_lossy().into_owned())
}

/// A `--names` file is a plain list of file names: a data file (mzML and other XML, binary vendor files) is refused before the CLI reads it.
fn names_list(path: &str) -> Result<(), Error> {
    let kind = || Error::new("err.mcp.names.kind").with("path", path);
    // a FIFO or a device with no writer would block the stdio loop at the open
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return Err(kind());
    }
    let mut f = std::fs::File::open(path).map_err(|_| kind())?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut first = true;
    let mut lead = true; // only white space seen so far: the first other byte decides the XML test
    loop {
        let n = std::io::Read::read(&mut f, &mut buf).map_err(|_| kind())?;
        if n == 0 {
            return Ok(());
        }
        let chunk = &buf[..n];
        if chunk.contains(&0) {
            return Err(kind());
        }
        if lead {
            let body = if first {
                chunk.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(chunk)
            } else {
                chunk
            };
            if let Some(c) = body.iter().find(|c| !c.is_ascii_whitespace()) {
                if *c == b'<' {
                    return Err(kind());
                }
                lead = false;
            }
        }
        first = false;
    }
}

/// A value of a flag the usage line does not declare is a path when it looks like one.
fn looks_like_path(s: &str) -> bool {
    s.contains(['/', '\\']) || s.starts_with(['~', '.'])
}

/// The command line of a call: path words, positional arguments, flags; the server's checks on every path.
fn argv_of(root: &Path, e: &Entry, args: &Value) -> Result<Vec<String>, Error> {
    let u = usage_of(e);
    let mut v: Vec<String> = e.name.split(' ').map(String::from).collect();
    let positional = args.get("args").map(|a| a.arr()).unwrap_or(&[]);
    for (i, a) in positional.iter().enumerate() {
        let s = text_of(a).ok_or_else(|| bad("args holds strings"))?;
        // an option written as a positional word would skip the checks of the flags
        if s.starts_with("--names") {
            return Err(Error::new("err.mcp.names.positional"));
        }
        if s.starts_with("--") {
            return Err(bad("an option is not a positional argument; use `flags`"));
        }
        let k = u.args.get(i).or(u.args.last()).map_or("value", |a| a.kind);
        // the arguments of `commands` and `schema` are command and schema names
        v.push(if k == "value" || matches!(e.name, "commands" | "schema") {
            plain(root, &s)?
        } else {
            inside(root, &s)?
        });
    }
    for (name, val) in args.get("flags").map(|f| f.entries()).unwrap_or(&[]) {
        let flag = if name.starts_with('-') {
            name.clone()
        } else {
            format!("--{name}")
        };
        if matches!(flag.as_str(), "--events" | "--root" | "--share") {
            return Err(bad(&format!("{flag} is not allowed through MCP")));
        }
        let declared = u.flags.iter().find(|f| f.name == flag).map(|f| f.kind);
        let items: Vec<&Value> = match val {
            Value::Arr(a) => a.iter().collect(),
            other => vec![other],
        };
        for item in items {
            match item {
                Value::Bool(false) | Value::Null => {}
                Value::Bool(true) => v.push(flag.clone()),
                other => {
                    let s = text_of(other).ok_or_else(|| bad("a flag value is a string"))?;
                    let path = match declared {
                        Some(k) => k == "path",
                        None => {
                            matches!(flag.as_str(), "--cache" | "--names") || looks_like_path(&s)
                        }
                    };
                    v.push(flag.clone());
                    let value = if path {
                        inside(root, &s)?
                    } else {
                        plain(root, &s)?
                    };
                    if path && flag == "--names" {
                        names_list(&value)?;
                    }
                    v.push(value);
                }
            }
        }
    }
    if (reads_json(e.name) || json_by_default(e.name)) && !v.iter().any(|a| a == "--json") {
        v.push("--json".into());
    }
    Ok(v)
}

/// Runs the command line `argv` and turns its outcome into a reply at the server's sharing level.
pub(crate) fn run_argv(server: &Server, argv: &[String]) -> Reply {
    let _fence = crate::fence::enter(&server.root);
    let o = crate::execute(argv);
    let body = if o.stdout.is_empty() {
        o.stderr.trim_end().as_bytes().to_vec()
    } else {
        o.stdout
    };
    Reply {
        text: share::filter(server.share, &body),
        is_error: o.code != 0,
        exit: o.code,
        review_id: None,
    }
}

/// `tools/call`: one of the plan flow or a generated tool; `None` when no tool has that name.
pub(crate) fn call(server: &mut Server, name: &str, args: &Value) -> Option<Reply> {
    if let Some(r) = plan::call(server, name, args) {
        return Some(r);
    }
    let e = tool_entries().find(|e| tool_name(e) == name)?;
    Some(match argv_of(&server.root, e, args) {
        Ok(argv) => run_argv(server, &argv),
        Err(err) => Reply::refused(&err, "paths stay inside --root; arguments are strings"),
    })
}
