//! The replicate rule for the products the table misses (#9990): which files of a group are replicates of one treated point and which are controls,
//! written as the two glob lists `quant.targets` reads (`replicates`, `replicate_groups`, `blank_pattern`). Nothing is written when no point has two
//! treated files or no file can serve as a control, so a study without replicates plans as before.

use crate::samples::{per_tp, Sample};

/// The glob of one file: its name without the extension, then any extension (the name `quant.targets` sees may be the index of the file).
/// `None` when the name holds a character a glob or the lists give another meaning.
fn glob_of(file: &str) -> Option<String> {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    (!stem.is_empty() && !stem.contains(['*', '?', ',', ';', '[', ']']))
        .then(|| format!("{stem}.*"))
}

fn list(files: &[usize], samples: &[Sample]) -> Option<String> {
    let globs: Option<Vec<String>> = files.iter().map(|&i| glob_of(&samples[i].file)).collect();
    globs.map(|g| g.join(","))
}

/// The parameters of `quant.targets` for the group, or none: the controls (time zero, blank, dark) and one `;` part per treated point
/// (series and time) with two files or more.
/// The parameters written for `tpq`: name and value.
pub(super) type Rep = Vec<(&'static str, String)>;

pub(super) fn params(samples: &[Sample]) -> Rep {
    let p = per_tp(samples);
    let controls: Vec<usize> = [&p.t0, &p.blank, &p.dark]
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let mut points: Vec<((&str, u64), Vec<usize>)> = Vec::new();
    for &i in &p.treated {
        let key = (
            samples[i].series.as_str(),
            samples[i].time_min.map_or(0, f64::to_bits),
        );
        match points.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(i),
            None => points.push((key, vec![i])),
        }
    }
    points.retain(|(_, v)| v.len() > 1);
    let parts: Option<Vec<String>> = points.iter().map(|(_, v)| list(v, samples)).collect();
    match (list(&controls, samples), parts) {
        (Some(blank), Some(parts)) if !controls.is_empty() && !parts.is_empty() => vec![
            ("replicates", "true".to_string()),
            ("blank_pattern", blank),
            ("replicate_groups", parts.join(";")),
        ],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(file: &str, kind: &str, minutes: Option<f64>) -> Sample {
        let mut x = Sample::new(file, "", 1);
        x.kind = kind.into();
        x.set_time(minutes, "min");
        x
    }

    #[test]
    fn replicates_of_a_point_and_the_controls_become_the_lists() {
        let list = [
            s("a1.mzML", "sample", Some(60.0)),
            s("a2.mzML", "sample", Some(60.0)),
            s("b1.mzML", "sample", Some(120.0)),
            s("z.mzML", "blank", None),
            s("t0.mzML", "sample", Some(0.0)),
        ];
        let p = params(&list);
        assert_eq!(p.len(), 3);
        assert_eq!(p[1], ("blank_pattern", "t0.*,z.*".to_string()));
        assert_eq!(p[2], ("replicate_groups", "a1.*,a2.*".to_string()));
    }

    #[test]
    fn no_replicates_no_controls_or_a_glob_character_plan_nothing() {
        assert!(params(&[
            s("a.mzML", "sample", Some(60.0)),
            s("z.mzML", "blank", None)
        ])
        .is_empty());
        assert!(params(&[
            s("a1.mzML", "sample", Some(60.0)),
            s("a2.mzML", "sample", Some(60.0))
        ])
        .is_empty());
        let odd = [
            s("a*1.mzML", "sample", Some(60.0)),
            s("a2.mzML", "sample", Some(60.0)),
            s("z.mzML", "blank", None),
        ];
        assert!(params(&odd).is_empty());
    }
}
