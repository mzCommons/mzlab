//! What a file does not declare and its scans show: the functions of a Waters file, its lock mass, and high resolution when no analyzer is named.
//! msconvert writes a Waters file with the generic term `Waters instrument model` and no analyzer, the lock-mass function as MS2 scans when the file has two
//! functions, and every function after the second as MS1 scans.
//! Both rules are strict: a file they do not fit stays as it was read (a sparse MSe function is as rare as a lock mass, so its energy and its peaks are looked at).

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{hr_of, Row, Source, Table};
use crate::idxread::{ReadAt, LOCK};
use crate::mzml::Item;

/// High resolution read from the peaks, for a file that names no analyzer.
pub const FROM_DATA: &str = "HRMS";

/// A lock-mass function has at most one scan for this many survey scans (an MSe function has about one for each).
const LOCK_SHARE: usize = 10;
/// Its window covers at least this share of the survey window, or this width (m/z) when the survey declares none.
const LOCK_COVER: f64 = 0.8;
const LOCK_WIDTH: f64 = 300.0;
/// Up to this collision energy (eV) the ions pass whole; the high-energy function of MSe starts above it.
const LOCK_ENERGY: f64 = 10.0;
/// Scans looked at, and how far the reference ion may move between them (m/z).
const LOCK_LOOKS: usize = 12;
const LOCK_DRIFT: f64 = 0.05;
/// A lock-mass function written as MS1 has no energy to prove it, but its spray may stop before the run ends: this many looks may show another ion.
const LOCK_MISSES: usize = 2;

/// Neighbouring centroid scans that are looked at, from the middle of the run (neighbours share the block a reader fetches: the look costs one or two blocks of 1 MB).
const RUN: usize = 12;
/// A larger scan is not read.
const SCAN_BYTES: u64 = 1 << 18;
/// Only peaks up to this m/z: above it the peaks of a high-resolution scan are wide too.
const TOP_MZ: f64 = 1000.0;
/// Fewer gaps than this say nothing.
const MIN_GAPS: usize = 100;
/// Two centroids of one scan this close need a resolving power of thousands: unit-resolution peaks are 0.5 wide or more.
const CLOSE: f64 = 0.02;
/// The share of close gaps in high-resolution centroids. Above the range the points are a profile that is labelled centroid.
const SHARE: std::ops::RangeInclusive<f64> = 0.05..=0.75;

/// The Waters function of a native id (`function=2 process=0 scan=1`).
fn function(native: &str) -> Option<&str> {
    native.strip_prefix("function=")?.split(' ').next()
}

/// Names the scans of the lock-mass function `LOCK`: a sparse full-range MS2 function at a transmission energy whose tallest peak is always the same ion.
/// A sparse MSe function has a high energy and follows the sample, so it stays MS2, and so does a function that does not prove both.
pub(super) fn mark_lock_mass<R: ReadAt>(src: &mut Source<'_, R>, t: &mut Table) {
    let mut found = sparse_functions(&t.rows, t.window);
    found.retain(|f| {
        let own = t.rows.iter().filter(|q| function(&q.native) == Some(f));
        let ms1 = own.clone().any(|r| r.level == 1);
        let misses = if ms1 { LOCK_MISSES } else { 0 };
        same_tallest_ion(
            src,
            &own.map(|r| (r.start, r.end)).collect::<Vec<_>>(),
            misses,
        )
    });
    for r in &mut t.rows {
        if function(&r.native).is_some_and(|f| found.iter().any(|x| x == f)) {
            r.kind = Some(LOCK);
        }
    }
}

/// The functions whose headers fit a lock mass: one full-range window, few scans over the whole run, one declared energy that breaks no ion.
fn sparse_functions(rows: &[Row], window: Option<(f64, f64)>) -> Vec<String> {
    let surveys = rows.iter().filter(|r| r.level == 1).count();
    let survey = main_survey(rows);
    let need = window.map_or(LOCK_WIDTH, |(a, b)| LOCK_COVER * (b - a));
    let (from, to) = span(rows.iter());
    let mut found: Vec<String> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for r in rows.iter().filter(|r| r.level <= 2 && r.kind.is_none()) {
        let Some(f) = function(&r.native).filter(|f| !seen.contains(f)) else {
            continue;
        };
        seen.push(f);
        let own = || rows.iter().filter(|q| function(&q.native) == Some(f));
        let n = own().count();
        let (a, b) = span(own());
        let (iso, ce) = (r.d().iso, r.d().ce);
        // the most frequent MS1 function is the survey: a sparse one beside it is measured against that alone
        if r.level == 1 {
            if n >= LOCK_LOOKS && n * LOCK_SHARE <= survey && 2.0 * (b - a) >= to - from {
                found.push(f.to_string());
            }
            continue;
        }
        if n >= 3
            && n * LOCK_SHARE <= surveys
            && 2.0 * (b - a) >= to - from
            && iso.is_some_and(|(lo, hi)| hi - lo >= need)
            && ce.is_some_and(|v| v <= LOCK_ENERGY)
            && own().all(|q| q.level == 2 && q.d().iso == iso && q.d().ce == ce)
        {
            found.push(f.to_string());
        }
    }
    found
}

/// The scans of the MS1 function that has the most.
fn main_survey(rows: &[Row]) -> usize {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for f in rows
        .iter()
        .filter(|r| r.level == 1)
        .filter_map(|r| function(&r.native))
    {
        *count.entry(f).or_default() += 1;
    }
    count.into_values().max().unwrap_or(0)
}

/// Names the MS1 scans of a file with more than one MS1 function in one polarity over the same stretch of the run: the filter, which the header
/// leaves empty, says `function N MS` as it does when mzLab reads the folder, so each function is a channel of its own. Functions that follow each other in time stay one survey.
pub(super) fn name_functions(rows: &mut [Row]) {
    let mut spans: BTreeMap<(&str, i8), (f64, f64)> = BTreeMap::new();
    for r in rows.iter().filter(|r| r.level == 1) {
        let Some(f) = function(&r.native).filter(|_| r.filter.trim().is_empty()) else {
            return;
        };
        let s = spans.entry((f, r.polarity)).or_insert((r.rt, r.rt));
        *s = (s.0.min(r.rt), s.1.max(r.rt));
    }
    let together = |p: (f64, f64), q: (f64, f64)| {
        let shorter = (p.1 - p.0).min(q.1 - q.0);
        shorter > 0.0 && 2.0 * (p.1.min(q.1) - p.0.max(q.0)) >= shorter
    };
    let mixed = spans.iter().any(|((f, p), a)| {
        spans
            .iter()
            .any(|((g, q), b)| f != g && p == q && together(*a, *b))
    });
    if !mixed {
        return;
    }
    // a list, as there are few: a map made with `collect` brings a sort of its own, 4 KB of `.wasm` for each type (#7045)
    let names: Vec<(String, Arc<str>)> = spans
        .keys()
        .map(|(f, _)| (f.to_string(), Arc::from(format!("function {f} MS"))))
        .collect();
    for r in rows.iter_mut().filter(|r| r.level == 1) {
        let own = function(&r.native).and_then(|f| names.iter().find(|n| n.0 == f));
        if let Some(n) = own {
            r.filter = n.1.clone();
        }
    }
}

/// Whether the tallest peak of `LOCK_LOOKS` scans, spread over the function, is one ion: the reference compound. A scan that cannot be read proves nothing.
/// Up to `misses` looks may show another ion.
fn same_tallest_ion<R: ReadAt>(
    src: &mut Source<'_, R>,
    scans: &[(u64, u64)],
    mut misses: usize,
) -> bool {
    let looks = scans.len().min(LOCK_LOOKS);
    let mut ion: Option<f64> = None;
    for k in 0..looks {
        let (a, b) = scans[k * (scans.len() - 1) / (looks - 1).max(1)];
        if b - a > SCAN_BYTES {
            return false;
        }
        let Ok(bytes) = src.read(a, b) else {
            return false;
        };
        let mut top = None;
        let _ = crate::mzml::parse_one(&bytes, |item| {
            if let Item::Spectrum(s) = item {
                let peaks = s.mz.iter().zip(&s.intensity);
                top = peaks.max_by(|x, y| x.1.total_cmp(y.1)).map(|p| *p.0);
            }
        });
        src.give(bytes);
        let Some(mz) = top else { return false };
        if (mz - *ion.get_or_insert(mz)).abs() > LOCK_DRIFT {
            if misses == 0 {
                return false;
            }
            misses -= 1;
        }
    }
    looks > 0
}

fn span<'a>(rows: impl Iterator<Item = &'a Row>) -> (f64, f64) {
    rows.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), r| {
        (a.min(r.rt), b.max(r.rt))
    })
}

/// Whether the gaps between neighbouring centroids are the ones of a high-resolution analyzer: `(gaps, gaps under CLOSE)`.
fn high_resolution((n, close): (usize, usize)) -> bool {
    n >= MIN_GAPS && SHARE.contains(&(close as f64 / n as f64))
}

/// Adds the gaps of one centroid scan to `(gaps, gaps under CLOSE)`.
fn count_gaps(mz: &[f64], (n, close): (usize, usize)) -> (usize, usize) {
    let gaps = mz
        .windows(2)
        .filter(|w| w[1] <= TOP_MZ)
        .map(|w| w[1] - w[0])
        .filter(|g| *g > 0.0);
    gaps.fold((n, close), |(n, c), g| (n + 1, c + usize::from(g < CLOSE)))
}

/// Reads the resolution from the peaks when no scan names an analyzer or a resolving power: `FROM_DATA` for all of them when it is high.
/// The survey scans are looked at, or the product-ion scans of a file without survey.
pub(super) fn resolution_from_data<R: ReadAt>(src: &mut Source<'_, R>, t: &mut Table) {
    let silent = |r: &Row| r.an == "?" && r.res.is_none_or(|v| v == 0.0);
    if !t.rows.iter().all(silent) {
        return;
    }
    let survey = t.rows.iter().any(|r| r.level == 1);
    let peaks: Vec<(u64, u64)> = t
        .rows
        .iter()
        .filter(|r| (r.level == 1) == survey && !r.profile)
        .map(|r| (r.start, r.end))
        .filter(|(a, b)| b - a <= SCAN_BYTES)
        .collect();
    let from = (peaks.len() / 2).saturating_sub(RUN / 2);
    let mut sum = (0, 0);
    for (a, b) in peaks.iter().skip(from).take(RUN) {
        let Ok(bytes) = src.read(*a, *b) else { return };
        // a scan that cannot be decoded says nothing here; the index reports it
        let _ = crate::mzml::parse_one(&bytes, |item| {
            if let Item::Spectrum(s) = item {
                sum = count_gaps(&s.mz, sum);
            }
        });
        src.give(bytes);
    }
    if high_resolution(sum) {
        t.rows.iter_mut().for_each(|r| r.an = FROM_DATA);
        let ms1 = t.rows.iter().filter(|r| r.level == 1);
        t.hr1 = hr_of(&ms1.map(|r| (r.an, r.res)).collect::<Vec<_>>());
    }
}
