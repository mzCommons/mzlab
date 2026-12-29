//! Where a suspect was seen: for the row of a hit, how many samples and blanks have the peak, the best sample area over the blank level, what is left in a blank
//! after the injection before it, and the count of each matrix. The roles come from a `samples/1`. Measures only: no hit is dropped and no level changes.

use crate::aligned::{Aligned, CELL_DETECTED, CELL_FILLED, CELL_NA, CELL_TARGETED};
use crate::blank_fold::BlankCheck;
use crate::norm::measured;
use crate::samples::{columns, inputs_in, samples_of};
use crate::sortc::SortC;
use crate::store::{origin_from_meta, read_table};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out};
use mzlab_core::samples::carryover::pairs;

/// The table with the role of each of its files.
pub struct Presence {
    table: Aligned,
    names: Vec<String>,
    samples: Vec<usize>,
    blanks: Vec<usize>,
    unknown: usize,
    check: BlankCheck,
    /// Each blank with the last injection before it that is not a blank; `None` when the samples do not give every file its own place in the sequence.
    after: Option<Vec<(usize, usize)>>,
    /// The sample files of each matrix, by name; empty when no sample has a matrix.
    matrices: Vec<(String, Vec<usize>)>,
}

/// The blanks and the injection before each, when every file the samples know has a place of its own.
fn sequence(cols: &[crate::samples::Sample]) -> Option<Vec<(usize, usize)>> {
    let mut order: Vec<usize> = (0..cols.len())
        .filter(|&k| cols[k].kind != "other")
        .collect();
    order.sortc_by(|a, b| cols[*a].order.cmp(&cols[*b].order));
    let place = |k: usize| cols[k].order;
    if order.first().is_some_and(|&k| place(k) == 0)
        || order.windows(2).any(|w| place(w[0]) == place(w[1]))
    {
        return None;
    }
    let blank: Vec<bool> = order.iter().map(|&k| cols[k].kind == "blank").collect();
    let found = pairs(&blank).into_iter();
    Some(
        found
            .filter_map(|(i, _, last)| Some((order[i], order[last?])))
            .collect(),
    )
}

impl Presence {
    /// The roles of `samples` on the files of `table`; a document that knows none of them is `error.badSamples`.
    pub fn new(table: &[u8], samples: &[u8]) -> Result<Presence> {
        let bad = || Error::new("error.badSamples");
        let (table, meta) = read_table(table)?;
        let inputs = inputs_in(origin_from_meta(&meta), samples);
        // the matrix of a file travels in `group`, so the one rule that gives a column its row gives it the matrix too
        let mut all = samples_of(samples)?;
        for (s, c) in all.iter_mut().zip(mzlab_core::samples::from_json(samples)?) {
            s.group = c.matrix;
        }
        let cols = columns(&inputs, &all)?;
        let of = |kinds: &[&str]| -> Vec<usize> {
            (0..cols.len())
                .filter(|&k| kinds.contains(&cols[k].kind.as_str()))
                .collect()
        };
        let (samples, blanks, unknown) = (of(&["sample", "t0"]), of(&["blank"]), of(&["other"]));
        if cols.len() != table.n_files || unknown.len() == cols.len() {
            return Err(bad());
        }
        let mut matrices: Vec<(String, Vec<usize>)> = Vec::new();
        for &k in samples.iter().filter(|&&k| !cols[k].group.is_empty()) {
            match matrices.iter_mut().find(|(m, _)| *m == cols[k].group) {
                Some((_, files)) => files.push(k),
                None => matrices.push((cols[k].group.clone(), vec![k])),
            }
        }
        matrices.sortc_by(|a, b| a.0.cmp(&b.0));
        Ok(Presence {
            names: inputs.into_iter().map(|(n, _)| n).collect(),
            check: BlankCheck::new(blanks.clone(), samples.clone()),
            after: sequence(&cols),
            unknown: unknown.len(),
            table,
            samples,
            blanks,
            matrices,
        })
    }

    /// The row (0-based) that an id of the table names as text; `None` for anything else.
    pub fn row(&self, id: &str) -> Option<usize> {
        let n: u32 = id.parse().ok()?;
        self.table.row_of_id(n).filter(|_| n.to_string() == id)
    }

    /// The files of each role, for the head of `screen/1` and the `regulatory` block of `annot/1`.
    pub fn head(&self, o: &mut Out) {
        o.raw(",\"roles\":{\"samples\":")
            .int(self.samples.len() as i64)
            .raw(",\"blanks\":")
            .int(self.blanks.len() as i64)
            .raw(",\"unknown\":")
            .int(self.unknown as i64)
            .raw(",\"sequence\":")
            .raw(if self.after.is_some() {
                "true"
            } else {
                "false"
            })
            .raw("}");
    }

    /// A peak found, an area only integrated and a file that does not reach the row are three counts, never one.
    fn count(&self, o: &mut Out, row: usize, files: &[usize]) {
        let n = |states: &[u8]| {
            files
                .iter()
                .filter(|&&k| states.contains(&self.table.state[self.table.cell(row, k)]))
                .count() as i64
        };
        o.raw("{\"files\":")
            .int(files.len() as i64)
            .raw(",\"detected\":")
            .int(n(&[CELL_DETECTED, CELL_TARGETED]))
            .raw(",\"filled\":")
            .int(n(&[CELL_FILLED]))
            .raw(",\"not_measured\":")
            .int(n(&[CELL_NA]))
            .raw("}");
    }

    /// The blank that keeps the largest part of the injection before it, in percent.
    fn carryover(&self, row: usize) -> Option<(usize, usize, f64)> {
        let area = |k: usize| measured(&self.table, row, k).filter(|a| *a > 0.0);
        let part = |&(b, last): &(usize, usize)| Some((b, last, area(b)? / area(last)? * 100.0));
        self.after
            .iter()
            .flatten()
            .filter_map(part)
            .max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.cmp(&a.0)))
    }

    /// The `presence` of the row `row` (0-based).
    pub fn write(&self, o: &mut Out, row: usize) {
        o.raw(",\"presence\":{\"samples\":");
        self.count(o, row, &self.samples);
        o.raw(",\"blanks\":");
        self.count(o, row, &self.blanks);
        let fold = self.check.fold(&self.table, row);
        o.raw(",\"blank_fold\":")
            .opt(fold.map(|(f, _)| round(f, 3)))
            .raw(",\"carryover\":");
        match self.carryover(row) {
            Some((blank, last, pct)) => {
                o.raw("{\"pct\":")
                    .num(round(pct, 2))
                    .raw(",\"blank\":")
                    .str(&self.names[blank])
                    .raw(",\"previous\":")
                    .str(&self.names[last])
                    .raw("}");
            }
            None => {
                o.raw("null");
            }
        }
        o.raw(",\"matrices\":[");
        for (i, (name, files)) in self.matrices.iter().enumerate() {
            o.raw(if i > 0 {
                ",{\"matrix\":"
            } else {
                "{\"matrix\":"
            })
            .str(name)
            .raw(",\"seen\":");
            self.count(o, row, files);
            o.raw("}");
        }
        o.raw("]}");
    }
}
