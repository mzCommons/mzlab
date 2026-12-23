//! `features.estimate@1` of one indexed file, for `flow run` and for the page: the values the Pipeline panel proposes (noise floor, minimum height, m/z
//! tolerance, peak width, RT tolerance, dead time, mass defect), measured by `run::preview`. The text is `estimates/1`, the preview without the histograms
//! and the example traces; each value keeps the numbers it comes from. What the plan does not write (polarity, axis, the unit profile) comes from the
//! file, the rule of `mzlab_feat::nature`. Called by `mzlab-cli` (`flow_estimate.rs`) and by the bridge (`flow_estimate` of `lib.rs`).

use mzlab_core::error::Result;
use mzlab_core::flow::value_text;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{parse, Value};
use mzlab_feat::nature::{estimate, of_indexes, polarity_estimate};
use mzlab_feat::params_bands::preview_banded;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::steps::recipe_map;

use super::lr_note::{note_of, notices_value, Notice};
use super::nominal_note::{member_of, split_cuts};

/// The members of the preview that are measurements; the histograms and the example traces are drawings for the panel.
const KEPT: &[&str] = &[
    "n",
    "noise",
    "min_height",
    "ppm",
    "fwhm",
    "rt_tol",
    "dead",
    "da",
    "defect",
    "anchors",
    "bands",
];

/// What the file decided: name, value and proof.
pub type Estimates = Vec<(String, Value, Value)>;

/// The `estimates/1` text of one file: its name, the polarity and axis it was measured with, the members of `KEPT` of the preview and, only when there
/// are any, the `cycle` (minutes), the `notices` of the file (`lr_note`) and the `nominal` member (the signature the `nominal` profile addresses, `nominal_note`).
pub fn estimate_text(
    recipe: &Recipe,
    name: &str,
    preview: &str,
    notices: &[Notice],
    nominal: Option<Value>,
    cycle: Option<f64>,
) -> Result<String> {
    let preview = parse(preview.as_bytes())?;
    let axis = if recipe.detect.axis.is_da() {
        "Da"
    } else {
        "ppm"
    };
    let mut doc = vec![
        ("schema".to_string(), Value::Str("estimates/1".into())),
        ("file".to_string(), Value::Str(name.to_string())),
        (
            "polarity".to_string(),
            Value::Num(recipe.detect.polarity.map_or(0.0, f64::from)),
        ),
        ("axis".to_string(), Value::Str(axis.into())),
    ];
    for k in KEPT {
        doc.extend(preview.get(k).map(|v| (k.to_string(), v.clone())));
    }
    // the median spacing of the MS1 scans, minutes: with the FWHM it gives the points of a peak (`min_points`)
    doc.extend(cycle.map(|c| ("cycle".to_string(), Value::Num(c))));
    if !notices.is_empty() {
        doc.push(("notices".to_string(), notices_value(notices)));
    }
    if let Some(v) = nominal {
        doc.push(("nominal".to_string(), v));
    }
    Ok(value_text(&Value::Obj(doc)))
}

/// The recipe a file is measured with: the profile and the polarity of the file (`nature`), then `given`, the parameters the plan writes. A value the
/// descriptor fills in is not a choice of the plan: a negative or unit-resolution file is measured as one. With the estimates of what the file decided.
pub fn recipe_of<R: ReadAt>(
    index: &mut Index<R>,
    given: &[(String, Value)],
) -> Result<(Recipe, Estimates)> {
    let written = |name: &str| given.iter().any(|(k, _)| k == name);
    let nature = of_indexes(std::slice::from_ref(index));
    let mut estimates = Vec::new();
    let polarity = match nature.polarity.filter(|_| !written("polarity")) {
        Some(p) => {
            estimates.push(polarity_estimate(p));
            Some(p)
        }
        None => crate::run::feat::run::written_polarity(given, Recipe::default().detect.polarity)?,
    };
    let mut recipe = Recipe::for_index_estimated_measured_in(index, polarity)?;
    if recipe.detect.axis.is_da() && !written("axis") {
        estimates.push(estimate(
            "axis",
            Value::Str("Da".into()),
            "unit resolution of the files",
        ));
    }
    recipe_map::apply(&mut recipe, "features.detect", given)?;
    Ok((recipe, estimates))
}

/// The parameters the plan writes that choose the recipe: without the cuts of the nominal note and the width of the bands, which only shape the text.
fn recipe_params(given: &[(String, Value)]) -> Vec<(String, Value)> {
    let (_, given) = split_cuts(given);
    given
        .into_iter()
        .filter(|(k, _)| k != "band_width")
        .collect()
}

/// What the file decides for its `features.estimate` (the estimates of `estimate_of`), without measuring it: what the record of a run made in the page says.
pub fn decided_of<R: ReadAt>(index: &mut Index<R>, given: &[(String, Value)]) -> Result<Estimates> {
    Ok(recipe_of(index, &recipe_params(given))?.1)
}

/// `features.estimate` of one file named `name` (the name of its source): the `estimates/1` text and what the file decided.
pub fn estimate_of<R: ReadAt>(
    index: &mut Index<R>,
    name: &str,
    given: &[(String, Value)],
) -> Result<(String, Estimates)> {
    let cuts = split_cuts(given).0;
    let width = given
        .iter()
        .find(|(k, _)| k == "band_width")
        .and_then(|(_, v)| v.f64())
        .filter(|w| *w >= 1.0);
    let (recipe, estimates) = recipe_of(index, &recipe_params(given))?;
    let p = banded_preview(index, &recipe, width)?;
    let notices = note_of(&recipe, index).notices;
    let nominal = member_of(index, &recipe, cuts)?;
    let cycle = mzlab_core::scanstats::ms1_cycle_min(&index.scans, recipe.detect.polarity);
    Ok((
        estimate_text(&recipe, name, &p, &notices, nominal, cycle)?,
        estimates,
    ))
}

/// `run::preview` of the file (the floor estimated from its intensities) with the `bands` member when a `width` is given (`band_width` of the step).
fn banded_preview<R: ReadAt>(
    index: &mut Index<R>,
    r: &Recipe,
    width: Option<f64>,
) -> Result<String> {
    let mut p = r.detect.clone();
    if let Some(si) = index.survey_of(p.polarity) {
        let h = mzlab_feat::params::intensity_hist(index, si)?;
        if let Some(n) = mzlab_feat::params_height::noise_of(index, si, &h)? {
            p.floor = n.floor;
        }
    }
    preview_banded(index, &p, width)
}
