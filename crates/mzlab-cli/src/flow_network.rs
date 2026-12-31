//! The native executor of `tp.network@1`: the network of the products (`rete/1`) of a `.mzfeat` with the blocks `tp/2` and `interp/1`. The rules are the
//! transformation table of mzFinder; `tp.scheme@1` draws them (`mzlab_feat::flow_scheme`, the text of the `.wasm` `flowtab`); the engine is `mzlab_feat::network::network_text`, the one the `.wasm` `table` runs (`rete_build`).

use crate::flow::{read_one, write_made, FileRunner};
use crate::flow_made::Made;
use mzlab_core::error::Result;
use mzlab_core::flow::{Artifact, Job};
use mzlab_core::step::DataType;
use mzlab_feat::network::{network_text, NetworkParams};
use mzlab_feat::store::Slice;

const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

fn param(job: &Job, name: &str) -> Option<f64> {
    let found = job.resolved.params.iter().find(|(k, _)| k == name);
    found.and_then(|(_, v)| v.f64())
}

/// `rete/1` text from the `tp` and `table` files and the optional `samples/1` of the series.
pub fn network_json(job: &Job, tp: &[u8], table: &[u8], samples: Option<&[u8]>) -> Result<String> {
    let d = NetworkParams::default();
    let params = NetworkParams {
        ppm: param(job, "ppm").unwrap_or(d.ppm),
        min_fragments: param(job, "min_fragments").map_or(d.min_fragments, |v| v as usize),
    };
    let campioni = samples.map(String::from_utf8_lossy).unwrap_or_default();
    network_text(
        (&mut Slice(table), table.len() as u64),
        (&mut Slice(tp), tp.len() as u64),
        &campioni,
        RULES,
        &params,
    )
}

pub(crate) fn network_job(r: &FileRunner, job: &Job) -> Result<Artifact> {
    let (tp, table) = (read_one(r, job, "tp")?, read_one(r, job, "table")?);
    let has_samples = job.inputs.iter().any(|(p, _)| p == "samples");
    let samples = if has_samples {
        Some(read_one(r, job, "samples")?)
    } else {
        None
    };
    let text = network_json(
        job,
        &tp.1,
        &table.1,
        samples.as_ref().map(|s| s.1.as_slice()),
    )?;
    crate::flow_digl::pairnotes::print_json(&text);
    write_made(r, job, text, DataType::Transform)
}

/// `tp.scheme`: the arcs of the scheme as CSV and its figure as SVG, from the `.mzfeat` of a `tp.link`, the network, the levels and the parent file when wired.
pub(crate) fn scheme_job(r: &FileRunner, job: &Job) -> Result<Made> {
    let tp = read_one(r, job, "tp")?;
    let optional = |port: &str| -> Result<Option<Vec<u8>>> {
        let wired = job.inputs.iter().any(|(p, v)| p == port && !v.is_empty());
        Ok(wired
            .then(|| read_one(r, job, port))
            .transpose()?
            .map(|f| f.1))
    };
    let (network, levels) = (optional("network")?, optional("levels")?);
    // the structure of the parent, when the plan wires its parent file: the groups it has decide the reactions of the arcs from the parent
    let structure = optional("parent")?
        .map(|p| mzlab_feat::parent::parent_of(&p).map(|p| p.structure))
        .transpose()?
        .filter(|s| !s.is_empty());
    let made = mzlab_feat::flow_scheme::scheme_texts(
        &job.resolved.params,
        &tp.1,
        network.as_deref(),
        levels.as_deref(),
        RULES,
        structure.as_deref().map(str::as_bytes),
    )?;
    let evidence = mzlab_feat::flow_scheme::evidence_json_structures(&tp.1)?;
    let keep = |end: &str, text: String| {
        let out = r.work.join(format!("{}.{end}", job.instance.id));
        crate::flow_out::lock::put(&out, text)?;
        r.keep(out, DataType::Report)
    };
    let mut m = Made::new("arcs", keep("csv", made.csv)?);
    m.extra = Some(("figure", keep("svg", made.svg)?));
    m.more.push(("evidence", keep("json", evidence)?));
    Ok(m)
}

#[cfg(test)]
#[path = "flow_scheme_tests.rs"]
mod scheme_tests;
