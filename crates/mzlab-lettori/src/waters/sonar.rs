//! The quadrupole positions of a SONAR run (`_sonar.inf`): each drift bin is a position of the scanning quadrupole. The two
//! `Calibration=mass,low_bin,centre_bin,high_bin` lines give, for two masses, the bins where the window begins and ends to pass them, and both are linear
//! in the bin. The spectra are summed over the bins, so each states the range all the positions cover.

use super::folder::{text, u32_at, Folder};
use super::inf::FunctionExt;

/// What the positions of a function cover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Window {
    /// Lower bound of the first position and upper bound of the last one (m/z).
    pub(super) low: f64,
    pub(super) high: f64,
    pub(super) positions: u32,
    /// Width of the window at the first position (m/z).
    pub(super) width: f64,
}

/// (mass, low bin, high bin) of the two calibration lines of the first section that has both.
fn calibration(t: &str) -> Option<[[f64; 3]; 2]> {
    let mut found = Vec::new();
    for line in t.lines() {
        if line.trim_start().starts_with('[') {
            found.clear();
        }
        let Some(v) = line.trim().strip_prefix("Calibration=") else {
            continue;
        };
        let v: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [mass, low, _, high] = v[..] {
            found.push([mass, low, high]);
        }
        if let [a, b] = found[..] {
            return Some([a, b]);
        }
    }
    None
}

/// The window of `positions` bins; `None` when the calibration does not give an increasing one.
fn window(cal: [[f64; 3]; 2], positions: u32) -> Option<Window> {
    let [[m1, low1, high1], [m2, low2, high2]] = cal;
    let (by_low, by_high) = ((m2 - m1) / (low2 - low1), (m2 - m1) / (high2 - high1));
    // bin `b` passes from `m1 + (b - high1) * by_high` to `m1 + (b - low1) * by_low`
    let bottom = |b: f64| m1 + (b - high1) * by_high;
    let top = |b: f64| m1 + (b - low1) * by_low;
    let (low, first_top) = (bottom(0.0), top(0.0));
    let high = top(f64::from(positions.checked_sub(1)?));
    let sound = [by_low, by_high].iter().all(|k| k.is_finite() && *k > 0.0)
        && low.is_finite()
        && high.is_finite()
        && first_top > low
        && high >= first_top;
    sound.then_some(Window {
        low,
        high,
        positions,
        width: first_top - low,
    })
}

/// The window of function `n`: the calibration of `_sonar.inf` and the bins of `_funcNNN.ind`. `None` when the folder does not give both.
pub(super) fn of(c: &mut Folder, n: u32) -> Option<Window> {
    let cal = calibration(&text(&c.read("_sonar.inf").ok()??));
    let ind = c.search(&format!("_func{n:03}.ind"))?;
    let head = c.read_from(ind, 0, 8).ok()?;
    let bins = u32_at(&head, 4);
    c.limits.ok_entries(u64::from(bins)).ok()?;
    window(cal?, bins)
}

/// The "quadrupole range" of the scan header: where `_sonar.inf` says the quadrupole was, else what the method set (`_extern.inf`).
pub(super) fn range(w: Option<Window>, ext: &FunctionExt) -> Option<String> {
    if let Some(w) = w {
        let (a, b, n, width) = (w.low, w.high, w.positions, w.width);
        return Some(format!("{a:.2}-{b:.2}, {n} positions, window {width:.2}"));
    }
    let [Some(a), Some(b), width] = ext.quad else {
        return None;
    };
    let width = width.map_or(String::new(), |w| format!(", peak width {w}"));
    ext.sonar.then(|| format!("{a}-{b}{width}"))
}

/// The userParams of a spectrum: the names msconvert gives to the bounds of one position; here the positions are summed.
pub(super) fn params(w: &Window) -> [(String, String); 2] {
    [("lower", w.low), ("upper", w.high)].map(|(side, x)| {
        let name = format!("scanning quadrupole position {side} bound");
        (name, format!("{x:.5}"))
    })
}

#[cfg(test)]
#[path = "sonar_tests.rs"]
mod tests;
