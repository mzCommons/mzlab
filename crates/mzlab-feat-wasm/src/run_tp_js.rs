//! JS exports of `run_tp`; the plain functions are `mzlab_ops::run::feat::run_tp`.

use crate::run::{self};
use crate::run_tp::{
    generate_polymer_text, generate_text, hypo_params, link_evidence, parent_formula, read_parent,
    LinkParent, LinkRun, Series,
};
use mzlab_core::budget::MemBudget;
use mzlab_core::error::Result;
use mzlab_core::json::parse;
use mzlab_core::pace::Pace;
use mzlab_feat::tp::TpRoles;
use mzlab_ops::run::feat::link_pace::{self, Part, Told};
use std::cell::RefCell;

/// A SMILES or a formula in the parent file, as `{"formula","smiles","adduct","rt"}`: the page asks the `molkit` .wasm for the structure of the SMILES before `tp_generate`.
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn tp_parent(parent: &str) -> std::result::Result<String, wasm_bindgen::JsValue> {
    let p = read_parent(parent.as_bytes()).map_err(crate::js_err)?;
    let mut o = mzlab_core::json::Out::default();
    o.raw("{\"formula\":")
        .str(&p.formula)
        .raw(",\"smiles\":")
        .str(&p.smiles);
    // the adduct of the parent ion, as the app reads it (a charged SMILES is its own ion)
    o.raw(",\"adduct\":")
        .str(mzlab_feat::parent_formula::adduct_of_smiles(
            &p.smiles, &p.adduct,
        ));
    o.raw(",\"rt\":");
    match p.rt {
        Some(t) => o.num(t),
        None => o.raw("null"),
    };
    o.raw("}");
    Ok(o.0)
}

/// The m/z of the parent ion of `formula` with `adduct`, `smiles` (empty for a formula) refusing an ion of two charges (`tp.fragscan`): the number the app and the CLI give `raw ms2 parent`; an error is `{error_key, params}`.
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn tp_parent_mz(
    smiles: &str,
    formula: &str,
    adduct: &str,
) -> std::result::Result<f64, wasm_bindgen::JsValue> {
    mzlab_feat::parent_formula::parent_ion_mz(smiles, formula, adduct).map_err(crate::js_err)
}

/// The ions `tp.fragscan` looks for when the plan writes none (the comma list `raw ms2 parent --ions` reads): the strongest peaks of the MS2 of the parent in the
/// infusion of the table `table` (the bytes of a `.mzfeat` that `tp.link` wrote), for the parent ion `parent_mz`; an error is `{error_key, params}`.
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn tp_msn_ions(
    table: &[u8],
    parent_mz: f64,
) -> std::result::Result<String, wasm_bindgen::JsValue> {
    mzlab_feat::parent_ions::ions_text_of_table(table, parent_mz).map_err(crate::js_err)
}

/// `tp.generate` in the browser: the registry of the hypotheses of the parent file `parent` (text) with the structure text of its SMILES (empty for a formula)
/// under the parameters `params` (JSON object of the step, `{}` for the defaults) and the rules; `imported` is the text of each file of the `imported` input
/// (BioTransformer CSV or `imported/1`), none without one; `isotopes` is the text of the `raw-isotopes/1` record whose M+2/M is `m2_ref` (none or one).
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn tp_generate(
    rules: &[u8],
    parent: &str,
    structure: &str,
    params: &str,
    imported: Vec<String>,
    isotopes: Vec<String>,
) -> std::result::Result<String, wasm_bindgen::JsValue> {
    let run = || -> Result<String> {
        let mut list = Vec::new();
        for text in &imported {
            list.push(mzlab_feat::hypo::biot::read_list(text.as_bytes())?);
        }
        let p = read_parent(parent.as_bytes())?;
        let set = parse(params.as_bytes())?;
        if let Some(polymer) = &p.polymer {
            let profile = Some(p.profile.as_str()).filter(|x| !x.is_empty());
            return generate_polymer_text(
                rules,
                polymer,
                profile,
                &hypo_params(&|n| set.get(n).cloned()),
            );
        }
        let formula = parent_formula(&p, structure)?;
        generate_text(
            rules,
            &formula,
            structure,
            Some(p.profile.as_str()).filter(|x| !x.is_empty()),
            &hypo_params(&|n| set.get(n).cloned()),
            &list,
            &isotopes.iter().map(|s| s.as_bytes()).collect::<Vec<_>>(),
        )
    };
    run().map_err(crate::js_err)
}

/// The parameters of `tp.generate` the files decide when the plan does not write them (`mzlab_feat::nature`, the rule of `flow run`): the names the plan writes
/// and the `.mzidx` of the series read as `index_read(k, offset, length)`; `[{"name","value","proof"}]`. The name `?facets` asks the facets of the
/// files for the check of the Flow page instead: `{"resolution":[...],"polarity":[...]}` (one export for both keeps the hr `.wasm` under its cap).
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn series_estimates(
    written: Vec<String>,
    index_read: js_sys::Function,
    index_sizes: Vec<f64>,
) -> std::result::Result<String, wasm_bindgen::JsValue> {
    let run = || -> Result<String> {
        let indexes = crate::open_all(&index_read, &index_sizes)?;
        // the rule `flow run` puts on the scan inputs before the check
        if written.iter().any(|w| w == "?facets") {
            let files = indexes.iter().map(mzlab_feat::nature::index_facts);
            return Ok(mzlab_feat::nature::facets_json(
                &mzlab_feat::nature::facets(files),
            ));
        }
        let nature = mzlab_feat::nature::of_indexes(&indexes);
        let list = mzlab_feat::nature::estimates(&|n| written.iter().any(|w| w == n), &nature);
        Ok(mzlab_feat::nature::estimates_json(&list))
    };
    run().map_err(crate::js_err)
}

/// What `tp_link_evidence` gives the page: the table with `tp/2` and what `tp_link_interp` (the .wasm `interp`) needs next.
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct LinkEvidence {
    inner: LinkRun,
    pairing: String,
}

#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl LinkEvidence {
    /// The `.mzfeat` bytes with the block `tp/2`.
    pub fn table(&self) -> Vec<u8> {
        self.inner.with_tp.clone()
    }
    /// The registry `hypotheses/3` the search annotated.
    pub fn registry(&self) -> String {
        self.inner.registry.clone()
    }
    /// The parent as the interpretation reads it.
    pub fn parent(&self) -> String {
        self.inner.parent.clone()
    }
    pub fn polarity(&self) -> i32 {
        self.inner.polarity as i32
    }
    /// The `tp-pairing/1` document of the samples (`samples::pairing_doc`, the bytes `flow run` writes as the `pairing` output).
    pub fn pairing(&self) -> String {
        self.pairing.clone()
    }
    /// Positions of the infusion files in the series, none without one.
    pub fn infusion(&self) -> Vec<i32> {
        self.inner.infusion.iter().map(|&k| k as i32).collect()
    }
    /// Positions of the `qc` and `pool` files: read for the MS2 evidence of the rows, never in the kinetics.
    pub fn qc(&self) -> Vec<i32> {
        self.inner.qc.iter().map(|&k| k as i32).collect()
    }
}

/// A number the plan sets: NaN says it did not.
fn given(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// `tp.link@2` up to the proofs, in the browser: the parent file text and the structure text of its SMILES, the `hypotheses/3` of `tp.generate`, the `.mzfeat` of
/// the series (`table`), the `samples/1` `samples`, the recipe text of the run, the polarity, the lowest score of a product, the time of the parent and the mass calibration uncertainty (ppm) the plan sets (NaN = not set), `contaminants` (`contaminanti.json`, empty: no calibration check for the uncertainty), the memory budget (MB; 0/NaN = the default),
/// the stored peaks of each file (Uint8Arrays in the order of the indexes) and the `.mzidx` read as `index_read(k, offset, length)` with `index_sizes[k]` bytes.
/// `progress(done, total)` (optional) follows the files read (`link_pace`).
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn tp_link_evidence(
    rules: &[u8],
    parent: &str,
    structure: &str,
    hypotheses: &str,
    table: &[u8],
    samples: &str,
    recipe: &str,
    polarity: f64,
    min_score: f64,
    parent_rt: f64,
    mass_unc: f64,
    contaminants: &[u8],
    budget_mb: f64,
    peaks: js_sys::Array,
    index_read: js_sys::Function,
    index_sizes: Vec<f64>,
    progress: Option<js_sys::Function>,
) -> std::result::Result<LinkEvidence, wasm_bindgen::JsValue> {
    let run = || -> Result<LinkEvidence> {
        let file = read_parent(parent.as_bytes())?;
        let formula = parent_formula(&file, structure)?;
        let p = LinkParent {
            formula: &formula,
            smiles: &file.smiles,
            structure,
            rt: given(parent_rt).or(file.rt),
            profile: &file.profile,
            mass_unc: given(mass_unc),
        };
        let roles = TpRoles::for_table(samples, table)?;
        let mut indexes = crate::open_all(&index_read, &index_sizes)?;
        let mut recipe = match indexes.first_mut() {
            Some(first) => run::recipe_for_fixed(recipe, first)?,
            None => run::recipe_from_json(recipe)?,
        };
        let mut hyp_src = crate::JsStored {
            files: peaks.clone(),
        };
        let mut row_src = crate::JsStored { files: peaks };
        let mut tell = crate::progress_js::calling(progress);
        let pace = RefCell::new(Pace::new(&mut tell));
        let said = |p: Part, k: usize| {
            let done = link_pace::at(p, k, index_sizes.len());
            pace.borrow_mut().at(done, link_pace::WHOLE);
        };
        let mut open = |k: usize| {
            said(Part::Rows, k);
            crate::open_one(&index_read, k, index_sizes[k])
        };
        let hypotheses_at = |k: usize| said(Part::Hypotheses, k);
        let mut hyp_src = Told {
            peaks: &mut hyp_src,
            tell: &hypotheses_at,
        };
        link_evidence(
            rules,
            &p,
            hypotheses,
            table,
            &roles,
            &mut recipe,
            (given(polarity), given(min_score)),
            Series {
                indexes: &mut indexes,
                peaks: &mut hyp_src,
                peaks_again: &mut row_src,
                open: &mut open,
                lists: contaminants,
            },
            &MemBudget::from_request(budget_mb),
            &mut |_| {},
        )
        .map(|inner| LinkEvidence {
            pairing: crate::run_tp::pairing_of(&roles.notes, inner.choice.as_deref()),
            inner,
        })
    };
    run().map_err(crate::js_err)
}

/// BioTransformer by file exchange (`run_tp::biot_text`): `{"parent": TEXT}` gives the input file for the parent, `{"read": CSV}` the `imported/1` list of an output.
#[cfg(feature = "proofs")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn tp_biot(request: &str) -> std::result::Result<String, wasm_bindgen::JsValue> {
    crate::run_tp::biot_text(request).map_err(crate::js_err)
}
