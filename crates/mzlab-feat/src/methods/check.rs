//! A methods text written by someone else (the assistant, a person) against the record of the run: `facts` lists what the run set and counted, and
//! `check` finds every number of the text that is not among them (`methods-check/1`, `docs/schemi/methods-check-1.json`). It compares numbers, not
//! sentences: a true number beside the wrong parameter passes, and so does a number written as a word.

use std::collections::{BTreeMap, BTreeSet};

use mzlab_core::error::Result;
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::sortc::SortC;

use super::{methods_text, show, text};

pub const SCHEMA: &str = "methods-check/1";
/// Unknown numbers the answer lists; `unknown_total` counts them all.
const LISTED: usize = 20;
/// Characters around a word that are not part of it.
const EDGE: &[char] = &[
    '(', ')', '[', ']', '{', '}', '`', '"', '\'', '“', '”', '‘', '’', ',', ';', ':', '.', '!', '?',
    '*', '_', '<', '>', '=', '~', '≈', '±', '≤', '≥', '+', '-', '–', '−', '#', '|',
];
/// Characters that join two values in one word (`5-10`, `m/z=200`).
const JOIN: &[char] = &[
    '-', '–', '−', '/', '×', '=', ':', ',', '(', ')', '±', '|', ';', '…',
];

/// `3 sample, 1 blank`: how many times each word occurs.
fn counts(words: impl Iterator<Item = String>) -> String {
    let mut n: BTreeMap<String, usize> = BTreeMap::new();
    for w in words.filter(|w| !w.is_empty()) {
        *n.entry(w).or_default() += 1;
    }
    let list: Vec<String> = n.iter().map(|(w, n)| format!("{n} {w}")).collect();
    list.join(", ")
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).map_or(&[][..], Value::arr)
}

/// The values a step estimated file by file, as their range.
fn by_file(doc: &Value, line: &mut impl FnMut(String)) {
    for s in list(doc, "steps") {
        let Some(Value::Obj(by)) = s.get("by_file") else {
            continue;
        };
        for (name, each) in by {
            let v: Vec<f64> = (each.arr().iter())
                .filter_map(|x| x.get("value").and_then(Value::f64))
                .collect();
            let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            if !v.is_empty() {
                let id = text(s, "instance");
                let n = v.len();
                line(format!(
                    "`{id}` {name}, estimated for each file: {lo} to {hi} ({n} files)"
                ));
            }
        }
    }
}

/// The roles, times and replicates of the `samples/1` of the run.
fn roles(samples: &Value, line: &mut impl FnMut(String)) {
    let all = list(samples, "samples");
    let kinds = counts(all.iter().map(|s| text(s, "kind")));
    if kinds.is_empty() {
        return;
    }
    line(format!("Roles of the {} files: {kinds}", all.len()));
    for (key, what) in [
        ("time_min", "Times (min)"),
        ("concentration", "Concentrations"),
    ] {
        let mut v: Vec<f64> = all.iter().filter_map(|s| s.get(key)?.f64()).collect();
        v.sortc_by(f64::total_cmp);
        v.dedup();
        if !v.is_empty() {
            let v: Vec<String> = v.iter().map(f64::to_string).collect();
            line(format!("{what}: {}", v.join(", ")));
        }
    }
}

/// What a methods text may state: every parameter as `methods_text` lists it, the files by type and role, the lists and the rows at each level. Markdown.
pub fn facts(run: &[u8], samples: Option<&[u8]>) -> Result<String> {
    let style = [("style".to_string(), Value::Str("list".into()))];
    let mut out = methods_text(&style, run)?;
    let doc = parse(run)?;
    let mut line = |s: String| out.push_str(&format!("- {s}\n"));
    line(format!(
        "Files read: {}",
        counts(list(&doc, "inputs").iter().map(|f| text(f, "type")))
    ));
    line(format!("Steps: {}", list(&doc, "steps").len()));
    for l in list(&doc, "lists") {
        line(format!("List: {} ({})", text(l, "name"), text(l, "type")));
    }
    by_file(&doc, &mut line);
    if let Some(s) = samples {
        roles(&parse(s)?, &mut line);
    }
    for (key, what) in [("auto", "automatic"), ("other", "decided or imported")] {
        if let Some(Value::Obj(n)) = doc.get("levels").and_then(|l| l.get(key)) {
            for (level, n) in n {
                line(format!("Rows at level {level}, {what}: {}", show(n)));
            }
        }
    }
    Ok(out)
}

/// The value of a number with an optional unit behind it (`5`, `0.05min`, `10,000`, `1e5`, `20%`), and whether it is a percentage.
fn number(word: &str) -> Option<(f64, bool)> {
    let end = word
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(word.len());
    let (mut digits, mut unit) = word.split_at(end);
    // `1e5`, `1E-3`
    let tail = unit.strip_prefix(['e', 'E']).unwrap_or("");
    let sign = tail.strip_prefix(['+', '-']).unwrap_or(tail);
    if !sign.is_empty() && sign.bytes().all(|b| b.is_ascii_digit()) {
        (digits, unit) = (word, "");
    }
    if !digits.starts_with(|c: char| c.is_ascii_digit()) || unit.contains(|c: char| c.is_numeric())
    {
        return None;
    }
    let groups: Vec<&str> = digits.split(',').collect();
    let grouped = groups.len() == 1
        || groups[0].len() <= 3
            && groups[1..]
                .iter()
                .all(|g| g.split('.').next().is_some_and(|g| g.len() == 3));
    if !grouped {
        return None;
    }
    let value = digits.replace(',', "").parse::<f64>().ok()?;
    Some((value, unit == "%"))
}

/// What the facts allow: the numbers, and the words that hold a digit (versions, hashes, file names) as they are written.
struct Known {
    numbers: Vec<f64>,
    words: BTreeSet<String>,
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split_whitespace()
        .map(|w| w.trim_matches(EDGE))
        .filter(|w| w.contains(|c: char| c.is_numeric()))
}

impl Known {
    fn of(texts: &[String]) -> Known {
        let all: Vec<&str> = texts.iter().flat_map(|t| words(t)).collect();
        Known {
            numbers: all.iter().filter_map(|w| number(w)).map(|n| n.0).collect(),
            words: all.iter().map(|w| w.to_string()).collect(),
        }
    }

    fn has(&self, x: f64) -> bool {
        let near = |n: &f64| (n.abs() - x).abs() <= 1e-9 * x.max(f64::MIN_POSITIVE);
        self.numbers.iter().any(near)
    }

    /// The first part of `word` the run does not know; a part that starts with a letter is a name (MS2, C18).
    fn unknown<'a>(&self, word: &'a str) -> Option<&'a str> {
        let word = word.trim_matches(EDGE);
        if !word.contains(|c: char| c.is_numeric()) || self.words.contains(word) {
            return None;
        }
        if let Some((x, percent)) = number(word) {
            return (!self.has(x) && !(percent && self.has(x / 100.0))).then_some(word);
        }
        if word.contains(JOIN) {
            return word.split(JOIN).find_map(|p| self.unknown(p));
        }
        // `step@2` names a version: it must be one of the run
        let named = word.starts_with(char::is_alphabetic) && !word.contains('@');
        (!named).then_some(word)
    }
}

/// `line` without the marker of a numbered list or heading (`2. `) when it goes on from `last`.
fn unmarked<'a>(line: &'a str, last: &mut usize) -> &'a str {
    let body = line.trim_start_matches(['#', ' ', '\t']);
    let Some((n, rest)) = body.split_once(". ") else {
        return line;
    };
    match n.parse::<usize>() {
        Ok(n) if n == 1 || n == *last + 1 => {
            *last = n;
            rest
        }
        _ => line,
    }
}

/// The `methods-check/1` of `written`, a methods text, against the run record `run` (`run-report/2`) and the `samples/1` of its files.
pub fn check(run: &[u8], samples: Option<&[u8]>, written: &str) -> Result<String> {
    let known = Known::of(&[facts(run, samples)?, methods_text(&[], run)?]);
    let (mut numbers, mut last) = (0, 0);
    let mut unknown: Vec<(&str, &str)> = Vec::new();
    for line in written.lines() {
        for w in words(unmarked(line, &mut last)) {
            numbers += 1;
            unknown.extend(known.unknown(w).map(|u| (u, line.trim())));
        }
    }
    let mut o = Out::default();
    o.raw("{\"schema\":").str(SCHEMA).raw(",\"ok\":");
    o.raw(if unknown.is_empty() { "true" } else { "false" });
    o.raw(",\"numbers\":").int(numbers);
    o.raw(",\"unknown_total\":").int(unknown.len() as i64);
    o.raw(",\"unknown\":[");
    for (i, (value, line)) in unknown.iter().take(LISTED).enumerate() {
        o.raw(if i > 0 { ",{\"value\":" } else { "{\"value\":" })
            .str(value);
        let near: String = line.chars().take(160).collect();
        o.raw(",\"line\":").str(&near).raw("}");
    }
    o.raw("]}");
    Ok(o.0)
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
