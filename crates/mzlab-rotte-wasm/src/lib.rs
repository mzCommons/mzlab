//! wasm-bindgen bridge of the routes that the engine `.wasm` (`mzlab-wasm`) does not carry: the statistics of the series (`stat_post`), `molecules/1`,
//! `samples/1` (the Data view), the manual integrations (`api/manint`, `api/manvalley`) and the Flow's command, line, scheduler and the recipe and lineage of a job. A `.wasm` of its own, fetched by the worker of the engine on the
//! first request of one of them (`load("rotte")` of `mzlab/web/rust-msngrafo.js`, called by `rust-worker.js`). Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "rotte/1";

fn error_json(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine, so the supervisor can keep it.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        let _ = js_sys::Reflect::set(
            &js_sys::global(),
            &"__mzlabPanic".into(),
            &info.to_string().into(),
        );
    }));
}

/// `mzlab-core::statroute`: the JSON answer, prefixed with `E` for an error (status 400); empty when `path` is not one of the routes.
#[wasm_bindgen]
pub fn stat_post(path: &str, body: &str) -> String {
    match mzlab_core::statroute::stat_route(path, body) {
        None => String::new(),
        Some(Ok(json)) => json,
        Some(Err(json)) => format!("E{json}"),
    }
}

/// `op` is `load`, `search`, `get`, `list`, `from_csv`, `validate`, `to_csv`, `to_json` or `digest` (also `ion`, `adducts`); JSON in, JSON out (CSV text for `to_csv`), an error is JSON with a key.
#[wasm_bindgen]
pub fn molecules(op: &str, input: &str) -> Result<String, JsValue> {
    mzlab_core::molecules::route(op, input).map_err(|e| error_json(&e))
}

/// `op` is `propose`, `validate`, `per_tp`, `canonical`, `digest`, `model`, `from_file`, `csv_read`, `csv_write`, `mzml_names` or one of the design ops `design_propose`, `design_validate`, `design_canonical`, `design_digest` (see `samples::route_all`); JSON in, JSON out, an error is JSON with a key.
#[wasm_bindgen]
pub fn samples(op: &str, input: &str) -> Result<String, JsValue> {
    mzlab_core::samples::route_all(op, input).map_err(|e| error_json(&e))
}

/// The script that reruns an `mzflow/2` plan on the command line (`mzlab_core::flow::command_route`): text in, text out.
#[wasm_bindgen]
pub fn flow_command(plan: &str) -> Result<String, JsValue> {
    mzlab_core::flow::command_route(plan).map_err(|e| error_json(&e))
}

/// The parameters of a Flow step with their defaults, `step-params/1` (`mzlab_core::step::defaults::route`): a `step/1` object in, JSON out.
#[wasm_bindgen]
pub fn flow_defaults(step: &str) -> Result<String, JsValue> {
    mzlab_core::step::defaults::route(step).map_err(|e| error_json(&e))
}

/// The target list that joins the feature tables of several series, `union/1` (`mzlab_core::series_union::route`): JSON in, JSON out.
#[wasm_bindgen]
pub fn union_tables(body: &str) -> Result<String, JsValue> {
    mzlab_core::series_union::route(body).map_err(|e| error_json(&e))
}

/// Check a saved panel layout (`layout/1`) and say which of its panels each data file can show, `layout_check/1` (`mzlab_core::viewlayout::route`): JSON in, JSON out.
#[wasm_bindgen]
pub fn layout_check(body: &str) -> Result<String, JsValue> {
    mzlab_core::viewlayout::route(body).map_err(|e| error_json(&e))
}

/// The short command line of a plan, or the plan with the `--set` of a line applied (`mzlab_core::flow::line_route`): JSON in, text out.
#[wasm_bindgen]
pub fn flow_line(body: &str) -> Result<String, JsValue> {
    mzlab_core::flow::line_route(body, None).map_err(|e| error_json(&e))
}

/// The live scheduler of the Flow (`mzlab_core::flow::sched_route`): `op` is one of its operations, JSON in, JSON out.
#[wasm_bindgen]
pub fn flow_sched(op: &str, body: &str) -> Result<String, JsValue> {
    mzlab_core::flow::sched_route(op, body).map_err(|e| error_json(&e))
}

/// The `step/1` array of the page as the registry of the planner.
fn registry(text: &str) -> Result<Vec<mzlab_core::step::Step>, JsValue> {
    mzlab_core::json::parse(text.as_bytes())
        .and_then(|v| mzlab_core::step::registry_from_value(&v))
        .map_err(|e| error_json(&e))
}

/// The recipe text the browser pool runs `instance` with (`mzlab_core::flow::job_layers_text`): `plan` is the `mzflow/2` text, `registry` the `step/1` array.
#[wasm_bindgen]
pub fn flow_job_recipe(
    plan: &str,
    registry_text: &str,
    instance: &str,
    filled: bool,
) -> Result<String, JsValue> {
    mzlab_core::flow::job_layers_text(plan.as_bytes(), &registry(registry_text)?, instance, filled)
        .map_err(|e| error_json(&e))
}

/// The lineage of `instance` the meta of its job reads (`mzlab_core::flow::job_lineage_text`), handed to `flow_job_meta` of the feature `.wasm`.
#[wasm_bindgen]
pub fn flow_job_lineage(
    plan: &str,
    registry_text: &str,
    instance: &str,
) -> Result<String, JsValue> {
    mzlab_core::flow::job_lineage_text(plan.as_bytes(), &registry(registry_text)?, instance)
        .map_err(|e| error_json(&e))
}

/// `api/manint`: the table of the integrations drawn by hand (`manint::table_text`): `files` = `[{"name", "transitions"}]` (the transitions as
/// `api/mrm` gives them), `windows` = `[{"file", "tr", "a", "b", "baseline"?, "line"?}]`, `sums` = a sum row per channel. "E" + JSON = the user's error.
#[wasm_bindgen]
pub fn manual_table(files: &str, windows: &str, sums: bool) -> String {
    match mzlab_core::manint::table_text(files, windows, sums) {
        Ok(csv) => csv,
        Err(e) => format!("E{}", e.to_json()),
    }
}

/// `api/mansummary`: the summary of a `manual_table` with the `auto` columns (`manint::auto_summary`): `{"rows", "compared", "absent",
/// "median_abs_diff_pct", "max_abs_diff_pct"}`, `null` without them.
#[wasm_bindgen]
pub fn manual_auto_summary(csv: &str) -> String {
    mzlab_core::manint::auto_summary(csv)
}

/// `api/manfollow`: where one window of `manual_table` lands in the other samples (`manint::follow_text`): `[{"file","tr","a","b","shift","origin"}]`;
/// "E" + JSON = the user's error.
#[wasm_bindgen]
pub fn manual_follow(files: &str, window: &str) -> String {
    match mzlab_core::manint::follow_text(files, window) {
        Ok(json) => json,
        Err(e) => format!("E{}", e.to_json()),
    }
}

/// `api/manvalley`: where one window of `manual_table` splits at `depth` (`manint::valleys_text`): `{"splits":[MIN,...]}`; "E" + JSON = the user's
/// error.
#[wasm_bindgen]
pub fn manual_valleys(files: &str, window: &str, depth: f64) -> String {
    match mzlab_core::manint::valleys_text(files, window, depth) {
        Ok(json) => json,
        Err(e) => format!("E{}", e.to_json()),
    }
}
