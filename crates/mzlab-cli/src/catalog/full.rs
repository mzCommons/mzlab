//! The flags of the detail form `commands --json PATH`: the flags of the table's usage line, then every other flag that the usage block of the
//! command's own `--help` names, so that the catalog and the help cannot drift. The compact listing keeps the table line alone (its byte cap).
//! A flag is required when every usage form of the command writes it outside `[ ]` and `( )`.

use super::{read, tokens, Flag, Usage, CSV};
use crate::cmd::Entry;

/// The usage forms of `e` in its own `--help`: each `mzlab-cli NAME ...` line of the usage block (with its continuation lines) whose words
/// start with the command's path, without the description after three spaces. Empty when the command prints only its table line.
pub(crate) fn help_forms(e: &Entry) -> Vec<String> {
    let Some(text) = crate::cmd::own_help(e) else {
        return Vec::new();
    };
    let (mut forms, mut inside, mut mine) = (Vec::<String>::new(), false, false);
    for line in text.lines() {
        let mut t = line.trim();
        if let Some(rest) = t.strip_prefix("usage:") {
            inside = true;
            t = rest.trim();
        }
        if !inside {
            continue;
        }
        if t.is_empty() {
            break;
        }
        let t = t.split("   ").next().unwrap_or(t);
        if let Some(rest) = t.strip_prefix("mzlab-cli ") {
            mine = rest == e.name || rest.starts_with(&format!("{} ", e.name));
            if mine {
                forms.push(rest.to_string());
            }
            continue;
        }
        // a continuation line of flags, or a `common: [...]` line that the forms name; a line of words is a description
        let flags = t
            .split_once(": ")
            .map_or(t, |(label, r)| if label.contains(' ') { t } else { r });
        match forms.last_mut() {
            Some(last) if mine && flags.starts_with(['[', '(', '-']) => {
                last.push(' ');
                last.push_str(flags);
            }
            _ => {}
        }
    }
    forms
}

/// The table line of `e` then its own usage forms: where every flag of the detail form is written.
#[cfg(test)]
pub(crate) fn usage_text(e: &Entry) -> String {
    let table = e.help.split("   ").next().unwrap_or(e.help);
    let text = crate::cmd::own_help(e).unwrap_or_default();
    std::iter::once(table.to_string())
        .chain(help_forms(e))
        .chain(
            option_lines(&text)
                .iter()
                .flat_map(|l| l.words.iter().map(|w| w.join(" "))),
        )
        .collect::<Vec<_>>()
        .join(" ")
}

/// The usage forms of `e` read like the table line (flags only matter here).
pub(crate) fn form_usages(e: &Entry) -> Vec<Usage> {
    let words = e.name.split(' ').count();
    help_forms(e)
        .iter()
        .map(|f| {
            let mut u = Usage::default();
            read(tokens(f).get(words..).unwrap_or(&[]), false, &mut u);
            u
        })
        .collect()
}

/// The description of `name` on its option line of the help text (`  --workers N   threads for ...`) and the deeper lines that go on with it.
fn described(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let (i, first) = lines.iter().enumerate().find_map(|(i, l)| {
        let rest = l.trim_start().strip_prefix(name)?;
        if !(rest.is_empty() || rest.starts_with([' ', ','])) {
            return None;
        }
        let (_, d) = rest.split_once("  ")?;
        Some((i, d.trim()))
    })?;
    let mut d = first.to_string();
    for l in lines[i + 1..]
        .iter()
        .take_while(|l| indent(l) > indent(lines[i]) + 2 && !l.trim_start().starts_with('-'))
    {
        d.push(' ');
        d.push_str(l.trim());
    }
    (!d.is_empty()).then_some(d)
}

/// The value a flag's option line writes after it: one space away and shaped like a placeholder (`ID`, `MIN:MAX`, `NAME=VALUE`, `a,b`).
fn placeholder(after: &str) -> Option<&str> {
    let word = after.strip_prefix(' ')?.split(' ').next()?;
    let shaped =
        word.contains(|c: char| c.is_ascii_uppercase() || "|:=".contains(c)) || word == "a,b";
    shaped.then_some(word)
}

/// A line of the help that starts with a flag: each flag with its value word, and what the line says after them.
struct OptionLine {
    words: Vec<Vec<String>>,
    says: String,
}

/// The flags that have a line of their own in the help (`  --workers N   ...`, `  --ms2, --no-ms2 ...`): options that the usage forms only sum
/// up as `[options]` or `[filters]`.
fn option_lines(text: &str) -> Vec<OptionLine> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim_start();
        let indent = line.len() - rest.len();
        if !(1..=8).contains(&indent) || !rest.starts_with("--") {
            continue;
        }
        let mut words = Vec::new();
        while rest.starts_with("--") {
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .unwrap_or(rest.len());
            let (name, after) = rest.split_at(end);
            let value = placeholder(after);
            words.push(
                std::iter::once(name)
                    .chain(value)
                    .map(String::from)
                    .collect(),
            );
            let after = match value {
                Some(v) => &after[v.len() + 1..],
                None => after,
            };
            let second = after.strip_prefix(',').or_else(|| after.strip_prefix(" /"));
            rest = second.unwrap_or(after).trim_start();
        }
        out.push(OptionLine {
            words,
            says: rest.to_string(),
        });
    }
    out
}

/// The option lines read like flags written in `[ ]`.
fn line_flags(lines: &[OptionLine]) -> Vec<Flag> {
    let mut out = Vec::new();
    for line in lines {
        for words in &line.words {
            let mut u = Usage::default();
            read(words, true, &mut u);
            out.extend(u.flags.into_iter().map(|mut f| {
                f.help = (!line.says.is_empty()).then(|| line.says.clone());
                f
            }));
        }
    }
    out
}

/// The exit codes of `e` with every flag its help gives: those of the table line, and 6 when a form or an option line has `--out`.
pub(crate) fn exit_codes(e: &Entry) -> Vec<u8> {
    let u = super::usage_of(e);
    let mut codes = super::doc::exits_of(e, &u);
    if flags(e, &u).iter().any(|f| f.name == "--out") && !codes.contains(&crate::exit::OUTPUT) {
        codes.push(crate::exit::OUTPUT);
        codes.sort_unstable();
    }
    codes
}

/// What `e` writes on the standard output, in words.
pub(crate) fn output(e: &Entry) -> String {
    let format = if crate::cmd::json_by_default(e.name) {
        "JSON"
    } else if CSV.contains(&e.name) {
        "CSV"
    } else {
        "text"
    };
    let schema = match e.schema.is_empty() {
        true => String::new(),
        false => format!(" (schema {})", e.schema),
    };
    let json = match format != "JSON" && crate::cmd::reads_json(e.name) {
        true => ", JSON with --json",
        false => "",
    };
    format!("{format} on stdout{schema}{json}")
}

/// The flags of `table` (the usage of the table line) followed by those that only the command's own help names.
pub(crate) fn flags(e: &Entry, table: &Usage) -> Vec<Flag> {
    let forms = form_usages(e);
    let mut out = table.flags.clone();
    let text = crate::cmd::own_help(e).unwrap_or_default();
    let lines = line_flags(&option_lines(&text));
    for f in forms.iter().flat_map(|u| &u.flags).chain(&lines) {
        if f.name == "--help" || out.iter().any(|x| x.name == f.name) {
            continue;
        }
        let mut f = f.clone();
        f.required = forms
            .iter()
            .all(|u| u.flags.iter().any(|x| x.name == f.name && x.required));
        f.help = described(&text, &f.name).or_else(|| {
            let line = lines.iter().find(|l| l.name == f.name);
            line.and_then(|l| l.help.clone())
        });
        out.push(f);
    }
    out
}
