//! The hypotheses of a parent (L7) and the graph of their proofs (L8-L9), as the page calls them.

use super::*;
use mzlab_feat::{store::Slice, tp::TpRoles};

/// The hypotheses of a parent searched in a series: kept in the memory of the worker for `build_evidence`.
#[wasm_bindgen]
pub struct Hypotheses {
    inner: run::HypoRun,
}

#[wasm_bindgen]
impl Hypotheses {
    /// The registry `hypotheses/3` as JSON (hypotheses with sources, formula, m/z and outcome).
    pub fn registry_json(&self) -> String {
        self.inner.registry.to_json()
    }
    /// The state the proofs need, as bytes (`load_hypotheses` gives the object back in another worker).
    pub fn state(&self) -> Vec<u8> {
        state::dump(&self.inner)
    }
    /// Hypotheses searched.
    pub fn tried(&self) -> u32 {
        self.inner.result.tried
    }
    /// Hypotheses with a peak in at least one file.
    pub fn found(&self) -> u32 {
        self.inner.result.found
    }
}

/// The hypotheses of a run made in another worker, from `Hypotheses.state()`: all that `build_evidence_to` reads.
#[wasm_bindgen]
pub fn load_hypotheses(state: &[u8]) -> std::result::Result<Hypotheses, JsValue> {
    Ok(Hypotheses {
        inner: state::load(state).map_err(js_err)?,
    })
}

/// L7: hypotheses of `parent` (formula) from the rules (`regole_tp_3.json` bytes), searched in every file. `structure` is the `grafo/1` JSON of the SMILES of the parent
/// (with `"profile"` to choose the profile of the rules), or empty text. `parent_rt` NaN = the whole run.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn run_hypotheses(
    files: Array,
    read: Function,
    sizes: Vec<f64>,
    rules: &[u8],
    structure: &str,
    parent: &str,
    parent_rt: f64,
    recipe: &str,
) -> std::result::Result<Hypotheses, JsValue> {
    let mut ix = open_all(&read, &sizes).map_err(js_err)?;
    let r = match ix.first_mut() {
        Some(first) => run::recipe_for_fixed(recipe, first),
        None => run::recipe_from_json(recipe),
    }
    .map_err(js_err)?;
    let rt = parent_rt.is_finite().then_some(parent_rt);
    let mut src = JsStored { files };
    let inner = run::hypotheses_stored(&mut ix, &mut src, rules, structure, parent, rt, &r)
        .map_err(js_err)?;
    Ok(Hypotheses { inner })
}

/// L8-L9: the graph of the proofs on the `.mzfeat` of the series, read by offsets with `table_read(offset, length)`, written to `write(offset, bytes)`:
/// `{"bytes", "sha256"}` of the `.mzfeat` with the `evid` section. `minutes[k]` is the treatment time of file `k` (NaN = a control); `parent_mz` NaN = no
/// parent in the table. `samples` (optional) is a `samples/1`: gate 1 of the products then reads the roles of the files. `stored` (the `.mzfeatf` of the series, in the order of
/// the indexes) with `mzidx_read`/`mzidx_sizes` (the `.mzidx` of the same files, read by offsets) let the proofs measure the rows: isotope patterns, MS2 purity, the share of the MS2
/// the parent explains and its fragments; without them the bytes are the ones of before. The same bytes whatever `budget_mb` (0/NaN = 192): the graph whole, or made identity by identity (`error.memoryBudget` if not even so).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)] // signature of the page
pub fn build_evidence_to(
    table_read: Function,
    table_size: f64,
    hypotheses: &Hypotheses,
    minutes: Vec<f64>,
    parent_mz: f64,
    parent_rt: f64,
    recipe: &str,
    write: Function,
    budget_mb: f64,
    campioni: Option<String>,
    stored: Option<Array>,
    mzidx_read: Option<Function>,
    mzidx_sizes: Option<Vec<f64>>,
) -> std::result::Result<String, JsValue> {
    let r = run::recipe_from_json(recipe).map_err(js_err)?;
    let parent = (parent_mz.is_finite() && parent_rt.is_finite()).then_some((parent_mz, parent_rt));
    let budget = MemBudget::from_request(budget_mb);
    let mut table = JsReader {
        read: table_read,
        k: 0,
    };
    let roles = TpRoles::opt_for_table(campioni.as_deref(), &mut table, table_size as u64);
    let roles = roles.map_err(js_err)?;
    to_sink(write, |sink| {
        let size = table_size as u64;
        let mut files = stored.map(|files| JsStored { files });
        let sizes = mzidx_sizes.unwrap_or_default();
        let mut open = |k: usize| {
            let size = *sizes.get(k).ok_or_else(|| Error::new("error.badIndex"))?;
            open_one(mzidx_read.as_ref().expect("read"), k, size)
        };
        let src = match (files.as_mut(), mzidx_read.is_some() && !sizes.is_empty()) {
            (Some(stored), true) => Some(run::RowSources {
                stored,
                open: &mut open,
                ranking: None,
                ions: None,
            }),
            _ => None,
        };
        run::evidence_sources_to(
            &mut table,
            size,
            &hypotheses.inner,
            &minutes,
            roles.as_ref(),
            parent,
            &r,
            &budget,
            src,
            sink,
        )
    })
}

/// L8-L9 with the bytes in and out as wholes (small series and tests; the page uses `build_evidence_to`).
#[wasm_bindgen]
pub fn build_evidence(
    table: &[u8],
    hypotheses: &Hypotheses,
    minutes: Vec<f64>,
    parent_mz: f64,
    parent_rt: f64,
    recipe: &str,
    campioni: Option<String>,
) -> std::result::Result<Vec<u8>, JsValue> {
    let r = run::recipe_from_json(recipe).map_err(js_err)?;
    let roles = TpRoles::opt_for_table(campioni.as_deref(), &mut Slice(table), table.len() as u64);
    let roles = roles.map_err(js_err)?;
    let parent = (parent_mz.is_finite() && parent_rt.is_finite()).then_some((parent_mz, parent_rt));
    let budget = MemBudget::from_request(f64::NAN);
    let mut out = Vec::new();
    let mut at = mzlab_feat::store::Slice(table);
    run::evidence_roles_to(
        &mut at,
        table.len() as u64,
        &hypotheses.inner,
        &minutes,
        roles.as_ref(),
        parent,
        &r,
        &budget,
        &mut out,
    )
    .map_err(js_err)?;
    Ok(out)
}
