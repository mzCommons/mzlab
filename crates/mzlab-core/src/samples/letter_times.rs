//! Sampling times written as a bare `C` and a number (`C0`, `C2`, `C5`: the concentration at that minute). One name says nothing (`C18` is a column, `C5` can be a
//! level), so the whole set decides: names equal but for that number, three different numbers or more, a zero among them, and not the plain count 0, 1, 2, 3.
//! Like every proposal the times are not confirmed, and the user edits them.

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

/// The first `c<digits>` token of a stem (lower case): where it starts and ends, and its number.
fn token(s: &[char]) -> Option<(usize, usize, u32)> {
    after_prefix(s)
        .filter(|&p| s.get(p) == Some(&'c'))
        .find_map(|p| {
            let n = s[p + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            let end = p + 1 + n;
            let ends = s
                .get(end)
                .is_none_or(|&c| is_sep(c) || matches!(c, '(' | ')'));
            let text: String = s[p + 1..end].iter().collect();
            text.parse()
                .ok()
                .filter(|_| ends && n <= 4)
                .map(|v| (p, end, v))
        })
}

/// One file of a set: its place in the list, where its token starts and ends, and its number.
type Found = (usize, usize, usize, u32);

/// The time of each stem (None: a name to leave alone) that is part of such a set, in minutes, with the rest of its name: what names the series.
pub(super) fn letter_times(stems: &[Option<Vec<char>>]) -> Vec<Option<(Time, String)>> {
    let mut sets: Vec<(String, Vec<Found>)> = Vec::new();
    for (i, s) in stems.iter().enumerate() {
        let Some((s, (start, end, v))) = s.as_ref().and_then(|s| Some((s, token(s)?))) else {
            continue;
        };
        let rest: String = s[..start].iter().chain(&s[end..]).collect();
        match sets.iter_mut().find(|x| x.0 == rest) {
            Some(x) => x.1.push((i, start, end, v)),
            None => sets.push((rest, vec![(i, start, end, v)])),
        }
    }
    let mut out: Vec<_> = stems.iter().map(|_| None).collect();
    for (rest, files) in sets {
        let mut seen: Vec<u32> = Vec::new();
        for f in &files {
            if !seen.contains(&f.3) {
                seen.push(f.3);
            }
        }
        let top = seen.iter().max().map_or(0, |&m| m as usize);
        if seen.len() < 3 || !seen.contains(&0) || top + 1 == seen.len() {
            continue;
        }
        for (i, start, end, v) in files {
            let time = Time {
                value: f64::from(v),
                unit: "min",
                start,
                end,
            };
            out[i] = Some((time, rest.trim_matches(is_sep).to_string()));
        }
    }
    out
}

#[cfg(test)]
#[path = "letter_times_tests.rs"]
mod tests;
