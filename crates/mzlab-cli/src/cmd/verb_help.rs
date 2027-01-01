//! The `--help` of one subcommand cut from the help text its group shares (`dad`, `msn lib`, `sample design`, `llm`, `file inventory|verify`):
//! its own usage forms, its own paragraph, the flags its forms name or that no form names, and the notes; the paragraphs and flags of the
//! siblings are left out, so `dad ms-at --help` and `dad trace --help` differ. The group text itself stays what `GROUP --help` prints.

/// The first word of a line (or `None` for a blank line) and its indent.
fn head(line: &str) -> (usize, Option<&str>) {
    let t = line.trim_start();
    (line.len() - t.len(), t.split_whitespace().next())
}

/// The `--flag` names written in `text`.
fn flags(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|w| w.starts_with("--") && w.len() > 2)
        .map(String::from)
        .collect()
}

/// The usage forms of the group text (each `mzlab-cli ...` line with its continuation lines), the index of the first line after them, and
/// whether they sit in a `usage:` block (else the text is only forms, as the `llm` one).
fn forms(lines: &[&str]) -> (Vec<Vec<String>>, usize, bool) {
    let start = lines.iter().position(|l| l.starts_with("usage:"));
    let (mut out, mut i) = (Vec::<Vec<String>>::new(), start.unwrap_or(0));
    while i < lines.len() {
        let l = lines[i].strip_prefix("usage:").unwrap_or(lines[i]);
        let t = l.trim_start();
        if t.starts_with("mzlab-cli ") && (start.is_some() || !l.starts_with(' ')) {
            out.push(vec![t.to_string()]);
        } else if t.is_empty() || !l.starts_with(' ') || out.is_empty() {
            break;
        } else {
            let f = out.len() - 1;
            out[f].push(l.to_string());
        }
        i += 1;
    }
    (out, i, start.is_some())
}

/// The title line, renamed to `path`, and the usage forms of `path` (`mine`).
fn top(lines: &[&str], mine: &[&Vec<String>], has_usage: bool, path: &str) -> String {
    let mut out = String::new();
    if has_usage {
        let header = &lines[..lines
            .iter()
            .position(|l| l.starts_with("usage:"))
            .unwrap_or(0)];
        // the first line names the command: `mzlab-cli dad: ...` becomes `mzlab-cli dad ms-at: ...`
        for (n, l) in header.iter().enumerate() {
            match l.split_once(':') {
                Some((cmd, rest)) if n == 0 && cmd.starts_with("mzlab-cli ") => {
                    out += &format!("mzlab-cli {path}:{rest}\n");
                }
                _ => out += &format!("{l}\n"),
            }
        }
        for (n, f) in mine.iter().enumerate() {
            out += if n == 0 { "usage: " } else { "       " };
            out += &f.join("\n");
            out.push('\n');
        }
    } else {
        for f in mine {
            out += &f.join("\n");
            out.push('\n');
        }
    }
    out
}

/// The help of `path` (`dad ms-at`) cut from `text`, the help of its group; `text` itself when no usage form of it names `path`.
pub(crate) fn of(text: &str, path: &str) -> String {
    let Some((group, verb)) = path.rsplit_once(' ') else {
        return text.to_string();
    };
    let lines: Vec<&str> = text.lines().collect();
    let (all, end, has_usage) = forms(&lines);
    let after = |f: &Vec<String>| f[0]["mzlab-cli ".len()..].to_string();
    let mine: Vec<&Vec<String>> = all
        .iter()
        .filter(|f| {
            let r = after(f);
            r == path || r.starts_with(&format!("{path} "))
        })
        .collect();
    if mine.is_empty() {
        return text.to_string();
    }
    let verbs: Vec<String> = all
        .iter()
        .filter_map(|f| {
            let r = after(f);
            let r = r.strip_prefix(&format!("{group} "))?;
            Some(r.split([' ', '|']).next()?.to_string())
        })
        .collect();
    // flags are read from the forms without their description after three spaces
    let form_flags = |fs: &[&Vec<String>]| -> Vec<String> {
        fs.iter()
            .flat_map(|f| f.iter())
            .flat_map(|l| flags(l.trim_start().split("   ").next().unwrap_or(l)))
            .collect()
    };
    let (own, every) = (
        form_flags(&mine),
        form_flags(&all.iter().collect::<Vec<_>>()),
    );
    let mut out = top(&lines, &mine, has_usage, path);
    // the items after the forms: a sibling's paragraph, or a flag only the siblings' forms name, is left out with its deeper lines
    let mut keep = true;
    for l in &lines[end..] {
        match head(l) {
            (2, Some(w)) => {
                keep = if w.starts_with("--") {
                    let f = flags(w).into_iter().next().unwrap_or_default();
                    own.contains(&f) || !every.contains(&f)
                } else {
                    !verbs.iter().any(|v| v == w) || w == verb
                };
            }
            (i, Some(_)) if i > 2 => {}
            _ => keep = true,
        }
        if keep {
            out += l;
            out.push('\n');
        }
    }
    out += &format!("the other commands of the group: mzlab-cli {group} --help");
    out
}

#[cfg(test)]
#[path = "verb_help_tests.rs"]
mod tests;
