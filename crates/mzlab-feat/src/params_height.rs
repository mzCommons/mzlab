//! The minimum height of a feature proposed from the noise lump of the intensities (`params::noise_from_hist`): used by `Recipe::for_index` at high
//! resolution, by the preview and by the Flow steps (the proof of the estimate).

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Out;

use crate::params::{intensity_hist, noise_from_hist, Noise};

/// The minimum height of a feature is this many times the mode of the noise lump (the weak tier goes down to 3 times, `recipe::WEAK_RATIO`).
pub const MIN_HEIGHT_FACTOR: f64 = 10.0;

/// The highest floor of a high-resolution file, times the mode of its noise lump: the weak tier starts there (`recipe::WEAK_RATIO` of the minimum height).
pub const FLOOR_FACTOR: f64 = 3.0;

/// The minimum height of a high-resolution file from its noise lump: `MIN_HEIGHT_FACTOR` times its mode, to two figures. It goes below the constant too: the
/// counts of a time-of-flight file are thousands of times smaller than the ones of an Orbitrap.
pub fn min_height_from_noise(n: &Noise) -> f64 {
    min_height_above(n, 0.0)
}

/// The floor of a high-resolution file from its noise lump, to four figures, and the sigmas above the mode where it lies: `FLOOR_SIGMAS`, or fewer when the
/// lump is so wide that the floor would pass `FLOOR_FACTOR` times the mode.
pub fn floor_from_noise(n: &Noise) -> (f64, f64) {
    let top = FLOOR_FACTOR * n.mode;
    if n.floor <= top {
        return (four_figures(n.floor), crate::params::FLOOR_SIGMAS);
    }
    let sigmas = libm::log10(FLOOR_FACTOR) / n.sigma;
    (four_figures(top), libm::round(sigmas * 100.0) / 100.0)
}

/// `min_height_from_noise` with a lower bound: the unit axis never goes below its default (`LR_MIN_HEIGHT`).
pub fn min_height_above(n: &Noise, lowest: f64) -> f64 {
    let raw = MIN_HEIGHT_FACTOR * n.mode;
    let unit = libm::pow(10.0, libm::floor(libm::log10(raw.max(1.0))) - 1.0);
    (libm::round(raw / unit) * unit).max(lowest)
}

/// The noise floor and the minimum height of a file, measured on its own intensities: what `estimate` proposes for them. At unit resolution `sigmas` is how far
/// above the mode of the noise lump the floor sits (`FLOOR_SIGMAS`; 0 on profile scans, where a peak is many points and a 3 sigma floor cuts its flanks, so the
/// floor is the mode itself).
pub struct UnitLevels {
    pub floor: f64,
    pub min_height: f64,
    pub noise: Noise,
    pub sigmas: f64,
}

/// `x` to four significant figures, as `estimate` proposes its medians.
fn four_figures(x: f64) -> f64 {
    let unit = libm::pow(10.0, libm::floor(libm::log10(x.abs().max(1e-9))) - 3.0);
    libm::round(x / unit) * unit
}

/// The levels of the MS1 section `si`; `None` when the histogram has no noise lump (the constants of the unit profile then stay).
pub fn unit_levels<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    profile: bool,
) -> Result<Option<UnitLevels>> {
    let h = intensity_hist(index, si)?;
    Ok(noise_from_hist(&h).map(|noise| {
        let sigmas = if profile {
            0.0
        } else {
            crate::params::FLOOR_SIGMAS
        };
        UnitLevels {
            floor: if profile {
                noise.mode
            } else {
                four_figures(noise.floor)
            },
            min_height: min_height_above(&noise, crate::recipe_lr::LR_MIN_HEIGHT),
            noise,
            sigmas,
        }
    }))
}

/// The levels of the MS1 section `si` of a high-resolution file; `None` when the histogram has no noise lump (the constants then stay).
pub fn high_levels<R: ReadAt>(index: &mut Index<R>, si: usize) -> Result<Option<UnitLevels>> {
    let h = intensity_hist(index, si)?;
    Ok(noise_from_hist(&h).map(|noise| {
        let (floor, sigmas) = floor_from_noise(&noise);
        UnitLevels {
            floor,
            min_height: min_height_from_noise(&noise),
            noise,
            sigmas,
        }
    }))
}

/// The `min_height` member of the preview: `{value, factor, mode}`, `null` without a noise lump.
pub fn min_height_json(o: &mut Out, noise: Option<&Noise>, unit: bool) {
    o.raw(",\"min_height\":");
    match noise {
        Some(n) => {
            o.raw("{\"value\":")
                .num(min_height_above(
                    n,
                    if unit {
                        crate::recipe_lr::LR_MIN_HEIGHT
                    } else {
                        0.0
                    },
                ))
                .raw(",\"factor\":")
                .num(MIN_HEIGHT_FACTOR);
            o.raw(",\"mode\":").num(n.mode).raw("}");
        }
        None => {
            o.raw("null");
        }
    }
}
