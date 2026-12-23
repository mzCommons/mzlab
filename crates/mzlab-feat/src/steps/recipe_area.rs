//! How `features.detect` measures a row, on the recipe: `area_from`, `area_base` and `stitch`, the part of `recipe_map` for the areas and the pieces of a trace.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use crate::recipe::Recipe;

/// True for the parameters of this module.
pub(super) fn owns(k: &str) -> bool {
    matches!(k, "area_from" | "area_base" | "stitch")
}

/// `area_from` (`channel`; `window`, the sum of the quality trace; `xic`, its trapezoid on the real retention times), `area_base` (`foot`, from the
/// base of each peak; `zero`, down to zero) and `stitch` (`strict` or `wide`). Detected rows and filled cells take the same area.
pub(super) fn set(r: &mut Recipe, step: &str, k: &str, v: &Value) -> Result<()> {
    let q = &mut r.steps.quality;
    match (k, v.str()) {
        ("area_from", Some("channel")) => (q.area_window, q.area_xic) = (false, false),
        ("area_from", Some("window")) => (q.area_window, q.area_xic) = (true, false),
        ("area_from", Some("xic")) => (q.area_window, q.area_xic) = (false, true),
        ("area_base", Some("foot")) => q.area_foot = true,
        ("area_base", Some("zero")) => q.area_foot = false,
        ("stitch", Some("strict")) => r.detect.stitch_wide = false,
        ("stitch", Some("wide")) => r.detect.stitch_wide = true,
        _ => {
            return Err(Error::new("err.flow.param.type")
                .with("instance", step)
                .with("param", k)
                .with("detail", mzlab_core::flow::value_text(v)))
        }
    }
    r.fill.xic = r.steps.quality.area_xic;
    r.fill.foot = r.steps.quality.area_foot;
    Ok(())
}

/// The values `r` holds.
pub(super) fn values(r: &Recipe, v: &mut Vec<(&'static str, Value)>) {
    let q = &r.steps.quality;
    let from = match (q.area_window, q.area_xic) {
        (_, true) => "xic",
        (true, _) => "window",
        _ => "channel",
    };
    let base = if q.area_foot { "foot" } else { "zero" };
    let stitch = if r.detect.stitch_wide {
        "wide"
    } else {
        "strict"
    };
    for (k, x) in [("area_from", from), ("area_base", base), ("stitch", stitch)] {
        v.push((k, Value::Str(x.into())));
    }
}
