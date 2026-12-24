//! The profile `lr` of the recipe: the same pipeline on the unit axis (low-resolution full scan of a triple quadrupole). The index says which profile
//! a file needs (`Index::hr1`); every tolerance of m/z is in Da (`axis::da`), the lobes of the Fourier transform are not looked for, the isotopes
//! are only a +1 registration and the +2 step of Cl/Br, the families have the nominal steps of the adducts and the losses.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use crate::axis::{da, estimate_defect, MassAxis, LR_TOL, LR_TRACE};
use crate::known;
use crate::recipe::Recipe;
use crate::trace::Params;

/// Noise floor and minimum height of the unit profile (counts per second of a triple quadrupole); the preview proposes the ones of each file.
pub const LR_FLOOR: f64 = 3e3;
pub const LR_MIN_HEIGHT: f64 = 7e3;
/// Noise gates of the unit recipe of a file (`lrnoise`): the lowest apex over the noise of the flanks (the usual limit of detection) and the narrowest row
/// kept, as a share of the typical peak width of the file. The width gate is off: on the real series of the demo it drops a documented product whose
/// peak is sharp, so it is a choice of the user (`min_width` of `features.detect`).
pub const LR_MIN_WIDTH: f64 = 0.0;
pub const LR_MIN_SNR: f64 = 3.0;
/// Lowest evidence of a row where the levels are the measured ones (`evidence`), sigmas.
pub const LR_MIN_SIGMA: f64 = 5.0;
/// The same with the constants (the Dig and the product screening), which look for weak products: the usual limit of detection. On the demo series it drops six rows
/// in seven and one weak peak of a known product (396 at 12.34 min); 2 keeps that peak and lets the noise of one more random parent through.
pub const LR_DIG_MIN_SIGMA: f64 = 3.0;
/// The `nominal` preset of `features.detect`: low-mass products of a triple quadrupole sit at a few thousand counts per second, under the `lr` height, and the centroid of
/// an ion scatters by 0.1-0.2 Da, past the default reach of the grid merge. Floor and height are a third and 0.36 of the `lr` ones; a lower floor lets noise rows in.
pub const NOMINAL_FLOOR: f64 = 1e3;
pub const NOMINAL_MIN_HEIGHT: f64 = 2.5e3;
pub const NOMINAL_GRID_TOUCH: f64 = 0.25;
/// Width of the bins of the comparison of two MS2 spectra at unit resolution, m/z.
const LR_MS2_BIN: f64 = 0.5;

impl Params {
    /// Detection on the unit axis with the mass defect `defect` of the file.
    pub fn lr(defect: f64) -> Params {
        Params {
            floor: LR_FLOOR,
            min_height: LR_MIN_HEIGHT,
            axis: MassAxis::Da { defect },
            ..Params::default()
        }
    }
}

impl Recipe {
    /// The recipe of the unit profile: `defect`, `floor` and `min_height` come from the preview of the file.
    pub fn lr(defect: f64, floor: f64, min_height: f64) -> Recipe {
        let mut r = Recipe {
            detect: Params {
                floor,
                min_height,
                ..Params::lr(defect)
            },
            ..Recipe::default()
        };
        // the evidence for window and wide is high resolution; the unit profile keeps the channel area (not the `xic` default of the high-resolution recipe) and the strict stitch
        r.detect.stitch_wide = false;
        r.steps.quality.area_window = false;
        r.steps.quality.area_xic = false;
        r.fill.xic = false;
        r.steps.quality.window_ppm = da(LR_TRACE);
        r.steps.resolve.window_ppm = da(LR_TRACE);
        r.steps.resolve.bin = LR_MS2_BIN;
        r.steps.iso.tol_ppm = da(LR_TOL);
        r.steps.iso.max_charge = 1;
        r.steps.ms2.tol_ppm = da(LR_TOL);
        r.steps.ms2.default_half_window = 0.5;
        r.fam.trace_ppm = da(LR_TRACE);
        r.fam.rules.ppm = 0.0;
        r.fam.rules.abs_da = LR_TOL;
        r.align.ion.ppm = da(LR_TOL);
        r.align.ion.max_ppm_span = da(2.0 * LR_TOL);
        r.rt.crowd_ppm = da(LR_TOL);
        r.rt.min_height = min_height;
        r.fill.ppm = da(LR_TOL);
        r.fill.floor = floor;
        r
    }

    /// The `nominal` profile on a unit-axis recipe (the values of the preset `nominal` of `features.detect`; a test keeps the two equal): a lower floor and height for low-mass
    /// products and a wider grid merge. A high-resolution recipe is left alone and `false` says so; `preset` keeps the ask either way, for the report.
    pub fn nominal(&mut self) -> bool {
        self.preset = Some("nominal");
        if !self.detect.axis.is_da() {
            return false;
        }
        self.detect.floor = NOMINAL_FLOOR;
        self.detect.min_height = NOMINAL_MIN_HEIGHT;
        self.floor_basis = None;
        self.min_height_basis = None;
        self.detect.min_snr = LR_MIN_SNR;
        // the user asked for the weakest products
        self.detect.min_sigma = 0.0;
        self.detect.grid_touch = NOMINAL_GRID_TOUCH;
        true
    }

    /// The recipe the data of an index need: the default one at high resolution, the unit profile (mass defect measured here) otherwise.
    pub fn for_index<R: ReadAt>(index: &mut Index<R>) -> Result<Recipe> {
        Recipe::for_index_in(index, Recipe::default().detect.polarity)
    }

    /// `for_index` on the MS1 scans of `polarity` (None = all), the polarity the recipe then detects in.
    pub fn for_index_in<R: ReadAt>(index: &mut Index<R>, polarity: Option<i8>) -> Result<Recipe> {
        let mut base = Recipe::default();
        base.detect.polarity = polarity;
        let Some(si) = index.survey_of(polarity) else {
            return Ok(base);
        };
        if index.hr1() {
            return Ok(base);
        }
        // the strong peaks give the defect: a file of small numbers has them under the constant
        let strong = (crate::params::section_top(index, si)? / 100.0).min(LR_FLOOR);
        let defect = known::or_measure(index, si, (known::DEFECT, strong), |index| {
            Ok(estimate_defect(index, si, strong)?.map(|d| [d, 0.0, 0.0]))
        })?
        .map_or(0.0, |d| d[0]);
        let floor = profile_floor(index, si)?.unwrap_or(LR_FLOOR);
        let mut r = Recipe::lr(defect, floor, LR_MIN_HEIGHT);
        r.detect.polarity = polarity;
        r.detect.min_width = LR_MIN_WIDTH;
        r.detect.min_snr = LR_MIN_SNR;
        r.detect.min_sigma = LR_DIG_MIN_SIGMA;
        Ok(r)
    }

    /// `for_index_in` with the floor and the minimum height of a unit-resolution file measured on its own intensities, the numbers `estimate` proposes (owner decision
    /// 7 Dec; `params_height::unit_levels`). The recipe of `features`, the Pipeline and the Flow steps; the Dig and the transformation-product screening keep the constants
    /// (`for_index_in`), since a weak product would fall under a measured height.
    pub fn for_index_measured_in<R: ReadAt>(
        index: &mut Index<R>,
        polarity: Option<i8>,
    ) -> Result<Recipe> {
        let mut r = Recipe::for_index_in(index, polarity)?;
        r.measure_levels(index)?;
        Ok(r)
    }

    /// The levels of a unit-resolution recipe replaced by the measured ones; a high-resolution recipe, an explicit value written later and a file with no noise lump
    /// (the constants stay, no basis is kept) are left alone.
    pub fn measure_levels<R: ReadAt>(&mut self, index: &mut Index<R>) -> Result<()> {
        if !self.detect.axis.is_da() {
            return Ok(());
        }
        self.detect.min_sigma = LR_MIN_SIGMA;
        let Some(si) = index.survey_of(self.detect.polarity) else {
            return Ok(());
        };
        let Some(l) = crate::params_height::unit_levels(index, si, is_profile(index, si))? else {
            return Ok(());
        };
        self.detect.floor = l.floor;
        self.fill.floor = l.floor;
        self.detect.min_height = l.min_height;
        self.min_height_basis = Some((l.noise.mode, l.noise.sigma));
        self.floor_basis = Some((l.noise.mode, l.noise.sigma, l.sigmas));
        Ok(())
    }

    /// `for_index` with the floor and the minimum height of a high-resolution file estimated from its noise, upwards or downwards
    /// (`params_height::high_levels`; `min_height_basis` and `floor_basis` keep the lump), and its m/z tolerances left to the files of the series (`mztol`).
    /// Used by the Flow steps; an explicit value of the plan replaces it afterwards.
    pub fn for_index_estimated<R: ReadAt>(index: &mut Index<R>) -> Result<Recipe> {
        Recipe::for_index_estimated_in(index, Recipe::default().detect.polarity)
    }

    /// `for_index_estimated` on the MS1 scans of `polarity` (`features.estimate` on a negative file).
    pub fn for_index_estimated_in<R: ReadAt>(
        index: &mut Index<R>,
        polarity: Option<i8>,
    ) -> Result<Recipe> {
        let mut r = Recipe::for_index_in(index, polarity)?;
        r.finish_estimated(index)?;
        Ok(r)
    }

    /// `for_index_estimated_in` with the measured levels of a unit-resolution file (`for_index_measured_in`).
    pub fn for_index_estimated_measured_in<R: ReadAt>(
        index: &mut Index<R>,
        polarity: Option<i8>,
    ) -> Result<Recipe> {
        let mut r = Recipe::for_index_in(index, polarity)?;
        r.measure_levels(index)?;
        r.finish_estimated(index)?;
        Ok(r)
    }

    fn finish_estimated<R: ReadAt>(&mut self, index: &mut Index<R>) -> Result<()> {
        let r = self;
        if !index.hr1() {
            return Ok(());
        }
        r.mz_auto = crate::mztol::Auto::ALL;
        if let Some(si) = index.survey_of(r.detect.polarity)
            && let Some(l) = crate::params_height::high_levels(index, si)?
        {
            r.set_high_levels(&l);
            r.measure_mz_tol(index, si)?;
        }
        Ok(())
    }

    /// The m/z tolerance of the detection from the scatter of the centroids of the file, never below the constant.
    pub(crate) fn measure_mz_tol<R: ReadAt>(
        &mut self,
        index: &mut Index<R>,
        si: usize,
    ) -> Result<()> {
        if let Some((sigma, n)) = crate::mzscatter::measure(index, si, self.detect.min_height)? {
            let tol = libm::ceil(crate::mzscatter::SIGMAS * sigma * 10.0) / 10.0;
            let crowded =
                tol > crate::mzscatter::FOURIER_MAX && crate::post::is_fourier(index, None);
            if tol > crate::recipe::MZ_TOL && !crowded {
                self.set_mz_tol(tol.min(crate::mzscatter::TOL_MAX));
                self.mz_tol_basis = Some((sigma, n));
            }
        }
        Ok(())
    }

    /// The measured levels of a high-resolution file, with the noise lump they come from.
    pub(crate) fn set_high_levels(&mut self, l: &crate::params_height::UnitLevels) {
        self.detect.floor = l.floor;
        self.fill.floor = l.floor;
        self.detect.min_height = l.min_height;
        self.rt.min_height = l.min_height;
        self.min_height_basis = Some((l.noise.mode, l.noise.sigma));
        self.floor_basis = Some((l.noise.mode, l.noise.sigma, l.sigmas));
    }
}

/// Whether the MS1 scans of section `si` are mostly profile (a per-point floor, `params_height::unit_levels`).
fn is_profile<R: ReadAt>(index: &Index<R>, si: usize) -> bool {
    let level = index.sections[si].level;
    let mut seen = index
        .scans
        .iter()
        .filter(|s| s.level == level)
        .take(PROBE_SCANS);
    let (n, profile) = seen
        .by_ref()
        .fold((0, 0), |(n, p), s| (n + 1, p + usize::from(s.profile)));
    n > 0 && 2 * profile >= n
}

/// Scans looked at to tell a profile file from a centroided one.
const PROBE_SCANS: usize = 50;

/// The per-point floor of a file of profile scans: the mode of its noise lump. A peak is then many points, and the 3 sigma floor made for one centroid
/// per peak cuts its flanks (rows split or lost); the intensity of a centroid is an area and keeps `LR_FLOOR`. `None` for a centroided file, a lump
/// that is not found, or one above `LR_FLOOR`.
fn profile_floor<R: ReadAt>(index: &mut Index<R>, si: usize) -> Result<Option<f64>> {
    let level = index.sections[si].level;
    let mut seen = index
        .scans
        .iter()
        .filter(|s| s.level == level)
        .take(PROBE_SCANS);
    let (n, profile) = seen
        .by_ref()
        .fold((0, 0), |(n, p), s| (n + 1, p + usize::from(s.profile)));
    if n == 0 || 2 * profile < n {
        return Ok(None);
    }
    Ok(crate::params_height::lump(index, si)?
        .map(|n| n.mode)
        .filter(|&m| m < LR_FLOOR))
}
