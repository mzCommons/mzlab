//! The XIC half window of a centroid level: how far the m/z of the same ion moves from one scan to the next. A time-of-flight instrument can move
//! it by tens of ppm, and then 5 ppm keeps only part of the ion (#10561).

use std::collections::BTreeMap;

use crate::error::Result;
use crate::idxread::{Index, ReadAt};

/// A centroid this far from the ion is another one.
const REACH_PPM: f64 = 100.0;
/// Widest window the scatter can give, so that an ion a few tens of ppm away stays out.
pub(super) const CAP_PPM: f64 = 30.0;
/// The run of scans around the top of an ion stops where the ion falls under this share of it.
const FLOOR: f64 = 0.1;
/// Share of the signal of an ion that its own window must keep.
const COVER: f64 = 0.95;
/// Fewest scans of one ion, and fewest ions, that make a measure.
const SCANS: usize = 5;
const IONS: usize = 3;
/// Ions measured per slice, from the tallest, and the least distance between two.
const TAKEN: usize = 12;
const APART_DA: f64 = 0.5;

/// A centroid: m/z, intensity, place of its scan among the centroid scans of one polarity.
type Point = (f64, f64, usize);

/// The scatter in ppm of the tallest ions of the slices `ranges`, over the positions `rank`; `None` when too few ions are seen in enough scans.
pub(super) fn half_ppm<R: ReadAt>(
    idx: &mut Index<R>,
    si: usize,
    ranges: &[(u64, u64)],
    rank: &[Option<usize>],
) -> Result<Option<f64>> {
    let mut seeds: Vec<f64> = Vec::new();
    let mut found = Vec::new();
    for &(a, b) in ranges {
        let mut points: Vec<Point> = Vec::new();
        idx.each_peak(si, a, b, |pos, mz, y| {
            if let Some(Some(k)) = rank.get(pos).copied() {
                points.push((mz, y, k));
            }
        })?;
        slice_ions(&points, &mut seeds, &mut found);
    }
    if found.len() < IONS {
        return Ok(None);
    }
    Ok(Some(
        super::typical(&mut found)
            .ceil()
            .clamp(super::CENTROID_PPM, CAP_PPM),
    ))
}

/// Measure the tallest ions of one slice (`points` in m/z order) that are not among `seeds` yet.
fn slice_ions(points: &[Point], seeds: &mut Vec<f64>, found: &mut Vec<f64>) {
    let mut tall: Vec<usize> = (0..points.len()).collect();
    crate::sortc::by(&mut tall, |&a, &b| {
        points[b].1.total_cmp(&points[a].1).then(a.cmp(&b))
    });
    let mut taken = 0;
    for i in tall {
        let seed = points[i].0;
        if taken == TAKEN {
            break;
        }
        if seeds.iter().any(|&s| (s - seed).abs() < APART_DA) {
            continue;
        }
        seeds.push(seed);
        let da = seed * REACH_PPM * 1e-6;
        let a = points.partition_point(|p| p.0 < seed - da);
        let b = points.partition_point(|p| p.0 <= seed + da);
        // per scan, the centroid nearest to the ion
        let mut near: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for &(mz, y, k) in &points[a..b] {
            let best = near.entry(k).or_insert((mz, y));
            if (mz - seed).abs() < (best.0 - seed).abs() {
                *best = (mz, y);
            }
        }
        if let Some(ppm) = ion_ppm(&near) {
            found.push(ppm);
            taken += 1;
        }
    }
}

/// The distance in ppm from its centre that holds [`COVER`] of the signal of one ion, over the unbroken run of scans around the top.
fn ion_ppm(near: &BTreeMap<usize, (f64, f64)>) -> Option<f64> {
    let (&apex, &(_, top)) = near.iter().max_by(|a, b| a.1 .1.total_cmp(&b.1 .1))?;
    let mut points = vec![near[&apex]];
    for step in [-1_isize, 1] {
        let mut k = apex;
        while let Some(next) = k.checked_add_signed(step) {
            match near.get(&next) {
                Some(&p) if p.1 >= top * FLOOR => points.push(p),
                _ => break,
            }
            k = next;
        }
    }
    if points.len() < SCANS {
        return None;
    }
    crate::sortc::by(&mut points, |a, b| a.0.total_cmp(&b.0));
    let total: f64 = points.iter().map(|p| p.1).sum();
    let mut sum = 0.0;
    let centre = points.iter().find_map(|p| {
        sum += p.1;
        (sum >= total * 0.5).then_some(p.0)
    })?;
    let mut far: Vec<(f64, f64)> = points
        .iter()
        .map(|p| ((p.0 - centre).abs() / centre * 1e6, p.1))
        .collect();
    crate::sortc::by(&mut far, |a, b| a.0.total_cmp(&b.0));
    let mut sum = 0.0;
    far.iter().find_map(|&(ppm, y)| {
        sum += y;
        (sum >= total * COVER).then_some(ppm)
    })
}
