//! What a result may carry at each `--share` level. `none`: counts, sizes and hashes only. `summary`: the document itself when it is small
//! (32 KB, strings under 300 characters), else its counts and the first rows. `tables`: the document up to 4 MB. A string from a file name
//! or a cell is capped; the metadata of every result says it is data.

use mzlab_core::budget::sha256_hex;
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{int, text, write, Obj};

use super::Share;

pub(crate) const SUMMARY_CAP: usize = 32 * 1024;
pub(crate) const TABLES_CAP: usize = 4 * 1024 * 1024;
pub(crate) const HEAD_ROWS: usize = 10;
const STR_CAP: usize = 300;

fn cap_str(s: &str) -> String {
    cap_to(s, STR_CAP)
}

fn cap_to(s: &str, cap: usize) -> String {
    if s.chars().count() <= cap {
        return s.to_string();
    }
    let mut t: String = s.chars().take(cap).collect();
    t.push('…');
    t
}

fn capped(v: &Value) -> Value {
    match v {
        Value::Str(s) => Value::Str(cap_str(s)),
        Value::Arr(a) => Value::Arr(a.iter().map(capped).collect()),
        Value::Obj(o) => Value::Obj(o.iter().map(|(k, v)| (k.clone(), capped(v))).collect()),
        other => other.clone(),
    }
}

fn has_long_string(v: &Value) -> bool {
    match v {
        Value::Str(s) => s.chars().count() > STR_CAP,
        Value::Arr(a) => a.iter().any(has_long_string),
        Value::Obj(o) => o.iter().any(|(_, v)| has_long_string(v)),
        _ => false,
    }
}

/// The counts of a document, and at `summary` its scalars and the first rows of every list. `cut` is the number of rows kept when the
/// document had to be cut below `rows` to fit the cap: the digest then says so and how to get the rest.
fn digest(doc: &Value, share: Share, bytes: usize, sha: &str, rows: usize, cut: bool) -> String {
    let schema = doc.get("schema").and_then(|s| s.str()).unwrap_or("json");
    let (mut counts, mut scalars, mut head) = (Obj::new(), Obj::new(), Obj::new());
    // a document that is a bare list counts as one member, `items`
    let whole = [("items".to_string(), doc.clone())];
    let members = if matches!(doc, Value::Arr(_)) {
        &whole[..]
    } else {
        doc.entries()
    };
    for (k, v) in members {
        match v {
            Value::Arr(a) => {
                counts.set(k, int(a.len() as i64));
                head.set(k, Value::Arr(a.iter().take(rows).map(capped).collect()));
            }
            Value::Obj(o) => counts.set(k, int(o.len() as i64)),
            Value::Str(_) if share == Share::None => {}
            other => scalars.set(k, capped(other)),
        }
    }
    let mut d = Obj::new()
        .put("digest", Value::Bool(true))
        .put("of", text(schema))
        .put("bytes", int(bytes as i64))
        .put("sha256", text(sha))
        .put("counts", counts.done())
        .put("scalars", scalars.done());
    if share != Share::None {
        d.set("head", head.done());
    }
    if cut {
        d.set(
            "truncated",
            Obj::new()
                .put("head_rows", int(rows as i64))
                .put("why", text("the rows of this document are too long for the summary cap (32 KB)"))
                .put(
                    "more",
                    text("narrow the call (an id, a window, fewer files), write it with --out and read_output, or start the server with --share tables"),
                )
                .done(),
        );
    }
    write(&d.done())
}

/// A digest that fits `cap`: the first rows of every list, halved until it does (a list of 4 KB rows is 40 KB at ten).
fn digest_within(
    doc: &Value,
    share: Share,
    bytes: usize,
    sha: &str,
    rows: usize,
    cap: usize,
) -> String {
    let first = digest(doc, share, bytes, sha, rows, false);
    if share != Share::Summary || first.len() <= cap {
        return first;
    }
    let mut n = rows;
    loop {
        n /= 2;
        let d = digest(doc, share, bytes, sha, n, true);
        if d.len() <= cap || n == 0 {
            return d;
        }
    }
}

/// The same for text that is not JSON (a CSV): lines instead of members.
fn text_digest(body: &str, share: Share, bytes: usize, sha: &str, rows: usize) -> String {
    let mut d = Obj::new()
        .put("digest", Value::Bool(true))
        .put("of", text("text"))
        .put("bytes", int(bytes as i64))
        .put("sha256", text(sha))
        .put("lines", int(body.lines().count() as i64));
    if share != Share::None {
        let head = body.lines().take(rows + 1).map(|l| text(&cap_str(l)));
        d.set("head", Value::Arr(head.collect()));
    }
    write(&d.done())
}

/// `body` (what a command wrote) at the level `share`.
pub(crate) fn filter(share: Share, body: &[u8]) -> String {
    filter_rows(share, body, HEAD_ROWS)
}

/// What an agent learns the tools from (`commands`, `schema`, a `--help`): mzLab's own text, no name and no number of the user's files, so every
/// level gets it whole up to the summary cap, long strings included; a larger one is the digest of the level, with how to ask for a part.
pub(crate) fn own(share: Share, body: &[u8]) -> String {
    const PART: &str = "ask for a part: a name in args, or the flag find, id or compact";
    if share == Share::Tables {
        return filter(share, body);
    }
    if body.len() <= SUMMARY_CAP {
        return String::from_utf8_lossy(body).trim_end().to_string();
    }
    let Ok(doc) = parse(body) else {
        return filter(share, body);
    };
    let (sha, cap) = (sha256_hex(body), SUMMARY_CAP - 2 * PART.len());
    let d = digest_within(&doc, share, body.len(), &sha, HEAD_ROWS, cap);
    format!("{},\"part\":{}}}", &d[..d.len() - 1], write(&text(PART)))
}

pub(crate) fn filter_rows(share: Share, body: &[u8], rows: usize) -> String {
    let (bytes, sha) = (body.len(), sha256_hex(body));
    let shown = String::from_utf8_lossy(body);
    let doc = parse(body).ok();
    // a failure says what it is at every level: the key and its parameters, strings capped
    let error = doc
        .as_ref()
        .is_some_and(|d| d.get("schema").and_then(|s| s.str()) == Some("error/1"));
    let cap = match share {
        Share::None => 0,
        Share::Summary => SUMMARY_CAP,
        Share::Tables => TABLES_CAP,
    };
    match &doc {
        Some(d) if error => write(&capped(d)),
        Some(d) if bytes <= cap && (share == Share::Tables || !has_long_string(d)) => {
            shown.trim_end().to_string()
        }
        Some(d) => digest_within(d, share, bytes, &sha, rows, SUMMARY_CAP),
        None if bytes <= cap && body.len() <= TABLES_CAP => shown.trim_end().to_string(),
        None => text_digest(&shown, share, bytes, &sha, rows),
    }
}

/// The lines a command said beside its answer. They name files and carry their numbers, so `none` gets only how many there are; the other levels get
/// them capped, the first `NOTE_LINES`.
pub(crate) fn notes(share: Share, lines: &[String]) -> Option<String> {
    const NOTE_LINES: usize = 20;
    const NOTE_CAP: usize = 600;
    if lines.is_empty() {
        return None;
    }
    if share == Share::None {
        return Some(format!(
            "{} warnings, notes or hints not shown at this sharing level",
            lines.len()
        ));
    }
    let mut out: Vec<String> = lines
        .iter()
        .take(NOTE_LINES)
        .map(|l| cap_to(l, NOTE_CAP))
        .collect();
    if lines.len() > NOTE_LINES {
        out.push(format!("… and {} more", lines.len() - NOTE_LINES));
    }
    Some(out.join("\n"))
}
