//! The minimum height of a feature proposed from the noise lump of the intensities (`params::noise_from_hist`): used by `Recipe::for_index` at high
//! resolution, by the preview and by the Flow steps (the proof of the estimate).

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Out;

use crate::known;
use crate::params::{intensity_hist, noise_from_hist, section_top, Hist, Noise};
use crate::trace_base::filled;

/// The minimum height of a feature is this many times the mode of the noise lump (the weak tier goes down to 3 times, `recipe::WEAK_RATIO`).
pub const MIN_HEIGHT_FACTOR: f64 = 10.0;

/// The same for a unit-resolution file: lower, because `evidence` drops the rows that noise makes and a higher one costs weak products.
pub const UNIT_HEIGHT_FACTOR: f64 = 5.0;

/// The highest floor of a high-resolution file, times the mode of its noise lump: the weak tier starts there (`recipe::WEAK_RATIO` of the minimum height).
pub const FLOOR_FACTOR: f64 = 3.0;

/// The minimum height of a high-resolution file from its noise lump: `MIN_HEIGHT_FACTOR` times its mode, to two figures. It goes below the constant too: the
/// counts of a time-of-flight file are thousands of times smaller than the ones of an Orbitrap.
pub fn min_height_from_noise(n: &Noise) -> f64 {
    two_figures(MIN_HEIGHT_FACTOR * n.mode)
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

/// The part of the highest intensity of a file that its minimum height never has to pass, where that is less than the default.
const LEAST_SHARE: f64 = 2.5e-3;

/// The lowest minimum height of a unit-resolution file whose highest intensity is `top`: the default (`LR_MIN_HEIGHT`), or a four-hundredth of `top` when that is
/// less. A file with small numbers (weak counts, intensities scaled to 1) would have no feature over the default.
pub fn unit_least_height(top: f64) -> f64 {
    two_figures(LEAST_SHARE * top).min(crate::recipe_lr::LR_MIN_HEIGHT)
}

/// The minimum height of a unit-resolution file: `UNIT_HEIGHT_FACTOR` times the mode of its noise lump, never below `unit_least_height`.
pub fn unit_min_height(n: &Noise, top: f64) -> f64 {
    two_figures(UNIT_HEIGHT_FACTOR * n.mode).max(unit_least_height(top))
}

fn two_figures(raw: f64) -> f64 {
    if !(raw > 0.0 && raw.is_finite()) {
        return raw;
    }
    let unit = libm::pow(10.0, libm::floor(libm::log10(raw)) - 1.0);
    libm::round(raw / unit) * unit
}

/// A lump wider than this (decades) on a Fourier-transform file is no noise of one scan: it pools scans of different levels.
const POOLED_SIGMA: f64 = 0.45;
/// Scans read for the noise of the single scans, at most, and the peaks one needs to tell its own.
const NOISE_SCANS: usize = 64;
const NOISE_PEAKS: usize = 20;
/// Fewest scans that tell the noise of a file.
const NOISE_LEVELS: usize = 5;
/// The intensity below which a scan keeps this share of its peaks is its noise level: where the lump of a file of even scans has its mode.
const NOISE_SHARE: f64 = 0.2;

/// The noise lump of the MS1 section `si` with the histogram `h`. The noise of an image-current detector is written divided by the fill time of the scan, so it
/// rises with the ion current, up to a hundred times over in one run. The lump of all scans then lies on real ions: its place is taken by the median noise of
/// the single scans, if lower.
pub fn noise_of<R: ReadAt>(index: &mut Index<R>, si: usize, h: &Hist) -> Result<Option<Noise>> {
    let Some(n) = noise_from_hist(h) else {
        return Ok(None);
    };
    if n.sigma <= POOLED_SIGMA || !crate::post::is_fourier(index, None) {
        return Ok(Some(n));
    }
    let mode = match scan_noise(index, si)? {
        Some(x) if x < n.mode => x,
        _ => return Ok(Some(n)),
    };
    Ok(Some(Noise {
        floor: n.floor / n.mode * mode,
        mode,
        sigma: n.sigma,
    }))
}

fn numbers(n: Noise) -> [f64; 3] {
    [n.floor, n.mode, n.sigma]
}

fn noise_in([floor, mode, sigma]: [f64; 3]) -> Noise {
    Noise { floor, mode, sigma }
}

/// `noise_from_hist` of the intensities of the section `si`, measured once (`known`).
pub(crate) fn lump<R: ReadAt>(index: &mut Index<R>, si: usize) -> Result<Option<Noise>> {
    let n = known::or_measure(index, si, (known::LUMP, 0.0), |index| {
        Ok(noise_from_hist(&intensity_hist(index, si)?).map(numbers))
    })?;
    Ok(n.map(noise_in))
}

/// `noise_of` with the histogram of the section `si`, measured once (`known`).
pub fn section_noise<R: ReadAt>(index: &mut Index<R>, si: usize) -> Result<Option<Noise>> {
    let fourier = f64::from(u8::from(crate::post::is_fourier(index, None)));
    let n = known::or_measure(index, si, (known::NOISE, fourier), |index| {
        let h = intensity_hist(index, si)?;
        Ok(noise_of(index, si, &h)?.map(numbers))
    })?;
    Ok(n.map(noise_in))
}

/// Median over evenly spaced scans of the noise level of each (`NOISE_SHARE`), a scan counting for its peaks as in the lump: the empty scans before and after
/// the gradient do not set it. `None` with fewer than `NOISE_LEVELS` scans that can tell.
fn scan_noise<R: ReadAt>(index: &mut Index<R>, si: usize) -> Result<Option<f64>> {
    let n = index.sections[si].n_scans;
    let step = n.div_ceil(NOISE_SCANS).max(1);
    let mut lut = filled(n, u32::MAX)?;
    for (k, x) in lut.iter_mut().step_by(step).enumerate() {
        *x = k as u32;
    }
    let mut seen: Vec<Vec<f64>> = (0..n.div_ceil(step)).map(|_| Vec::new()).collect();
    index.each_peak_for(si, &lut, |k, _, y| {
        if y > 0.0 {
            seen[k].push(y);
        }
    })?;
    seen.retain(|v| v.len() >= NOISE_PEAKS);
    let mut levels: Vec<(f64, usize)> = seen
        .iter_mut()
        .map(|v| {
            let at = (v.len() as f64 * NOISE_SHARE) as usize;
            (*v.select_nth_unstable_by(at, f64::total_cmp).1, v.len())
        })
        .collect();
    if levels.len() < NOISE_LEVELS {
        return Ok(None);
    }
    crate::sortc::by(&mut levels, |a, b| a.0.total_cmp(&b.0));
    let half = levels.iter().map(|l| l.1).sum::<usize>().div_ceil(2);
    let mut run = 0;
    let at = levels.iter().find(|l| {
        run += l.1;
        run >= half
    });
    Ok(at.map(|l| l.0))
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
    let unit = libm::pow(10.0, libm::floor(libm::log10(x.abs().max(1e-30))) - 3.0);
    libm::round(x / unit) * unit
}

/// The levels of the MS1 section `si`; `None` when the histogram has no noise lump (the constants of the unit profile then stay).
pub fn unit_levels<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    profile: bool,
) -> Result<Option<UnitLevels>> {
    let top = section_top(index, si)?;
    Ok(lump(index, si)?.map(|noise| {
        // a centroid floor above the minimum height would cut every weak product: capped as at high resolution
        let (floor, sigmas) = if profile {
            (noise.mode, 0.0)
        } else {
            floor_from_noise(&noise)
        };
        UnitLevels {
            floor,
            min_height: unit_min_height(&noise, top),
            noise,
            sigmas,
        }
    }))
}

/// `noise` with the floor the detection takes from it (`unit_levels`, `high_levels`) in place of mode + 3 sigma: on a wide lump that one passes the minimum
/// height, and proposing it would cut the features the minimum height keeps.
pub fn with_detection_floor<R: ReadAt>(
    index: &Index<R>,
    si: usize,
    unit: bool,
    noise: Noise,
) -> Noise {
    // the share of profile scans the recipe reads (`recipe_lr.rs`), on the same first scans
    let level = index.sections[si].level;
    let first = index.scans.iter().filter(|s| s.level == level).take(50);
    let (profile, scans) = first.fold((0, 0), |(p, n), s| (p + usize::from(s.profile), n + 1));
    let floor = if unit && crate::lrscreen::is_profile(profile, scans) {
        noise.mode
    } else {
        floor_from_noise(&noise).0
    };
    Noise { floor, ..noise }
}

/// The levels of the MS1 section `si` of a high-resolution file; `None` when the histogram has no noise lump (the constants then stay).
pub fn high_levels<R: ReadAt>(index: &mut Index<R>, si: usize) -> Result<Option<UnitLevels>> {
    Ok(section_noise(index, si)?.map(|noise| {
        let (floor, sigmas) = floor_from_noise(&noise);
        UnitLevels {
            floor,
            min_height: min_height_from_noise(&noise),
            noise,
            sigmas,
        }
    }))
}

/// The `min_height` member of the preview: `{value, factor, mode}`, `null` without a noise lump. `unit`: the highest intensity of a unit-resolution file.
pub fn min_height_json(o: &mut Out, noise: Option<&Noise>, unit: Option<f64>) {
    o.raw(",\"min_height\":");
    match noise {
        Some(n) => {
            let (value, factor) = if let Some(top) = unit {
                (unit_min_height(n, top), UNIT_HEIGHT_FACTOR)
            } else {
                (min_height_from_noise(n), MIN_HEIGHT_FACTOR)
            };
            o.raw("{\"value\":")
                .num(value)
                .raw(",\"factor\":")
                .num(factor);
            o.raw(",\"mode\":").num(n.mode).raw("}");
        }
        None => {
            o.raw("null");
        }
    }
}

#[cfg(test)]
#[path = "params_height_tests.rs"]
mod tests;
