//! Sampling times written as a bare `C` and a number (`C0`, `C2`, `C5`: the concentration at that minute). One name says nothing (`C18` is a column, `C5` can be a
//! level), so the whole set decides: names equal but for that number, three different numbers or more, a zero among them, and not the plain count 0, 1, 2, 3.
//! Like every proposal the times are not confirmed, and the user edits them.

use super::time_token::{after_prefix, is_sep, Time};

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
mod tests {
    use crate::samples::{propose, propose_with_roles};

    fn read(names: &[&str]) -> Vec<(String, Option<f64>)> {
        let files: Vec<_> = names
            .iter()
            .map(|n| (n.to_string(), String::new(), String::new()))
            .collect();
        let of = |s: crate::samples::Sample| (s.kind.clone(), s.time_min);
        propose(&files).into_iter().map(of).collect()
    }

    fn untouched(names: &[&str]) {
        for (kind, time) in read(names) {
            assert_eq!((kind.as_str(), time), ("sample", None), "{names:?}");
        }
    }

    #[test]
    fn a_series_with_a_zero_gives_the_times() {
        let got = read(&["C0_Lamp.raw", "C2_Lamp.raw", "C5_Lamp.raw", "C120_Lamp.raw"]);
        let want = [
            ("t0", 0.0),
            ("sample", 2.0),
            ("sample", 5.0),
            ("sample", 120.0),
        ];
        assert_eq!(got, want.map(|(k, t)| (k.to_string(), Some(t))));
        let got = read(&[
            "Lamp_c0.mzML",
            "blank_1.mzML",
            "Lamp_c10.mzML",
            "Lamp_c30.mzML",
        ]);
        assert_eq!(got[0], ("t0".into(), Some(0.0)));
        assert_eq!(got[1], ("blank".into(), None));
        assert_eq!(got[3], ("sample".into(), Some(30.0)));
    }

    #[test]
    fn other_uses_of_the_letter_stay_as_they_are() {
        untouched(&["C5_Lamp.raw"]);
        untouched(&["C0_Lamp.raw", "C5_Lamp.raw"]);
        untouched(&["C2_Lamp.raw", "C5_Lamp.raw", "C10_Lamp.raw"]);
        untouched(&["C0_Lamp.raw", "C1_Lamp.raw", "C2_Lamp.raw", "C3_Lamp.raw"]);
        untouched(&["C18_a.raw", "C18_b.raw", "C8_a.raw", "C0_c.raw"]);
        untouched(&["C0x_Lamp.raw", "C2x_Lamp.raw", "C5x_Lamp.raw"]);
    }

    #[test]
    fn two_series_have_their_names_and_a_written_time_wins() {
        let names = [
            "C0_Lamp", "C5_Lamp", "C9_Lamp", "C0_Sun", "C5_Sun", "C9_Sun",
        ];
        let files = names.map(|n| (n.to_string(), String::new(), String::new()));
        let got = propose(&files);
        assert_ne!(got[0].series, got[3].series);
        assert_eq!(got[0].series, got[2].series);
        let got = read(&["C0_30min.raw", "C2_30min.raw", "C5_30min.raw"]);
        assert!(got.iter().all(|x| x.1 == Some(30.0)), "{got:?}");
    }

    #[test]
    fn the_role_of_the_user_wins() {
        let files = ["C0_Lamp", "C2_Lamp", "C5_Lamp"]
            .map(|n| (n.to_string(), String::new(), String::new()));
        let got = propose_with_roles(&files, &["sample", "", "blank"]);
        assert_eq!(
            (got[0].sample.role(), got[0].sample.time_min),
            ("sample", None)
        );
        assert_eq!(got[1].sample.time_min, Some(2.0));
        assert_eq!(got[2].sample.role(), "blank");
    }
}
