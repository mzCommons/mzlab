//! The files of `formula.classes@1`: the one implementation `flow run` and the browser call.

use super::{summarize, Limits};
use mzlab_core::error::Result;
use mzlab_core::json::Value;

/// The two CSV tables and the workbook that holds both.
pub struct Texts {
    pub samples: String,
    pub features: String,
    pub workbook: Vec<u8>,
}

/// `table` is the aligned feature table, `formulas` the `formulas/1` of `formula.ms1`, `params` those of the step.
pub fn classes_texts(params: &[(String, Value)], table: &[u8], formulas: &[u8]) -> Result<Texts> {
    let report = summarize(table, formulas, &Limits::from_params(params)?)?;
    Ok(Texts {
        samples: report.samples_csv(),
        features: report.features_csv(),
        workbook: report.xlsx(),
    })
}
