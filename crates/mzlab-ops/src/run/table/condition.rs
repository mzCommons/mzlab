//! The condition of each file of a table, for what averages the replicates: two series of one time are two conditions, never replicates of one.

use mzlab_core::error::Result;
use mzlab_feat::samples::Sample;

/// Adds to the `group` of each sample (its role, empty for a sample) the series of the file: `UV`, `t0, UV`. A list without series is as before.
/// `MAT-COND`, the group of a series in one matrix, takes the place of the series; no other group does (a class of an imported table can hold the time).
pub(super) fn name(s: &mut [Sample], samples_json: &str) -> Result<()> {
    let list = mzlab_core::samples::from_json(samples_json.as_bytes())?;
    for x in s {
        let Some(c) = list.iter().find(|c| c.file == x.file) else {
            continue;
        };
        if !c.series.is_empty() {
            x.group += if x.group.is_empty() { "" } else { ", " };
            x.group += if c.group.ends_with(&c.series) {
                &c.group
            } else {
                &c.series
            };
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mzlab_core::samples::{to_json, Sample as Listed};

    #[test]
    fn two_series_are_two_conditions() {
        let files = [
            ("blank", "blank", "", ""),
            ("uv0", "t0", "UV", ""),
            ("uv2", "sample", "UV", ""),
            ("ti2", "sample", "TiO2", ""),
            ("tw", "sample", "UV", "TW-UV"),
            ("class", "sample", "UV", "UV 2 h"),
            ("alone", "sample", "", "dose 1"),
        ];
        let list: Vec<Listed> = (1..)
            .zip(files)
            .map(|(n, (file, kind, series, group))| {
                let mut c = Listed::new(file, "", n);
                c.kind = kind.into();
                c.series = series.into();
                c.group = group.into();
                c
            })
            .collect();
        let text = to_json(&list);
        let mut s = mzlab_feat::samples::from_json(text.as_bytes()).unwrap();
        name(&mut s, &text).unwrap();
        let got: Vec<&str> = s.iter().map(|x| x.group.as_str()).collect();
        assert_eq!(got, ["blank", "t0, UV", "UV", "TiO2", "TW-UV", "UV", ""]);
    }
}
