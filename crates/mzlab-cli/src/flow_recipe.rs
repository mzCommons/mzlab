//! The recipe a lineage means (`rebuild`) and the one an alignment step runs with (`align_recipe`): the panel's recipe on the first index, the gap-filling floor
//! each file estimated on its own, then what the plan writes. Split from `flow_base.rs`.

use std::fs::File;

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::Job;
use mzlab_core::idxread::Index;
use mzlab_feat::recipe::Recipe;
use mzlab_ops::run::feat::run;
use mzlab_ops::run::feat::run::meta::{recipe_adjusted, Estimate};

use super::flow_indexes::Indexes;
use crate::flow::Lineage;

/// The recipe a lineage means: the one of the panel on its first index, then the parameters of each feature step. `ix` = the indexes the step opened.
pub(crate) fn rebuild(lin: &Lineage, ix: &Indexes) -> Result<Recipe> {
    let first = lin
        .first
        .as_ref()
        .ok_or_else(|| Error::new("err.flow.lineage"))?;
    let mut r = run::recipe_of_layers(&mut ix.of(first)?, &lin.layers)?;
    run::with_file_floors(
        &mut r,
        lin.index.len(),
        |k| ix.of(&lin.index[k]),
        &lin.layers,
    )?;
    Ok(r)
}

/// `rebuild` with the constants of the unit profile: the recipe of the Dig and of the product linking, where a weak product would fall under a measured height.
pub(crate) fn rebuild_fixed(lin: &Lineage, ix: &Indexes) -> Result<Recipe> {
    let first = lin
        .first
        .as_ref()
        .ok_or_else(|| Error::new("err.flow.lineage"))?;
    let mut r = run::recipe_of_layers_fixed(&mut ix.of(first)?, &lin.layers)?;
    run::with_file_floors_fixed(
        &mut r,
        lin.index.len(),
        |k| ix.of(&lin.index[k]),
        &lin.layers,
    )?;
    Ok(r)
}

/// The recipe and the estimates of a step of the alignment on `lin`: the one of `first`, the first index of its series, and, when `series` holds the
/// indexes of all its files, the gap-filling floor each file estimated on its own (`run::with_file_floors`), as its detection did.
pub(super) fn align_recipe(
    job: &Job,
    lin: &Lineage,
    first: &mut Index<File>,
    series: Option<&Indexes>,
) -> Result<(Recipe, Vec<Estimate>)> {
    let step = |e: Error| e.with("step", job.step.id);
    let mut base = run::recipe_of_layers(first, &lin.layers).map_err(step)?;
    if let Some(ix) = series {
        run::with_file_floors(&mut base, lin.index.len(), |k| ix.get(k), &lin.layers)
            .map_err(step)?;
    }
    // the m/z tolerances the plan leaves out come from the features of the files (`mztol`), read when the series is
    let (mut recipe, estimates) = recipe_adjusted(job, base, |r| match series {
        Some(_) => mzlab_feat::mztol::resolved(&mut super::Files(lin.peaks.clone()), r),
        None => Ok(r),
    })?;
    recipe.fill_gaps = job.step.id == "features.gapfill";
    Ok((recipe, estimates))
}

/// `made` of an alignment or a gap filling with what it says of its series: the memory it asks for (`mem_of`) and the side lobes it dropped per file
/// (`lobes_note`, the `file` of its record), read from the `.mzfeatf` it aligned as the page reads them (`job_meta`).
pub(super) fn noted(
    r: &crate::flow::FileRunner,
    recipe: &Recipe,
    peaks: Vec<std::path::PathBuf>,
    mut made: crate::flow::Made,
) -> Result<crate::flow::Made> {
    let (file, warnings) =
        run::meta::series_note(&mut super::Files(peaks.clone()), recipe, r.budget.job_mb())?;
    made.file = file;
    made.warnings.extend(warnings);
    made.mem = super::mem_of(r, recipe, peaks);
    Ok(made)
}
