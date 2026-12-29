//! Sampling times written as bare numbers (`C0`, `C2`, `C5`; `Lamp_0`, `Lamp_10`), however the rest of the name goes on. One name says nothing (`C18` is a column,
//! `C5` can be a level), so the whole set decides: the same text before the number and the same letters after it, three different numbers or more, a zero
//! among them, and not the plain count 0, 1, 2, 3. A name with more text after the number (a copy, a new run) then takes its time from the same place.
//! No list of the marks people add is kept. Like every proposal the times are not confirmed, and the user edits them.

use super::time_token::{after_prefix, is_sep, Time};

/// A double separator distinguishes the explicit zero marker from column labels.
pub(super) fn double_zero(s: &[char]) -> Option<Time> {
    let start = after_prefix(s).find(|&i| s[i..].starts_with(&['c', '0', '_', '_']))?;
    Some(Time {
        value: 0.0,
        unit: "min",
        start,
        end: start + 2,
    })
}

/// Words right before a number that count files or places, never minutes.
const COUNTERS: [&str; 14] = [
    "run",
    "inj",
    "injection",
    "rep",
    "repl",
    "replicate",
    "vial",
    "well",
    "plate",
    "batch",
    "lot",
    "pos",
    "ph",
    "mz",
];
/// Words right after a number that make it an amount, never minutes.
const AMOUNTS: [&str; 11] = [
    "ppm", "ppb", "ppt", "ug", "µg", "mg", "ng", "um", "µm", "mm", "nm",
];

/// A number of a stem that can be a time, and the text around it.
struct Number {
    /// The place of its file in the list.
    file: usize,
    /// The span of the time in the stem: the number with a one-letter mark before it (`c5`).
    start: usize,
    end: usize,
    value: u32,
    /// The text before the number with every other number as `#`, and the letters after it.
    before: String,
    after: String,
    /// The stem without the time: what names the series.
    rest: String,
}

/// The last word of `s`.
fn word_before(s: &[char]) -> String {
    let w = s.split(|c| !c.is_alphabetic()).rfind(|w| !w.is_empty());
    w.map_or_else(String::new, |w| w.iter().collect())
}

/// The word that follows at once, past the separators: the unit of a number.
fn unit_after(s: &[char]) -> String {
    let word = s.iter().skip_while(|&&c| is_sep(c));
    word.take_while(|c| c.is_alphabetic()).collect()
}

fn numbers(file: usize, s: &[char], out: &mut Vec<Number>) {
    let digit = |i: usize| s.get(i).is_some_and(char::is_ascii_digit);
    let point = |i: usize| matches!(s.get(i), Some('.' | ','));
    let mut i = 0;
    while i < s.len() {
        if !digit(i) {
            i += 1;
            continue;
        }
        let from = i;
        while digit(i) {
            i += 1;
        }
        let ends = s
            .get(i)
            .is_none_or(|&c| is_sep(c) || matches!(c, '(' | ')'));
        // a part of a decimal number (`0.5`, `7,5`) is not read
        let decimal =
            (point(i) && digit(i + 1)) || (from >= 2 && point(from - 1) && digit(from - 2));
        if !ends || decimal || i - from > 4 {
            continue;
        }
        let counter = word_before(&s[..from]);
        if COUNTERS.contains(&counter.as_str()) || AMOUNTS.contains(&unit_after(&s[i..]).as_str()) {
            continue;
        }
        let mark =
            from >= 1 && s[from - 1].is_alphabetic() && (from == 1 || !s[from - 2].is_alphabetic());
        let start = from - usize::from(mark);
        let mut before = String::new();
        for &c in &s[..from] {
            if !c.is_ascii_digit() {
                before.push(c);
            } else if !before.ends_with('#') {
                before.push('#');
            }
        }
        let text: String = s[from..i].iter().collect();
        let Ok(value) = text.parse() else { continue };
        out.push(Number {
            file,
            start,
            end: i,
            value,
            before,
            after: s[i..].iter().filter(|c| c.is_alphabetic()).collect(),
            rest: s[..start]
                .iter()
                .chain(&s[i..])
                .collect::<String>()
                .trim_matches(is_sep)
                .to_string(),
        });
    }
}

/// Three different numbers or more, a zero among them, and not the plain count.
fn is_series<'a>(set: impl Iterator<Item = &'a Number>) -> Option<usize> {
    let mut seen: Vec<u32> = Vec::new();
    for n in set {
        if !seen.contains(&n.value) {
            seen.push(n.value);
        }
    }
    let top = seen.iter().max().map_or(0, |&m| m as usize);
    (seen.len() >= 3 && seen.contains(&0) && top + 1 != seen.len()).then_some(seen.len())
}

/// Whether a name outside a series has its number in the same place: the text before ends the same way and the letters after hold those of the series.
fn same_place(n: &Number, before: &str, after: &str) -> bool {
    let start = n.before == before
        || (!before.is_empty()
            && n.before
                .strip_suffix(before)
                .is_some_and(|more| more.ends_with(is_sep)));
    let end = if after.is_empty() {
        n.after.is_empty()
    } else {
        n.after.contains(after)
    };
    start && end
}

/// The time of each stem (None: a name to leave alone) that is part of such a set, in minutes, with the rest of its name: what names the series.
pub(super) fn letter_times(stems: &[Option<Vec<char>>]) -> Vec<Option<(Time, String)>> {
    let mut all = Vec::new();
    for (i, s) in stems.iter().enumerate() {
        if let Some(s) = s {
            numbers(i, s, &mut all);
        }
    }
    let mut sets: Vec<(&str, &str, Vec<&Number>)> = Vec::new();
    for n in &all {
        match sets.iter_mut().find(|x| x.0 == n.before && x.1 == n.after) {
            Some(x) => x.2.push(n),
            None => sets.push((&n.before, &n.after, vec![n])),
        }
    }
    // the set with the most different times speaks first
    let mut series: Vec<_> = sets
        .iter()
        .filter_map(|x| is_series(x.2.iter().copied()).map(|len| (len, x)))
        .collect();
    crate::sortc::slice_by_key(&mut series, |x| usize::MAX - x.0);
    let mut out: Vec<Option<(Time, String)>> = stems.iter().map(|_| None).collect();
    for (_, (before, after, set)) in series {
        let joined = all.iter().filter(|n| {
            !(n.before == *before && n.after == *after) && same_place(n, before, after)
        });
        let members: Vec<&Number> = set.iter().copied().chain(joined).collect();
        // two experiments with a zero each stay apart; anything else (copies, repeats) is one series under the shortest name
        let own = |rest: &str| is_series(members.iter().copied().filter(|n| n.rest == rest));
        let shortest = members
            .iter()
            .map(|n| n.rest.as_str())
            .min_by_key(|r| (own(r).is_none(), r.len()))
            .unwrap_or_default()
            .to_string();
        for n in &members {
            if out[n.file].is_some() {
                continue;
            }
            let time = Time {
                value: f64::from(n.value),
                unit: "min",
                start: n.start,
                end: n.end,
            };
            let name = if own(&n.rest).is_some() {
                n.rest.clone()
            } else {
                shortest.clone()
            };
            out[n.file] = Some((time, name));
        }
    }
    out
}

#[cfg(test)]
#[path = "letter_times_tests.rs"]
mod tests;
