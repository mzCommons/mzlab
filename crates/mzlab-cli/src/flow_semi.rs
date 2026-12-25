//! The native executor of `quant.semi_estimate@1`: the file wrapper of `mzlab_feat::flow_semi` (the one implementation the browser runs too). It reads the table
//! and the standards and writes the estimates (CSV) and the model (`semiquant/1`). Called by `flow.rs`.

use mzlab_core::error::Result;
use mzlab_core::flow::Job;
use mzlab_core::step::DataType;

use crate::flow::{read_one, Exec, FileRunner};
use crate::flow_made::Made;

pub(crate) const EXECUTORS: &[(&str, Exec)] = &[("quant.semi_estimate", Exec::Made(semi_job))];

fn semi_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let table = read_one(r, job, "table")?;
    let standards = read_one(r, job, "standards")?;
    let unit = job.param("unit").and_then(|v| v.str().map(String::from));
    let params = unit.map_or(String::new(), |u| {
        let mut o = mzlab_core::json::Out::default();
        o.raw("{\"unit\":").str(&u).raw("}");
        o.0
    });
    let m = mzlab_feat::flow_semi::estimate(&table.1, &standards.1, &params)?;
    let id = &job.instance.id;
    let csv = r.work.join(format!("{id}.semi.csv"));
    crate::flow_out::lock::put(&csv, m.csv)?;
    let model = r.work.join(format!("{id}.semi.json"));
    crate::flow_out::lock::put(&model, m.model)?;
    let mut made = Made::new("estimates", r.keep(csv, DataType::Report)?);
    made.extra = Some(("model", r.keep(model, DataType::Report)?));
    made.warnings = m.warnings.into_iter().map(String::from).collect();
    Ok(made)
}

#[cfg(test)]
#[path = "flow_semi_tests.rs"]
mod tests;
