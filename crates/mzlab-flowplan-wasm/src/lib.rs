//! wasm-bindgen bridge of the Flow plan compiler: `flow_auto` calls `mzlab_core::flow::auto_from_json`, the function `mzlab-cli flow auto` calls, so the page and
//! the CLI write the same `flowauto/1` bytes; `FlowBatch` (`batch.rs`) is the batch of `mzlab-cli flow batch` (`flowbatch/1`). A `.wasm` of its own (`flowplan`). Errors are JSON `{"error_key","params"}` strings.
#![forbid(unsafe_code)]
use mzlab_core::error::Error;
mod batch;
mod input;
pub use batch::FlowBatch;
use input::{auto_from_json, facts_list, facts_of_info, options};
use mzlab_core::flow::sweep;
use mzlab_core::json::Out;
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "flowplan/3";

fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The facts of one file as JSON, from its `file info` document (`kind` is `mzml` or `raw`; `bytes` is the size, -1 when unknown).
#[wasm_bindgen]
pub fn flow_facts(
    name: &str,
    kind: &str,
    bytes: f64,
    info_json: &[u8],
) -> std::result::Result<String, JsValue> {
    let size = (bytes >= 0.0).then_some(bytes as u64);
    let f = facts_of_info(name, kind, size, info_json).map_err(js_err)?;
    let mut o = Out::default();
    o.raw("{\"name\":").str(&f.name);
    o.raw(",\"sha256\":").str(&f.sha256);
    o.raw(",\"bytes\":").num(f.bytes.map_or(-1.0, |b| b as f64));
    o.raw(",\"kind\":").str(&f.kind);
    o.raw(",\"acquisition\":").str(&f.acquisition);
    o.raw(",\"resolution\":").str(&f.resolution);
    o.raw(",\"polarity\":[");
    for (k, p) in f.polarity.iter().enumerate() {
        if k > 0 {
            o.raw(",");
        }
        o.int(i64::from(*p));
    }
    o.raw("]");
    if !f.polarity_from.is_empty() {
        o.raw(",\"polarity_from\":").str(&f.polarity_from);
    }
    o.raw(",\"lc\":").str(&f.lc);
    o.raw(",\"windows_ok\":")
        .raw(if f.windows_ok { "true" } else { "false" });
    if f.mixed {
        o.raw(",\"mixed\":true");
    }
    o.raw(",\"samples\":").int(i64::from(f.samples));
    if !f.acquired.is_empty() {
        o.raw(",\"acquired\":").str(&f.acquired);
    }
    // only when the user corrected a reading: the facts of any other file keep their bytes
    if !f.functions.is_empty() {
        o.raw(",\"functions\":").str(&f.functions);
    }
    o.raw("}");
    Ok(o.0)
}

/// `flowauto/1` for the facts of the files (`[flow_facts, ...]`), the preset (`auto` or an id), the libraries (`[{"name","sha256","bytes"}]`), the
/// `INSTANCE.NAME=VALUE` edits (`sets`, one per line) and the step registry of the page.
#[wasm_bindgen]
pub fn flow_auto(
    facts_json: &str,
    preset: &str,
    libraries_json: &str,
    sets: &str,
    steps_json: &str,
) -> std::result::Result<String, JsValue> {
    let files = facts_list(facts_json).map_err(js_err)?;
    let opts = options(preset, libraries_json, sets).map_err(js_err)?;
    auto_from_json(&files, &opts, steps_json).map_err(js_err)
}

/// As `flow_auto`, with the TP option of the dialog: `tp_json` is `{"query","candidates":[{"id","name","formula","smiles","synonyms"}],"adduct","max","confirmed"}`
/// (the page looks the molecule up and passes the records it found, as `mzlab-cli flow auto --tp` does).
#[wasm_bindgen]
pub fn flow_auto_tp(
    facts_json: &str,
    preset: &str,
    libraries_json: &str,
    sets: &str,
    steps_json: &str,
    tp_json: &str,
) -> std::result::Result<String, JsValue> {
    let files = facts_list(facts_json).map_err(js_err)?;
    let mut opts = options(preset, libraries_json, sets).map_err(js_err)?;
    opts.tp = Some(input::tp_request(tp_json).map_err(js_err)?);
    auto_from_json(&files, &opts, steps_json).map_err(js_err)
}

/// The trials of `flow sweep`: `vary` has one `INSTANCE.NAME=V1,V2` for each line. `[{"id","sets":[]}]`.
#[wasm_bindgen]
pub fn sweep_trials(
    vary: &str,
    one_at_a_time: bool,
    max: usize,
) -> std::result::Result<String, JsValue> {
    let make = || {
        let list: Vec<_> = vary
            .lines()
            .map(sweep::vary)
            .collect::<std::result::Result<_, _>>()?;
        let mut o = Out::default();
        o.raw("[");
        for (k, t) in sweep::trials(&list, one_at_a_time, max)?.iter().enumerate() {
            o.raw(if k > 0 { ",{\"id\":" } else { "{\"id\":" })
                .str(&t.id);
            o.raw(",\"sets\":[");
            for (i, s) in t.sets(&list).iter().enumerate() {
                o.raw(if i > 0 { "," } else { "" }).str(s);
            }
            o.raw("]}");
        }
        o.raw("]");
        Ok(o.0)
    };
    make().map_err(|m: String| js_err(Error::new("err.cli.usage").with("message", m)))
}

/// How many steps the plans of the trials have and how many are different: `plans_json` is `[["g1",<mzflow/2>]]`. `[total,different]`.
#[wasm_bindgen]
pub fn sweep_work(plans_json: &str, steps_json: &str) -> std::result::Result<String, JsValue> {
    let make = || {
        let list = mzlab_core::json::parse(plans_json.as_bytes())?;
        let mut plans = Vec::new();
        for x in list.arr() {
            let [group, plan] = x.arr() else { continue };
            let mut text = Out::default();
            mzlab_core::json::write_value(&mut text, plan);
            let plan = mzlab_core::flow::parse(text.0.as_bytes())?;
            plans.push((group.str().unwrap_or(""), plan));
        }
        let (all, different) = sweep::work(
            plans.iter().map(|(g, p)| (*g, p)),
            &input::registry(steps_json)?,
        );
        Ok(format!("[{all},{different}]"))
    };
    make().map_err(js_err)
}
