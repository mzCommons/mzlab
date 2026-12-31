//! Small parts of `run_tp.rs` (the polarity of a link, the BioTransformer request, the ion and the time of the parent), split out to keep that file under its limit.

use super::{parent_check, polarity_of, read_parent, LinkParent, Series, Value};
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{parse, Out};
use mzlab_feat::hypo::{biot, HypoParams};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::series_parent;
use mzlab_feat::tp::TpRoles;

/// BioTransformer by file exchange, one request `{"parent": TEXT}` or `{"read": CSV}` (`hypo::biot`): the first gives the SMILES line the tool takes (of a
/// parent file as `read_parent` reads it that holds a SMILES), the second the `imported/1` list of an output file, with the rows it left out.
pub fn biot_text(request: &str) -> Result<String> {
    let v = parse(request.as_bytes())?;
    if let Some(csv) = v.get("read").and_then(Value::str) {
        return Ok(biot::list_json(&biot::read_csv(csv)?));
    }
    let text = v.get("parent").and_then(Value::str).unwrap_or("");
    biot::export_input(&read_parent(text.as_bytes())?.smiles)
}

/// The polarity of a link: a plan that does not write it over a detection that took both lets the files decide (`mzlab_feat::nature`, as `flow run`).
pub(super) fn link_polarity<I: ReadAt>(
    given: Option<f64>,
    recipe: &mut Recipe,
    indexes: &[Index<I>],
) -> i8 {
    let open = mzlab_feat::nature::open_polarity(
        recipe.detect.polarity,
        &mzlab_feat::nature::of_indexes(indexes),
    );
    let polarity = polarity_of(given.or(open.map(f64::from)), recipe);
    recipe.detect.polarity = Some(polarity);
    polarity
}

/// The parent as the interpretation reads it (`series_parent::parent`): the SMILES or the neutral formula, the adduct of its products and the time.
pub fn parent_json(p: &LinkParent, adduct: &str, rt: f64) -> String {
    let mut o = Out::default();
    o.raw("{");
    if p.smiles.is_empty() {
        o.raw("\"neutral\":").str(p.formula);
    } else {
        o.raw("\"smiles\":").str(p.smiles);
    }
    o.raw(",\"adduct\":").str(adduct);
    o.raw(",\"rt\":").num(rt);
    if !p.profile.is_empty() {
        o.raw(",\"profile\":").str(p.profile);
    }
    o.raw("}");
    o.0
}

/// The adduct the hypotheses were made as (by polarity when they name none) and the m/z of the ion of the parent as that adduct.
pub(super) fn parent_ion(
    p: &LinkParent,
    hp: &HypoParams,
    polarity: i8,
) -> Result<(&'static str, f64)> {
    let adduct = hp
        .adduct
        .unwrap_or(if polarity < 0 { "[M-H]-" } else { "[M+H]+" });
    Ok((adduct, parent_mz(p, adduct)?))
}

/// The m/z of the ion of the parent.
pub(super) fn parent_mz(p: &LinkParent, adduct: &str) -> Result<f64> {
    let parent = series_parent::parent(&parent_json(p, adduct, 0.0))
        .map_err(|e| Error::new("error.interp.failed").with("detail", e))?;
    Ok(parent.mz)
}

/// The parent row of the link (`parent_check::resolve_in`): the time of the plan or of the file, and the mass uncertainty the plan gives or the check of the files.
pub(super) fn chosen_parent<I: ReadAt>(
    table: &[u8],
    mz: f64,
    p: &LinkParent,
    roles: &TpRoles,
    series: &mut Series<I>,
) -> Result<parent_check::Chosen> {
    let files = series.indexes.len();
    let open = &mut *series.open;
    parent_check::resolve_in(
        table,
        mz,
        p.rt,
        roles,
        (p.mass_unc, series.lists),
        (files, open),
    )
}
