//! Injections of one sample: only when the table says it (mzTab-M, `assay[n]-sample_ref`), never from the names of the files.

use super::super::model::Table;
use super::Cell;

/// `(the sample the table names, its injections as positions in the samples)`, two or more each.
pub(super) type Groups = Vec<(String, Vec<usize>)>;

pub(super) fn groups(t: &Table, samples: &[String]) -> Groups {
    let mut out: Groups = Vec::new();
    for (name, info) in &t.about {
        let Some(k) = samples.iter().position(|s| s == name) else {
            continue;
        };
        if info.sample.is_empty() {
            continue;
        }
        match out.iter_mut().find(|g| g.0 == info.sample) {
            Some(g) => g.1.push(k),
            None => out.push((info.sample.clone(), vec![k])),
        }
    }
    out.retain(|g| g.1.len() > 1);
    out
}

/// The sample standard deviation of the values over the injections of each sample, percent of their mean: the spread of one injection.
pub(super) fn spread(groups: &Groups, values: &[Cell]) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    for (_, at) in groups {
        let v: Vec<f64> = at.iter().filter_map(|&k| values[k].ok()).collect();
        if v.len() < 2 {
            continue;
        }
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (v.len() - 1) as f64;
        at.iter()
            .for_each(|&k| out[k] = Some(100.0 * var.sqrt() / mean));
    }
    out
}
