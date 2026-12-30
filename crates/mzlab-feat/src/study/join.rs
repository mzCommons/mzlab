//! The join: every value goes to the sample ID the sheet gives it. A sample whose lines disagree on subject, group or time is left out and said;
//! IDs that differ only in case or punctuation are never joined; batch against group is judged table by table.

use std::collections::{BTreeMap, BTreeSet};

use super::bad;
use super::read::{unit, Row, Sheet, Table};
use mzlab_core::error::Result;

#[derive(Debug, Clone, Default)]
pub struct Sample {
    pub id: String,
    pub subject: String,
    pub group: String,
    pub time: String,
    /// The batch of each layer ("" = not given; `A+B` when its injections are of two batches).
    pub batch: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Feature {
    pub id: String,
    pub name: String,
    pub unit: String,
    pub confidence: String,
    /// One value per sample; replicates of one sample in one table are averaged.
    pub values: Vec<Option<f64>>,
    pub replicates: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct Layer {
    pub table: Table,
    /// Which samples the table measures.
    pub has: Vec<bool>,
    pub features: Vec<Feature>,
    /// `none`, `partial`, `complete`, or `unknown` (no batch or no group given), with Cramer's V.
    pub confounding: (&'static str, Option<f64>),
    pub batches: usize,
}

#[derive(Debug, Clone)]
pub struct Joined {
    pub samples: Vec<Sample>,
    pub layers: Vec<Layer>,
    pub conflicts: Vec<(String, &'static str)>,
    /// IDs that look the same and are not: joined by nobody.
    pub near: Vec<Vec<String>>,
    pub unused: Vec<(String, String)>,
    pub absent_layers: Vec<String>,
    pub sheet_sha256: String,
}

fn samples_of(sheet: &Sheet) -> (Vec<Sample>, Vec<(String, &'static str)>) {
    let mut order: Vec<String> = Vec::new();
    let mut by: BTreeMap<&str, Sample> = BTreeMap::new();
    let mut conflicts: BTreeSet<(String, &'static str)> = BTreeSet::new();
    for r in &sheet.rows {
        let s = by.entry(&r.sample).or_insert_with(|| {
            order.push(r.sample.clone());
            Sample {
                id: r.sample.clone(),
                ..Sample::default()
            }
        });
        for (have, new, field) in [
            (&mut s.subject, &r.subject, "subject_id"),
            (&mut s.group, &r.group, "group"),
            (&mut s.time, &r.time, "time"),
        ] {
            if have.is_empty() {
                have.clone_from(new);
            } else if !new.is_empty() && have != new {
                conflicts.insert((r.sample.clone(), field));
            }
        }
    }
    let out = order
        .iter()
        .filter(|id| !conflicts.iter().any(|c| &&c.0 == id))
        .filter_map(|id| by.remove(id.as_str()))
        .collect();
    (out, conflicts.into_iter().collect())
}

fn near_ids(sheet: &Sheet) -> Vec<Vec<String>> {
    let mut by: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for r in &sheet.rows {
        let key: String = r
            .sample
            .chars()
            .filter(|c| !matches!(c, ' ' | '_' | '-' | '.'))
            .flat_map(char::to_lowercase)
            .collect();
        by.entry(key).or_default().insert(&r.sample);
    }
    by.into_values()
        .filter(|v| v.len() > 1)
        .map(|v| v.into_iter().map(String::from).collect())
        .collect()
}

/// Batch against group over the samples of one table.
fn confounding(pairs: &[(&str, &str)]) -> (&'static str, Option<f64>) {
    let known: Vec<_> = pairs
        .iter()
        .filter(|p| !p.0.is_empty() && !p.1.is_empty())
        .collect();
    let batches: BTreeSet<_> = known.iter().map(|p| p.0).collect();
    let groups: BTreeSet<_> = known.iter().map(|p| p.1).collect();
    if batches.is_empty() || groups.len() < 2 {
        return ("unknown", None);
    }
    if batches.len() < 2 {
        return ("none", Some(0.0));
    }
    let n = known.len() as f64;
    let mut chi = -n;
    for b in &batches {
        let rows = known.iter().filter(|p| p.0 == *b).count() as f64;
        for g in &groups {
            let cols = known.iter().filter(|p| p.1 == *g).count() as f64;
            let cell = known.iter().filter(|p| p.0 == *b && p.1 == *g).count() as f64;
            chi += n * cell * cell / (rows * cols);
        }
    }
    let v = libm::sqrt((chi / (n * (batches.len().min(groups.len()) - 1) as f64)).clamp(0.0, 1.0));
    let pure = batches.iter().all(|b| {
        known
            .iter()
            .filter(|p| p.0 == *b)
            .map(|p| p.1)
            .collect::<BTreeSet<_>>()
            .len()
            == 1
    });
    let kind = if pure {
        "complete"
    } else if v > 1e-9 {
        "partial"
    } else {
        "none"
    };
    (kind, Some(v))
}

/// The mean of the replicates of one sample, the same in any order of the sheet (#9947): the values are sorted, added exactly (Shewchuk's partials, as
/// Python's `fsum`) and, when huge, scaled down by a power of two so that the sum stays finite.
fn mean(values: &mut [f64]) -> Option<f64> {
    crate::sortc::by(values, |a, b| a.total_cmp(b));
    let (&low, &high) = (values.first()?, values.last()?);
    if low == high {
        return Some(low);
    }
    let scale = if low.abs().max(high.abs()) > 1e300 {
        TWO_POW_64
    } else {
        1.0
    };
    let mut partials: Vec<f64> = Vec::new();
    for &value in values.iter() {
        let (mut x, mut kept) = (value / scale, 0);
        for j in 0..partials.len() {
            let mut y = partials[j];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let high = x + y;
            let low = y - (high - x);
            if low != 0.0 {
                partials[kept] = low;
                kept += 1;
            }
            x = high;
        }
        partials.truncate(kept);
        partials.push(x);
    }
    let sum: f64 = partials.iter().sum();
    Some(sum / values.len() as f64 * scale)
}

const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;

fn layer(mut table: Table, sheet: &Sheet, samples: &mut [Sample], at: usize) -> Layer {
    let rows: Vec<Option<(&Row, usize)>> = table
        .columns
        .iter()
        .map(|c| {
            let row = sheet
                .rows
                .iter()
                .find(|r| r.layer == table.layer && &r.column == c)?;
            let i = samples.iter().position(|s| s.id == row.sample)?;
            Some((row, i))
        })
        .collect();
    let mut batches: Vec<BTreeSet<&str>> = vec![BTreeSet::new(); samples.len()];
    let mut has = vec![false; samples.len()];
    for (row, i) in rows.iter().flatten() {
        has[*i] = true;
        if !row.batch.is_empty() {
            batches[*i].insert(&row.batch);
        }
    }
    for (s, b) in samples.iter_mut().zip(&batches) {
        s.batch[at] = b.iter().copied().collect::<Vec<_>>().join("+");
    }
    let features = std::mem::take(&mut table.features)
        .into_iter()
        .map(|f| {
            let mut cells = vec![Vec::new(); samples.len()];
            let mut units = BTreeSet::new();
            for (k, row) in rows.iter().enumerate() {
                let (Some((row, i)), Some(v)) = (row, f.values[k]) else {
                    continue;
                };
                cells[*i].push(v);
                units.insert(unit(row, &f));
            }
            let unit = match units.len() {
                0 => f.unit.clone(),
                1 => units.into_iter().next().unwrap_or_default(),
                _ => "mixed".to_string(),
            };
            let replicates = cells.iter().map(|v| v.len() as u32).collect();
            Feature {
                values: cells.iter_mut().map(|v| mean(v)).collect(),
                replicates,
                id: f.id,
                name: f.name,
                unit,
                confidence: f.confidence,
            }
        })
        .collect();
    let pairs: Vec<(&str, &str)> = samples
        .iter()
        .zip(&has)
        .filter(|x| *x.1)
        .map(|(s, _)| (s.batch[at].as_str(), s.group.as_str()))
        .collect();
    let count = pairs
        .iter()
        .map(|p| p.0)
        .filter(|b| !b.is_empty())
        .collect::<BTreeSet<_>>()
        .len();
    Layer {
        confounding: confounding(&pairs),
        batches: count,
        table,
        has,
        features,
    }
}

pub fn join(tables: Vec<Table>, sheet: &Sheet) -> Result<Joined> {
    let mut names = BTreeSet::new();
    if let Some(t) = tables.iter().find(|t| !names.insert(t.layer.clone())) {
        return Err(bad(
            "err.study.layer",
            format!("two tables are called {}", t.layer),
        ));
    }
    if tables.is_empty() {
        return Err(bad("err.study.layer", "no table"));
    }
    let (mut samples, conflicts) = samples_of(sheet);
    if samples.is_empty() {
        return Err(bad("err.study.sheet", "every sample has conflicting lines"));
    }
    samples.iter_mut().for_each(|s| {
        s.batch = vec![String::new(); tables.len()];
        if s.subject.is_empty() {
            s.subject.clone_from(&s.id);
        }
    });
    let absent_layers: BTreeSet<&str> = sheet
        .rows
        .iter()
        .map(|r| r.layer.as_str())
        .filter(|l| !names.contains(*l))
        .collect();
    let layers = tables
        .into_iter()
        .enumerate()
        .map(|(i, t)| layer(t, sheet, &mut samples, i))
        .collect();
    Ok(Joined {
        samples,
        layers,
        conflicts,
        near: near_ids(sheet),
        unused: sheet.unused.clone(),
        absent_layers: absent_layers.into_iter().map(String::from).collect(),
        sheet_sha256: sheet.sha256.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::mean;

    fn every_order(v: [f64; 3]) -> Vec<f64> {
        [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ]
        .iter()
        .map(|p| mean(&mut p.map(|i| v[i])).unwrap())
        .collect()
    }

    #[test]
    fn the_mean_of_replicates_does_not_depend_on_their_order() {
        assert_eq!(every_order([1e16, -1e16, 1.0]), [1.0 / 3.0; 6]);
        assert_eq!(every_order([1e308; 3]), [1e308; 6]);
        assert!(every_order([f64::MAX, f64::MAX, -f64::MAX])
            .iter()
            .all(|m| (m / (f64::MAX / 3.0) - 1.0).abs() < 1e-15));
        assert_eq!(mean(&mut [0.1; 7]), Some(0.1));
        assert_eq!(mean(&mut [2.0, 4.0]), Some(3.0));
        assert_eq!(mean(&mut []), None);
    }
}
