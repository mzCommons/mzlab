//! `mzlab-cli sample table`: the samples/1 the names propose, the roles and times it chose logged on stderr (`auto:` lines) and the plain `--text` table.

use mzlab_core::json::{parse, Value};
use mzlab_core::project::unit_not_known;
use mzlab_core::samples::{self, RoleWordUse, RoleWords};

use crate::Outcome;

/// The `--role ROLE=W1,W2` flags (repeatable) taken out of `args`: the role words of a lab, and the other arguments. A role the model does not
/// know is `error.badRole` (exit 2), a word not made of letters and digits `error.badRoleWord`.
pub(crate) fn role_flags(args: Vec<String>) -> Result<(RoleWords, Vec<String>), Outcome> {
    let (mut words, mut rest) = (RoleWords::default(), Vec::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let spec = match a.strip_prefix("--role=") {
            Some(v) => v.to_string(),
            None if a == "--role" => it
                .next()
                .ok_or_else(|| Outcome::fail("--role needs ROLE=W1,W2"))?,
            None => {
                rest.push(a);
                continue;
            }
        };
        words.add_spec(&spec).map_err(|e| Outcome::fail_error(&e))?;
    }
    Ok((words, rest))
}

/// The `auto:` lines of the roles and times the names decided: field, value, the part of the name and the rule (`word`, `lone-d`, `time`, or
/// `role-word` for a word of `--role`) from `propose_explained`, one line per file.
fn decisions(proposals: &str, uses: &[RoleWordUse]) -> String {
    let Ok(doc) = parse(proposals.as_bytes()) else {
        return String::new();
    };
    let (rows, spans) = (
        doc.get("samples")
            .and_then(|s| s.get("samples"))
            .map_or(&[][..], Value::arr),
        doc.get("positions").map_or(&[][..], Value::arr),
    );
    let mut out = String::new();
    for (row, pos) in rows.iter().zip(spans) {
        let name = row.get("file").and_then(Value::str).unwrap_or("");
        let chars: Vec<char> = name.chars().collect();
        let mut line = format!("auto: {name}");
        for field in ["kind", "blank_kind", "time"] {
            let Some(p) = pos
                .arr()
                .iter()
                .find(|p| p.get("field").and_then(Value::str) == Some(field))
            else {
                continue;
            };
            let at = |k: &str| p.get(k).and_then(Value::f64).unwrap_or(0.0) as usize;
            let part: String = chars
                .get(at("start")..at("end").min(chars.len()))
                .unwrap_or(&[])
                .iter()
                .collect();
            let value = match field {
                "time" => row
                    .get("time_min")
                    .and_then(Value::f64)
                    .map_or(String::new(), |t| format!("{t} min")),
                _ => row
                    .get(field)
                    .and_then(Value::str)
                    .unwrap_or("")
                    .to_string(),
            };
            // the rule that read it: a time (also the t0 of a time zero), the lone `d` after a condition, or a word of the name
            let user = field == "kind" && uses.iter().any(|u| u.file == name);
            let rule = match (field, value.as_str(), part.to_lowercase().as_str()) {
                _ if user => "role-word",
                ("time", ..) | ("kind", "t0", _) => "time",
                ("kind", "dark", "d") => "lone-d",
                _ => "word",
            };
            line += &format!(" {field}={value} \"{part}\" rule={rule}");
        }
        out += &line;
        out.push('\n');
    }
    out
}

/// One warning for each standard whose name gives a concentration that cannot be read: it stays empty, never a guessed number.
fn unread_levels(cs: &[samples::Sample]) -> String {
    cs.iter()
        .filter(|c| matches!(c.kind.as_str(), "std" | "calibration") && c.conc.is_none() && unit_not_known(&c.file))
        .map(|c| {
            format!("warning: {}: the concentration in the name has a unit mzLab does not convert, or can be read in two ways, so it is left empty; write it in the table\n", c.file)
        })
        .collect()
}

/// A plain table of a `samples/1`: file, role (`kind`, with `/wash` for a wash; a time zero shows as `t0`), time in minutes, series, replicate, whether the time is confirmed
/// (empty with no time) and, for real files, the SHA-256: `sample import` of this table changes nothing.
fn text_table(json: &str) -> String {
    let Ok(v) = parse(json.as_bytes()) else {
        return String::new();
    };
    let samples = v.get("samples").map_or(&[][..], Value::arr);
    let hashed = samples.iter().any(|s| {
        s.get("sha256")
            .and_then(Value::str)
            .is_some_and(|h| !h.is_empty())
    });
    let mut t = String::from("file\trole\ttime_min\tseries\treplicate\ttime_confirmed");
    t += if hashed { "\tsha256\n" } else { "\n" };
    for s in samples {
        let text = |k: &str| s.get(k).and_then(Value::str).unwrap_or("");
        let time = s.get("time_min").and_then(Value::f64);
        let role = match (text("kind"), s.get("blank_kind").and_then(Value::str)) {
            ("sample", _) if time == Some(0.0) => "t0".to_string(),
            ("blank", Some(b)) => format!("blank/{b}"),
            (k, _) => k.to_string(),
        };
        let confirmed = match (time, s.get("time_confirmed")) {
            (None, _) => "",
            (_, Some(Value::Bool(true))) => "yes",
            _ => "no",
        };
        t += &format!(
            "{}\t{role}\t{}\t{}\t{}\t{confirmed}",
            text("file"),
            time.map_or("-".to_string(), |x| x.to_string()),
            text("series"),
            s.get("replicate").and_then(Value::f64).unwrap_or(1.0)
        );
        if hashed {
            t.push('\t');
            t += text("sha256");
        }
        t.push('\n');
    }
    t
}

/// `--out PATH` taken out of `args`: where the answer goes (none: stdout), and the other arguments.
fn out_flag(args: Vec<String>) -> Result<(Option<std::path::PathBuf>, Vec<String>), Outcome> {
    let (mut out, mut rest, mut it) = (None, Vec::new(), args.into_iter());
    while let Some(a) = it.next() {
        if a == "--out" {
            out = Some(
                it.next()
                    .ok_or_else(|| Outcome::fail("--out needs a path"))?
                    .into(),
            );
        } else {
            rest.push(a);
        }
    }
    Ok((out, rest))
}

/// `sample table`: the samples/1 the names propose (or `--text`, a plain table), with the roles and times it chose logged on stderr.
pub(crate) fn run(args: Vec<String>) -> Outcome {
    if crate::cmd::wants_help(&args) {
        let help = crate::cmd::verb_help::of(crate::samples_cmd::HELP, "sample table");
        return Outcome::ok(format!("{help}\n").into_bytes());
    }
    let text = args.iter().any(|a| a == "--text");
    if text && args.iter().any(|a| a == "--json") {
        return Outcome::fail("--text and --json do not go together: --text is a plain table, the default answer is JSON");
    }
    let (out, args) = match out_flag(args) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let rest: Vec<String> = args
        .into_iter()
        .filter(|a| a != "--text" && a != "--json")
        .collect();
    let (words, rest) = match role_flags(rest) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let body = match crate::samples_cmd::table(rest) {
        Ok(b) => b,
        Err(e) => return Outcome::fail(&e),
    };
    let files = match samples::files_of(&body) {
        Ok(f) => f,
        Err(e) => return Outcome::fail_error(&e),
    };
    // the same proposal as `api/samples/propose` (no word) or the `model` op with `roles` (words)
    let (props, uses) = samples::propose_explained_with_words(&files, &words);
    let cs: Vec<_> = props.iter().map(|p| p.sample.clone()).collect();
    let t = samples::to_json(&cs);
    let mut o = crate::emit(if text { text_table(&t) } else { t + "\n" }, &out);
    if o.code != 0 {
        return o;
    }
    // the short marks that could be a role (`dk`, a lone `d`) are listed as evidence, never applied
    o.stderr = unread_levels(&cs)
        + &decisions(&samples::proposals_json(&props), &uses)
        + &samples::short_tokens_lines(&samples::short_tokens_of(&props));
    o
}

/// The body of `roles`: the names (words, `--names FILE` or stdin) and `candidates` with the flag.
pub(crate) fn roles_args(args: Vec<String>) -> Result<String, String> {
    let (mut src, mut cand, mut given) = (None::<String>, false, Vec::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--names" => src = Some(it.next().ok_or("--names needs a file")?),
            "--candidates" => cand = true,
            "--json" => {}
            o if !o.starts_with('-') => given.push(o.to_string()),
            o => return Err(format!("unknown option {o}")),
        }
    }
    if !given.is_empty() && src.is_some() {
        return Err("--names and NAME words do not go together".into());
    }
    // no implicit standard input: a server that reads requests there would wait for them
    if given.is_empty() && src.is_none() {
        return Err("give NAME words or --names FILE|-".into());
    }
    let names = if given.is_empty() {
        crate::argv::names(src.as_deref().unwrap_or("-"))?
    } else {
        given
    };
    Ok(format!(
        "{{\"names\":{},\"candidates\":{cand}}}",
        crate::samples_cmd::list(&names)
    ))
}

/// `sample preview`: the same sources as `roles` (NAME words or `--names FILE|-`), no `--candidates`.
pub(crate) fn preview_args(args: Vec<String>) -> Result<String, String> {
    if args.iter().any(|a| a == "--candidates") {
        return Err("unknown option --candidates".into());
    }
    roles_args(args)
}

#[cfg(test)]
#[path = "samples_role_tests.rs"]
mod role_tests;

#[cfg(test)]
#[path = "samples_table_out_tests.rs"]
mod out_tests;
