//! Feature lookup of `spectra.ms2`: the m/z, RT and area cells of the table are parsed once and the rows are ordered by m/z, so a scan costs a binary search of its
//! precursor window instead of a pass over every row. Same answer as a filter of every row (see `flow_ms2::feature_of`).

use crate::flow_ms2::Table;
use crate::ms2own::{row_of_scan, Near};
use crate::sortc::SortC;

/// The numeric cells of a `Table`, rows ordered by m/z.
pub struct FeatureIndex {
    /// `(m/z, RT, row)` ordered by m/z, the row number breaking ties; rows with an unparsable m/z or RT are left out.
    by_mz: Vec<(f64, f64, usize)>,
    /// Per area column of the table, the area of every row (`NaN` when the cell is missing or unparsable, so it never passes `> 0`).
    areas: Vec<Vec<f64>>,
    /// The first and last minute of the peak of every row, when the table has them.
    edges: Vec<Option<(f64, f64)>>,
}

fn cell(row: &[String], k: usize) -> Option<f64> {
    row.get(k).and_then(|v| v.parse::<f64>().ok())
}

impl FeatureIndex {
    pub fn new(t: &Table) -> FeatureIndex {
        let mut by_mz: Vec<(f64, f64, usize)> = t
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((cell(r, t.mz)?, cell(r, t.rt)?, i)))
            .collect();
        by_mz.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let areas = t
            .areas
            .iter()
            .map(|(_, k)| {
                t.rows
                    .iter()
                    .map(|r| cell(r, *k).unwrap_or(f64::NAN))
                    .collect()
            })
            .collect();
        let edges = t
            .rows
            .iter()
            .map(|r| t.edges.and_then(|(a, b)| cell(r, a).zip(cell(r, b))))
            .collect();
        FeatureIndex {
            by_mz,
            areas,
            edges,
        }
    }

    /// The row of the feature a scan belongs to and how many rows were tested: present in the file (`area` = its column among `Table::areas`, `None` accepts every
    /// row), RT and precursor within `tol = (Da, min)`; of several, `row_of_scan` takes one.
    pub fn find(
        &self,
        area: Option<usize>,
        prec: f64,
        rt: f64,
        tol: (f64, f64),
    ) -> (Option<usize>, usize) {
        // the exact test below decides; the margin only keeps rounding at the window edge from hiding a row
        let slack = tol.0.abs() * 1e-9 + prec.abs() * 1e-12 + 1e-12;
        let start = self.by_mz.partition_point(|e| e.0 < prec - tol.0 - slack);
        let (mut near, mut seen) = (Vec::new(), 0);
        for &(mz, row_rt, row) in &self.by_mz[start..] {
            if mz > prec + tol.0 + slack {
                break;
            }
            seen += 1;
            let ok = (mz - prec).abs() <= tol.0
                && (row_rt - rt).abs() <= tol.1
                && area.is_none_or(|a| self.areas[a][row] > 0.0);
            if ok {
                near.push(Near {
                    row,
                    mz,
                    holds: self.edges[row].is_some_and(|(a, b)| a <= rt && rt <= b),
                    d_rt: (row_rt - rt).abs(),
                });
            }
        }
        (row_of_scan(prec, tol.0, &near), seen)
    }
}
