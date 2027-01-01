//! What `--help` adds from the command table, so that every command states its usage, flags, output and exit codes: a command without a text of
//! its own gets one built from its row, and a text that names no exit codes gets them.

use super::Entry;
use crate::catalog::{full, help_of, usage_of, EXIT_MEANING};

/// The `--help` of `e`: `own` (the text the command prints itself) or one built from the table, with the exit codes.
pub(super) fn of(e: &Entry, own: Option<String>) -> String {
    let cite = crate::citation::reminder();
    let Some(own) = own else {
        return format!("{}{}\n\n{cite}\n", built(e), exit_line(e));
    };
    if names_exits(&own) {
        return own;
    }
    let text = own.trim_end();
    match text.strip_suffix(cite.as_str()) {
        Some(body) => format!("{}\n{}\n\n{cite}\n", body.trim_end(), exit_line(e)),
        None => format!("{text}\n{}\n", exit_line(e)),
    }
}

/// Whether `text` has a line that says what the exit codes are (one code named beside an option does not count).
pub(super) fn names_exits(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim_start().to_ascii_lowercase();
        l.starts_with("exit:")
            || l.starts_with("exit 0")
            || l.contains("exit code:")
            || l.contains("exit codes:")
    })
}

fn exit_line(e: &Entry) -> String {
    let codes: Vec<String> = full::exit_codes(e)
        .iter()
        .filter_map(|c| EXIT_MEANING.iter().find(|(n, _)| n == c))
        .map(|(n, m)| format!("{n} {}", m.replace("; partial output", " (partial output)")))
        .collect();
    format!("exit codes: {}", codes.join(", "))
}

/// Title, usage line, flags and output of a command that has no text of its own.
fn built(e: &Entry) -> String {
    let u = usage_of(e);
    let line = match u.synopsis.is_empty() {
        true => format!("{} ...", e.name),
        false => u.synopsis.clone(),
    };
    let mut out = match u.summary.is_empty() {
        true => format!("mzlab-cli {}\n", e.name),
        false => format!("mzlab-cli {}: {}.\n", e.name, u.summary),
    };
    out += &format!("\nusage: mzlab-cli {line}\n\n");
    for f in full::flags(e, &u) {
        let help = match (help_of(&f.name), f.help.as_deref()) {
            ("", Some(own)) => own,
            // a help that only repeats the name says nothing
            (shared, _) if f.name.strip_prefix("--") == Some(shared) => "",
            (shared, _) => shared,
        };
        out += format!("  {:<18}{help}", f.name).trim_end();
        out.push('\n');
    }
    out += &format!("output: {}\n", full::output(e));
    out
}

#[cfg(test)]
#[path = "help_text_tests.rs"]
mod tests;
