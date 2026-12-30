//! The usage line of a command read into its arguments and flags (`usage_of`): the one source of the help and of the catalog.

use super::{FLAG_DEFAULT, FLAG_TYPE};
use crate::cmd::Entry;

#[derive(Debug, Clone, Default)]
pub(crate) struct Flag {
    pub name: String,
    pub kind: &'static str,
    /// A duration needs a suffix even in a tool listing that omits ordinary help.
    pub duration_help: Option<&'static str>,
    pub unit: Option<&'static str>,
    pub default: Option<String>,
    pub values: Vec<String>,
    pub repeat: bool,
    pub required: bool,
    /// The type the value placeholder alone gives (`flag_of` before `FLAG_TYPE`): the compact listing states a type only where it differs.
    pub value_kind: &'static str,
    /// What the command's own `--help` says of a flag its table line does not name (`full.rs`); `None`: `FLAG_HELP`.
    pub help: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Arg {
    pub name: String,
    pub kind: &'static str,
    pub required: bool,
    pub repeat: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Usage {
    pub synopsis: String,
    pub summary: String,
    pub args: Vec<Arg>,
    pub flags: Vec<Flag>,
    pub stdin: bool,
}

/// The words of `s` split at spaces outside square brackets.
pub(super) fn tokens(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (Vec::new(), String::new(), 0i32);
    for c in s.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        if c == ' ' && depth == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn flag_of(name: &str, value: Option<&str>, required: bool) -> Flag {
    let mut f = Flag {
        name: name.to_string(),
        kind: "bool",
        required,
        ..Flag::default()
    };
    let Some(v) = value else {
        f.value_kind = "bool";
        return f;
    };
    f.repeat = v.ends_with("...");
    let ph = v.trim_end_matches("...");
    let alts: Vec<&str> = ph.split('|').collect();
    f.kind = if ph.contains('=') {
        "set"
    } else if alts.len() > 1
        && alts
            .iter()
            .all(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_lowercase()))
    {
        f.values = alts.iter().map(|a| a.to_string()).collect();
        "enum"
    } else if ph == "LIST" {
        "list"
    } else if ph.contains("FILE")
        || ph.contains("PATH")
        || ph.contains("DIR")
        || ph.contains("FOLDER")
        || ph.contains(".json")
        || ph.contains(".wiff")
    {
        "path"
    } else {
        "string"
    };
    f.value_kind = f.kind;
    // Estimate takes a duration. The shared type is for the LLM commands' --budget N.
    if name == "--budget" && ph == "TIME" {
        f.duration_help = Some("--optimize time limit, e.g. 90s, 20m or 2h");
        f.unit = Some("s, m, h");
    } else if let Some((_, k, u)) = FLAG_TYPE.iter().find(|(n, _, _)| *n == name) {
        f.kind = k;
        f.unit = *u;
    }
    f
}

/// Reads the tokens of a usage line into `u`; `optional` is true inside square brackets.
pub(super) fn read(toks: &[String], optional: bool, u: &mut Usage) {
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].as_str();
        i += 1;
        if let Some(inner) = t.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
            read(&tokens(inner), true, u);
        } else if let Some(inner) = t.strip_prefix('[').and_then(|x| x.strip_suffix("]...")) {
            // `[--plan GROUP=FILE]...` of a help text is `[--plan GROUP=FILE...]` of a table line: the flag can be given again
            read(&tokens(&format!("{inner}...")), true, u);
        } else if t.starts_with('(') {
            // `(--ppm P | --da D)`: alternatives, one of which is needed (the synopsis says so); none is required by itself
            let end = toks[i - 1..]
                .iter()
                .position(|w| w.ends_with(')'))
                .map_or(toks.len(), |k| i + k);
            let mut group: Vec<String> = toks[i - 1..end].to_vec();
            group[0] = group[0].trim_start_matches('(').to_string();
            if let Some(last) = group.last_mut() {
                *last = last.trim_end_matches(')').to_string();
            }
            read(&group, true, u);
            i = end;
        } else if t == "|" {
        } else if t == "..." {
            u.args.push(Arg {
                name: "...".into(),
                kind: "rest",
                required: false,
                repeat: true,
            });
        } else if t.starts_with("--") {
            let mut value = None;
            if toks
                .get(i)
                .is_some_and(|n| !n.starts_with(['-', '[']) && n != "|" && n != "...")
            {
                value = Some(toks[i].as_str());
                if let Some(v) = value.and_then(|v| v.strip_suffix("|-")) {
                    u.stdin = true;
                    value = Some(v);
                }
                i += 1;
                // `--set hr=1 ppm=N`: the next words of the same setting
                while toks
                    .get(i)
                    .is_some_and(|n| n.contains('=') && !n.starts_with(['-', '[']))
                {
                    i += 1;
                }
            }
            if !u.flags.iter().any(|f| f.name == t) {
                u.flags.push(flag_of(t, value, !optional));
            }
        } else {
            let repeat = t.ends_with("...");
            let mut name = t.trim_end_matches("...");
            if let Some(n) = name.strip_suffix("|-") {
                u.stdin = true;
                name = n;
            }
            let path = [
                "FILE", "PATH", "DIR", "TRACE", "RECORD", "PLAN", "GRAPH", "MOLFILE", "REQUEST",
                "CSV", "INPUT", "OUT", "RUNDIR", "TABLE", "REG", "CASES", "LINES", ".json", ".csv",
                ".mzML", ".wiff",
            ]
            .iter()
            .any(|k| name.contains(k));
            u.args.push(Arg {
                name: name.to_string(),
                kind: if path { "path" } else { "value" },
                required: !optional,
                repeat,
            });
        }
    }
}

/// The usage of `e` read from its help line (`mzlab-cli PATH ARGS...   summary`); a hidden command has only its path.
pub(crate) fn usage_of(e: &Entry) -> Usage {
    let mut u = Usage::default();
    let (line, summary) = e.help.split_once("   ").unwrap_or((e.help, ""));
    u.summary = summary.trim().to_string();
    let line = line.strip_prefix("mzlab-cli ").unwrap_or(e.name);
    u.synopsis = if e.help.is_empty() {
        e.name.to_string()
    } else {
        line.to_string()
    };
    let words = e.name.split(' ').count();
    let toks = tokens(line);
    read(toks.get(words..).unwrap_or(&[]), false, &mut u);
    for f in &mut u.flags {
        if let Some((_, _, d)) = FLAG_DEFAULT
            .iter()
            .find(|(c, n, _)| *c == e.name && *n == f.name)
        {
            f.default = Some(d.to_string());
        }
    }
    u
}
