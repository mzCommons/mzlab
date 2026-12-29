//! The `[mcp_servers.mzlab]` table of Codex's `config.toml`, by lines: comments and the order of the rest stay as the person wrote them. A `mzlab` entry
//! written in another form is not touched: the file is refused with the reason.

use mzlab_core::json::parse;

use crate::extract::jstr;

const TABLE: &str = "mcp_servers.mzlab";

/// The name between the brackets of a table header, without spaces and quotes.
fn header(line: &str) -> Option<String> {
    let l = line.trim();
    let l = l.strip_prefix('[')?;
    let name = l.trim_start_matches('[').split(']').next()?;
    Some(name.chars().filter(|c| !" \t\"'".contains(*c)).collect())
}

fn ours(name: &str) -> bool {
    name == TABLE || name.strip_prefix(TABLE).is_some_and(|r| r.starts_with('.'))
}

/// Each line with whether it belongs to the mzlab table; a header inside a text of several lines is not one.
fn marked(text: &str) -> Vec<(bool, &str)> {
    let (mut inside, mut open) = (false, None::<&str>);
    text.split_inclusive('\n')
        .map(|l| {
            if let Some(h) = header(l).filter(|_| open.is_none()) {
                inside = ours(&h);
            }
            for q in ["\"\"\"", "'''"] {
                if open.is_none_or(|o| o == q) && l.matches(q).count() % 2 == 1 {
                    open = if open.is_some() { None } else { Some(q) };
                }
            }
            (inside, l)
        })
        .collect()
}

/// A form this file does not edit: `mcp_servers = {...}`, `mcp_servers.mzlab = ...` or `mzlab = {...}` under `[mcp_servers]`.
fn by_hand(text: &str) -> bool {
    let mut table = String::new();
    text.lines().any(|l| {
        if let Some(h) = header(l) {
            table = h;
            return false;
        }
        let Some((k, _)) = l.split_once('=') else {
            return false;
        };
        let k: String = k.chars().filter(|c| !" \t\"'".contains(*c)).collect();
        (table.is_empty() && (k == "mcp_servers" || ours(&k)))
            || (table == "mcp_servers" && (k == "mzlab" || k.starts_with("mzlab.")))
    })
}

pub(super) fn args(text: &str) -> Result<Option<Vec<String>>, String> {
    if by_hand(text) {
        return Err("mcp_servers is written by hand in a form mzLab does not edit".into());
    }
    let mine: Vec<&str> = marked(text)
        .into_iter()
        .filter(|m| m.0)
        .map(|m| m.1)
        .collect();
    if mine.is_empty() {
        return Ok(None);
    }
    // the array as mzLab writes it, one line of JSON strings; written by hand in another way it is a connection with unknown arguments
    let a = mine.iter().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == "args").then(|| parse(v.trim().as_bytes()).ok())?
    });
    let a = a.map_or(Vec::new(), |a| {
        a.arr()
            .iter()
            .filter_map(|x| x.str().map(String::from))
            .collect()
    });
    Ok(Some(a))
}

pub(super) fn without(text: &str) -> String {
    let kept: String = marked(text)
        .into_iter()
        .filter(|m| !m.0)
        .map(|m| m.1)
        .collect();
    let t = kept.trim_end();
    if t.is_empty() {
        String::new()
    } else {
        format!("{t}\n")
    }
}

/// JSON strings are TOML basic strings, except DEL, which no path holds.
pub(super) fn with(text: &str, exe: &str, args: &[String]) -> Result<String, String> {
    let rest = without(text);
    let gap = if rest.is_empty() { "" } else { "\n" };
    let args: Vec<String> = args.iter().map(|a| jstr(a)).collect();
    Ok(format!(
        "{rest}{gap}[{TABLE}]\ncommand = {}\nargs = [{}]\n",
        jstr(exe),
        args.join(", ")
    ))
}
