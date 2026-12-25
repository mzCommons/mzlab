//! The preview of one file: the detection with the recipe, the values it proposes with their proofs, and three example traces. Read on what the detection
//! reads. Called by the page and the app (`preview`) and by `features.estimate` (`run_estimate`).

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_feat::lrscreen::centroids_of;
use mzlab_feat::params_bands::preview_banded;
use mzlab_feat::params_height::{section_noise, with_detection_floor};
use mzlab_feat::recipe::Recipe;

/// Preview of one file (see `mzlab_feat::params`): the floor of the recipe is used if it was given, else the one estimated from the intensities.
pub fn preview<R: ReadAt>(index: &mut Index<R>, r: &Recipe, floor_given: bool) -> Result<String> {
    preview_with(index, r, floor_given, None)
}

/// `preview` with the `bands` member when a `width` is given, on what the detection reads: the centroids of a file `r` centroids (the points of a
/// profile are several traces of one ion, and the spread of their m/z is the width of the peak).
pub(super) fn preview_with<R: ReadAt>(
    index: &mut Index<R>,
    r: &Recipe,
    floor_given: bool,
    width: Option<f64>,
) -> Result<String> {
    if let Some(mut c) = centroids_of(index, r)? {
        return preview_plain(&mut c.index, r, floor_given, width);
    }
    preview_plain(index, r, floor_given, width)
}

fn preview_plain<R: ReadAt>(
    index: &mut Index<R>,
    r: &Recipe,
    floor_given: bool,
    width: Option<f64>,
) -> Result<String> {
    let mut p = r.detect.clone();
    if !floor_given
        && let Some(si) = index.survey_of(p.polarity)
        && let Some(n) = section_noise(index, si)?
    {
        p.floor = with_detection_floor(index, si, p.axis.is_da(), n).floor;
    }
    preview_banded(index, &p, width)
}
