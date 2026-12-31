//! The checks of `validate` that compare the files of one experiment with each other: instrument, method and m/z range as their headers say them
//! (`file_data`, filled by `from_file`), and the units of the concentrations. The value most files share is the reference (the first one on a tie)
//! and each file that departs from it gets the finding, so a table can mark the row. What a file does not say is never a difference.

use super::validate::Warning;
use super::{conc_in, Sample};

/// The files whose value is not the `same` as the one most files have; the first of the values wins a tie.
fn odd<T>(values: &[(usize, T)], same: impl Fn(&T, &T) -> bool) -> Vec<usize> {
    let Some((_, first)) = values.first() else {
        return Vec::new();
    };
    if values.iter().all(|(_, v)| same(first, v)) {
        return Vec::new();
    }
    let (mut best, mut most) = (first, 0);
    for (_, a) in values {
        let n = values.iter().filter(|(_, b)| same(a, b)).count();
        if n > most {
            (best, most) = (a, n);
        }
    }
    let differs = values.iter().filter(|(_, v)| !same(best, v));
    differs.map(|(i, _)| *i).collect()
}

/// The name of a method without its folder, in lower case: the same method is read from another path on another computer.
pub fn method_name(m: &str) -> String {
    let name = m.rsplit(['/', '\\']).next().unwrap_or(m);
    name.trim().to_lowercase()
}

/// Two m/z ranges measure the same ions when they share at least half of the wider one.
fn overlaps(a: &(f64, f64), b: &(f64, f64)) -> bool {
    let shared = a.1.min(b.1) - a.0.max(b.0);
    shared >= 0.0 && shared * 2.0 >= (a.1 - a.0).max(b.1 - b.0)
}

/// The sets of files to compare: each experiment, with the files that name none (they are shared by all).
fn experiments(cs: &[Sample]) -> Vec<Vec<usize>> {
    let mut ids: Vec<&str> = Vec::new();
    for c in cs {
        let id = c.experiment_id.as_str();
        if !id.is_empty() && !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        ids.push("");
    }
    let takes = |id: &str, c: &Sample| c.experiment_id.is_empty() || c.experiment_id == id;
    ids.iter()
        .map(|id| (0..cs.len()).filter(|&i| takes(id, &cs[i])).collect())
        .collect()
}

/// `instrumentMixed`, `methodMixed`, `rangeMixed` (samples, time zeros, blanks and dark controls of one polarity) and `concUnitMixed` (every file
/// with a concentration), all warnings on the file, with the field in `column`.
pub(super) fn checks(out: &mut Vec<Warning>, cs: &[Sample]) {
    let mut found: Vec<(usize, &'static str, &'static str)> = Vec::new();
    let mut add = |code, column, files: Vec<usize>| {
        for i in files {
            if !found.contains(&(i, code, column)) {
                found.push((i, code, column));
            }
        }
    };
    for set in experiments(cs) {
        for polarity in [Some(1), Some(-1), None] {
            let files: Vec<_> = set
                .iter()
                .filter(|&&i| cs[i].polarity == polarity)
                .filter(|&&i| matches!(cs[i].role(), "sample" | "t0" | "blank" | "dark"))
                .filter_map(|&i| Some((i, cs[i].file_data.as_ref()?)))
                .collect();
            let text = |of: &dyn Fn(&super::FileData) -> String| -> Vec<(usize, String)> {
                let all = files.iter().map(|(i, d)| (*i, of(d)));
                all.filter(|(_, t)| !t.is_empty()).collect()
            };
            let instruments = text(&|d| d.instrument.trim().to_lowercase());
            add(
                "instrumentMixed",
                "instrument",
                odd(&instruments, |a, b| a == b),
            );
            let methods = text(&|d| method_name(&d.method));
            add("methodMixed", "method", odd(&methods, |a, b| a == b));
            let ranges: Vec<_> = files
                .iter()
                .filter_map(|(i, d)| Some((*i, d.mz?)))
                .collect();
            add("rangeMixed", "mz", odd(&ranges, overlaps));
        }
        let with_conc = set.iter().filter(|&&i| cs[i].conc.is_some());
        let units: Vec<_> = with_conc
            .map(|&i| (i, cs[i].conc_unit().unwrap_or("")))
            .collect();
        let comparable = |a: &&str, b: &&str| a == b || conc_in(1.0, a, b).is_some();
        add(
            "concUnitMixed",
            "concentration_unit",
            odd(&units, comparable),
        );
    }
    crate::sortc::slice_by(&mut found, |a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    for (i, code, column) in found {
        out.push(Warning {
            code,
            severity: "warning",
            file: Some(i),
            series: cs[i].series.clone(),
            column: column.to_string(),
            experiment: cs[i].experiment_id.clone(),
            reactor: cs[i].reactor_id.clone(),
        });
    }
}
