//! Van Krevelen data for one sample. Keep at most one pair per feature,
//! even when the input contains many samples with the same display name.
use super::{collect, Assignment, Limits, Report};
use mzlab_core::error::{Error, Result};

pub struct Plot {
    report: Report,
    file: usize,
    areas: Vec<(usize, f64)>,
}

#[derive(Debug, PartialEq)]
pub struct Point<'a> {
    /// Zero-based feature index in the input table, before filtering.
    pub row: usize,
    pub id: &'a str,
    pub class: &'a str,
    pub oc: f64,
    pub hc: f64,
    pub area: f64,
}

impl Plot {
    pub fn report(&self) -> &Report {
        &self.report
    }

    pub fn sample(&self) -> &str {
        &self.report.samples[self.file].name
    }

    pub fn points(&self) -> impl Iterator<Item = Point<'_>> {
        self.areas.iter().filter_map(|&(row, area)| {
            let (id, Assignment::Assigned(d)) = &self.report.rows[row] else {
                return None;
            };
            Some(Point {
                row,
                id,
                class: &d.class,
                oc: d.oc?,
                hc: d.hc?,
                area,
            })
        })
    }
}

/// Select the zero-based area column in table order. Retain measured zeros.
/// A row without carbon contributes to totals but has no ratio coordinates.
pub fn plot(table: &[u8], formulas: &[u8], limits: &Limits, file: usize) -> Result<Plot> {
    let mut areas = Vec::new();
    let report = collect(table, formulas, limits, |sample, row, area| {
        if sample == file {
            areas.push((row, area));
        }
    })?;
    if file >= report.samples.len() {
        return Err(Error::new("error.badTable"));
    }
    Ok(Plot {
        report,
        file,
        areas,
    })
}

#[cfg(test)]
mod tests;
