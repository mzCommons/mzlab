//! The native executor of `formula.classes@1`: the file wrapper of `mzlab_feat::flow_formula_ms1::classes` (the one
//! implementation the browser runs too). Listed with the executors of `flow_plausible.rs`.

use crate::flow::{read_one, FileRunner};
use crate::flow_made::Made;
use mzlab_core::error::Result;
use mzlab_core::flow::Job;
use mzlab_core::step::DataType;
use mzlab_feat::flow_formula_ms1::classes::classes_texts;

pub(crate) fn classes_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let table = read_one(r, job, "table")?;
    let formulas = read_one(r, job, "formulas")?;
    let texts = classes_texts(&job.resolved.params, &table.1, &formulas.1)?;
    let id = &job.instance.id;
    let put = |name: &str, bytes: &[u8]| -> Result<_> {
        let out = r.work.join(format!("{id}.classes.{name}"));
        crate::flow_out::lock::put(&out, bytes)?;
        r.keep(out, DataType::Report)
    };
    let mut made = Made::new("samples", put("samples.csv", texts.samples.as_bytes())?);
    made.extra = Some(("features", put("features.csv", texts.features.as_bytes())?));
    made.more = vec![("workbook", put("xlsx", &texts.workbook)?)];
    Ok(made)
}

#[cfg(test)]
#[path = "flow_formula_classes_tests.rs"]
mod tests;
