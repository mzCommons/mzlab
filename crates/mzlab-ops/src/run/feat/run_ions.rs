//! The table of the files "per ion" for `tp.link`: its ions that sit inside the family of another row become rows of their own for the products.

use mzlab_core::budget::MemBudget;
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_feat::recipe::{Mode, Recipe};
use mzlab_feat::slabs::{align_and_fill_stored, Stored};
use mzlab_feat::table::Aligned;

/// The table of the files "per ion", when the table of the series is "per family" (the recipe says it): the ions of the families become rows of their own for
/// the products (`Aligned::append_family_ions`). None when the table has one row per ion already or the series is MRM.
pub fn family_ions<I: ReadAt>(
    recipe: &Recipe,
    peaks: &mut dyn Stored,
    open: &mut dyn FnMut(usize) -> Result<Index<I>>,
    budget: &MemBudget,
) -> Result<Option<Aligned>> {
    if recipe.mode != Mode::Family {
        return Ok(None);
    }
    let per_ion = Recipe {
        mode: Mode::Ion,
        ..recipe.clone()
    };
    let (ions, _) = align_and_fill_stored(peaks, budget, &per_ion, |k| open(k))?;
    Ok(Some(ions))
}
