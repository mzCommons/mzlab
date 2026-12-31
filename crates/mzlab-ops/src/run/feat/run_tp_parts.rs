//! Two small parts of `run_tp.rs` (the polarity of a link, the BioTransformer request), split out to keep that file under its limit.

use super::{polarity_of, read_parent, Value};
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::parse;
use mzlab_feat::hypo::biot;
use mzlab_feat::recipe::Recipe;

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
