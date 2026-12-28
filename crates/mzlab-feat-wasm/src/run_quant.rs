//! `quant.targets` in the browser (`.wasm` `flowtab`): the passes of `mzlab_feat::quant_targets` over the `.mzidx` files of OPFS, each
//! in a worker of the page, then `Job::finish` in file order, as `flow run` and `mzlab-cli quant targets` do on threads: the same table and log.

use js_sys::{Function, Uint8Array};
use mzlab_core::error::Error;
use mzlab_core::json::{parse, Out};
use mzlab_feat::flow_ms2::json_params;
use mzlab_feat::quant_targets::{prepare, FilePass, Hint, Job};
use wasm_bindgen::prelude::*;

/// What a `quant.targets` run made: the long table (CSV), the `quant-targets-log/1` log, the warning keys and the hints.
#[wasm_bindgen]
pub struct QuantTargets {
    csv: String,
    log: String,
    warnings: Vec<String>,
    hints: Vec<Hint>,
}

#[wasm_bindgen]
impl QuantTargets {
    pub fn csv(&self) -> String {
        self.csv.clone()
    }

    pub fn log(&self) -> String {
        self.log.clone()
    }

    /// The warning keys as a JSON array of strings.
    pub fn warnings(&self) -> String {
        let mut o = Out::default();
        o.raw("[");
        for (i, w) in self.warnings.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(w);
        }
        o.raw("]");
        o.0
    }

    /// The hints (`--offset auto`, `--rt-ref auto` when the data ask for them) as `[{"key","params":{name: text}}]`: the `key` and `params` of the
    /// `hints` of `mzlab-cli quant targets --json`; `[]` when the data point at no switch. Never part of the table or the log.
    pub fn hints(&self) -> String {
        let mut o = Out::default();
        o.raw("[");
        for (i, h) in self.hints.iter().enumerate() {
            o.raw(if i > 0 { ",{\"key\":" } else { "{\"key\":" })
                .str(h.key)
                .raw(",\"params\":{");
            for (k, (name, v)) in h.params.iter().enumerate() {
                o.raw(if k > 0 { "," } else { "" })
                    .str(name)
                    .raw(":")
                    .str(v);
            }
            o.raw("}}");
        }
        o.raw("]");
        o.0
    }
}

/// The run both calls prepare: parameters and targets checked, no data read. `names_json`: the file names in the order of the run, as a JSON array.
fn job(names_json: &str, targets: &[u8], params_json: &str) -> Result<Job, Error> {
    let params = json_params(params_json)?;
    let list = parse(names_json.as_bytes())?;
    let names: Vec<String> = list
        .arr()
        .iter()
        .map(|n| n.str().unwrap_or("").to_string())
        .collect();
    prepare(&names, targets, &params)
}

/// The pass of `quant.targets` over file `k` of the run, alone: `index_read(0, offset, length)` serves its index of `index_size` bytes. Its bytes are for
/// `flow_quant_targets`, which joins the passes. `workers`: how many passes run at once (they share the memory of a sweep; the numbers do not change).
/// `targets`: the targets table (CSV or JSON bytes); `params_json`: the step's parameters merged with its defaults.
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_quant_targets_pass(
    index_read: Function,
    index_size: f64,
    k: usize,
    names_json: &str,
    targets: &[u8],
    params_json: &str,
    workers: usize,
) -> Result<Vec<u8>, JsValue> {
    let run = || {
        let job = job(names_json, targets, params_json)?.with_workers(workers);
        if k >= job.files() {
            return Err(Error::new("err.flow.port.missing").with("port", "raw"));
        }
        let pass = job.file(k, crate::open_one(&index_read, 0, index_size)?)?;
        Ok(pass.to_bytes())
    };
    run().map_err(crate::js_err)
}

/// `quant.targets` from the passes of every file, in the order of `names_json`: the table, the log, the warnings and the hints.
#[wasm_bindgen]
pub fn flow_quant_targets(
    passes: Vec<Uint8Array>,
    names_json: &str,
    targets: &[u8],
    params_json: &str,
) -> Result<QuantTargets, JsValue> {
    let run = || {
        let job = job(names_json, targets, params_json)?;
        if passes.len() != job.files() {
            return Err(Error::new("err.flow.port.missing").with("port", "raw"));
        }
        let passes = (passes.iter().map(|b| FilePass::from_bytes(&b.to_vec())))
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(job.finish(passes))
    };
    let out = run().map_err(crate::js_err)?;
    Ok(QuantTargets {
        csv: out.csv,
        log: out.log,
        warnings: out.warnings,
        hints: out.hints,
    })
}
