//! The text of `trace::Params` in the recipe (its fingerprint). Used by `recipe` for the name of a `.mzfeatf`.

use crate::centwave::Peak;
use crate::trace::Params;

// The text of the recipe is built from this: the default peak model adds nothing, so the fingerprints of the files made before it exist keep their name.
impl std::fmt::Debug for Params {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("Params");
        d.field("polarity", &self.polarity)
            .field("floor", &self.floor)
            .field("min_points", &self.min_points)
            .field("min_height", &self.min_height)
            // the scan distance (missed scans + 1), the number this field held before it counted missed scans: same result, same fingerprint
            .field("max_gap", &(self.max_gap + 1))
            .field("long_trace", &self.long_trace)
            .field("axis", &self.axis)
            .field("budget", &self.budget);
        if self.merge_overlap != 0.0 {
            d.field("merge_overlap", &self.merge_overlap);
        }
        if self.stitch_wide {
            d.field("stitch_wide", &true);
        }
        if self.min_width != 0.0 {
            d.field("min_width", &self.min_width);
        }
        if self.grid_touch != crate::axis::LR_TOUCH {
            d.field("grid_touch", &self.grid_touch);
        }
        if self.mz_scale != 1.0 {
            d.field("mz_scale", &self.mz_scale);
        }
        if self.min_snr != 0.0 {
            d.field("min_snr", &self.min_snr);
        }
        if self.min_sigma != 0.0 {
            d.field("min_sigma", &self.min_sigma);
        }
        if self.peak != Peak::Minima {
            d.field("peak", &self.peak);
        }
        d.finish()
    }
}
