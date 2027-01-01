//! An index with profile scans as an index of centroids, in memory: the engine of `spectra.centroid` (`estimate`, `reduce`) applied to the peaks of the
//! index instead of an mzML, so a detection can centroid first without a file in between. The scans are the ones of the source with the profile
//! flag cleared; the arrays of the sections are those the ordinary builder makes (`mzidx::in_memory`), so the result reads like an index made from the
//! centroid mzML.

use std::sync::Arc;

use super::{estimate, Buf, Estimate, Over, SURVEY_SAMPLE};
use crate::error::{Error, Result};
use crate::idxread::{Index, ReadAt, Scan};
use crate::json::Value;
use crate::layout::Layout;
use crate::mzidx::{self, ScanTable};
use crate::mzml::Spectrum;

/// The index of the centroids of `index` and the estimate they were made with.
pub struct Centroided {
    pub index: Index<Box<dyn ReadAt>>,
    pub estimate: Estimate,
    /// Centroids flagged merged and saturated.
    pub flagged: (usize, usize),
}

/// How many scans of `level` are profile, of the first `probe` ones (`(scans, profile)`).
pub fn profile_share<R: ReadAt>(index: &Index<R>, level: u8, probe: usize) -> (usize, usize) {
    index
        .scans
        .iter()
        .filter(|s| s.level == level)
        .take(probe)
        .fold((0, 0), |(n, p), s| (n + 1, p + usize::from(s.profile)))
}

/// The section of each scan and its position in it (scans of one level and polarity, in table order). A scan that does not say its polarity is in the
/// sections of both, as the index builder puts it there: one section when no scan of the level says it.
fn places(index: &Index<impl ReadAt>) -> Result<Vec<(usize, usize)>> {
    let missing = || Error::new("err.file.index").with("detail", "section");
    let mut count = vec![0usize; index.sections.len()];
    let mut out = Vec::with_capacity(index.scans.len());
    for s in index.scans.iter() {
        let signs: &[i8] = match s.polarity {
            1 => &[1],
            -1 => &[-1],
            _ => &[1, -1],
        };
        let (mut place, mut last) = (None, None);
        for &p in signs {
            let si = index.section_of(s.level, Some(p)).ok_or_else(missing)?;
            if last.replace(si) != Some(si) {
                place.get_or_insert((si, count[si]));
                count[si] += 1;
            }
        }
        out.push(place.ok_or_else(missing)?);
    }
    if count
        .iter()
        .zip(index.sections.iter())
        .enumerate()
        .any(|(i, (&c, s))| {
            s.n_scans != c
                && index
                    .keys
                    .iter()
                    .any(|(n, k)| *k == i && !n.ends_with("/all"))
        })
    {
        return Err(missing());
    }
    Ok(out)
}

/// The scans of `index` as those of a file of centroids: no profile, and no place in the source.
fn scans_without_profile<R: ReadAt>(index: &Index<R>) -> Vec<Scan> {
    let one = |s: &Scan| Scan {
        start: 0,
        end: 0,
        position: None,
        k: None,
        profile: false,
        ..s.clone()
    };
    index.scans.iter().map(one).collect()
}

/// Profile points held at a time while the centroids are made (16 bytes each, 1 GB): a larger file is read once per batch.
const BATCH: usize = 1 << 26;

/// The peaks of some scans of one section in two flat arrays of the exact size: scan `i` is `at[i]..at[i + 1]`.
#[derive(Default)]
struct Batch {
    mz: Vec<f64>,
    y: Vec<f64>,
    at: Vec<usize>,
}

impl Batch {
    /// Gathers the stream of `each_peak` of section `si` for the scans at `positions`, which hold `counts[pos]` peaks each.
    fn gather<R: ReadAt>(
        &mut self,
        index: &mut Index<R>,
        si: usize,
        counts: &[usize],
        positions: &[usize],
    ) -> Result<()> {
        let mut lut = vec![u32::MAX; counts.len()];
        self.at.clear();
        self.at.push(0);
        let mut total = 0;
        for (i, &p) in positions.iter().enumerate() {
            lut[p] = i as u32;
            total += counts[p];
            self.at.push(total);
        }
        for v in [&mut self.mz, &mut self.y] {
            v.clear();
            v.try_reserve_exact(total)
                .map_err(|_| Error::memory_budget())?;
            v.resize(total, 0.0);
        }
        if total == 0 {
            return Ok(());
        }
        let Batch { mz, y, at } = self;
        let mut next = at.clone();
        index.each_peak_for(si, &lut, |i, m, v| {
            if next[i] < at[i + 1] {
                mz[next[i]] = m;
                y[next[i]] = v;
                next[i] += 1;
            }
        })
    }

    fn scan(&self, i: usize) -> (&[f64], &[f64]) {
        let r = self.at[i]..self.at[i + 1];
        (&self.mz[r.clone()], &self.y[r])
    }
}

/// The sections that hold the peaks (not the views of both polarities), and for each the scan of the file kept at every position.
fn holders<R: ReadAt>(
    index: &Index<R>,
    places: &[(usize, usize)],
) -> Vec<(usize, Vec<Option<usize>>)> {
    let mut out: Vec<(usize, Vec<Option<usize>>)> = index
        .keys
        .iter()
        .filter(|(n, _)| !n.ends_with("/all"))
        .map(|&(_, si)| (si, vec![None; index.sections[si].n_scans]))
        .collect();
    for (k, &(si, pos)) in places.iter().enumerate() {
        if let Some((_, scans)) = out.iter_mut().find(|(i, _)| *i == si)
            && let Some(slot) = scans.get_mut(pos)
        {
            *slot = Some(k);
        }
    }
    out
}

/// Runs of `positions` with at most `batch` peaks each (one scan alone may have more).
fn batches<'a>(
    counts: &'a [usize],
    positions: &'a [usize],
    batch: usize,
) -> impl Iterator<Item = &'a [usize]> {
    let mut rest = positions;
    std::iter::from_fn(move || {
        let mut total = 0;
        let n = rest
            .iter()
            .take_while(|&&p| {
                total += counts[p];
                total <= batch
            })
            .count()
            .max(1)
            .min(rest.len());
        let (head, tail) = rest.split_at(n);
        rest = tail;
        (!head.is_empty()).then_some(head)
    })
}

/// A scan taken for the estimate: its place in the file, its m/z and intensities.
type Taken = (usize, Vec<f64>, Vec<f64>);

/// The scans `ks` of the file that have points, in the order of the file.
fn taken<R: ReadAt>(
    index: &mut Index<R>,
    ks: &[usize],
    places: &[(usize, usize)],
    holders: &[(usize, Vec<Option<usize>>)],
    counts: &[Vec<usize>],
    held: &mut Batch,
) -> Result<Vec<Taken>> {
    let mut picked: Vec<Taken> = Vec::new();
    for ((si, of), counts) in holders.iter().zip(counts) {
        let mine: Vec<(usize, usize)> = ks
            .iter()
            .filter(|&&k| places[k].0 == *si && of.get(places[k].1) == Some(&Some(k)))
            .map(|&k| (k, places[k].1))
            .collect();
        let positions: Vec<usize> = mine.iter().map(|x| x.1).collect();
        held.gather(index, *si, counts, &positions)?;
        for (i, &(k, _)) in mine.iter().enumerate() {
            let (mz, y) = held.scan(i);
            if !mz.is_empty() {
                picked.push((k, mz.to_vec(), y.to_vec()));
            }
        }
    }
    crate::sortc::slice_by_key(&mut picked, |x| x.0);
    Ok(picked)
}

/// `estimate` of the scans taken from an index.
fn measured(picked: &[Taken], fallback: f64) -> Estimate {
    let refs: Vec<(&[f64], &[f64])> = picked
        .iter()
        .map(|s| (s.1.as_slice(), s.2.as_slice()))
        .collect();
    estimate(&refs, fallback)
}

/// The estimate of the file, from at most 64 of its profile scans taken in the order of the file, or from its survey scans (`SURVEY_SAMPLE`) when those
/// give no width; `None` when the first have no points.
fn estimated<R: ReadAt>(
    index: &mut Index<R>,
    over: Over,
    places: &[(usize, usize)],
    holders: &[(usize, Vec<Option<usize>>)],
    counts: &[Vec<usize>],
    held: &mut Batch,
) -> Result<Option<Estimate>> {
    let scans = index.scans.clone();
    let profile: Vec<usize> = (0..scans.len()).filter(|&k| scans[k].profile).collect();
    let every = profile.len().div_ceil(64).max(1);
    let first: Vec<usize> = profile.iter().step_by(every).copied().collect();
    let picked = taken(index, &first, places, holders, counts, held)?;
    if picked.is_empty() {
        return Ok(None);
    }
    let fallback = if index.hr1() { HR_FALLBACK_FWHM } else { 0.7 };
    let mut e = measured(&picked, fallback);
    drop(picked);
    if e.peaks == 0 {
        let surveys: Vec<usize> = (0..scans.len()).filter(|&k| scans[k].level <= 1).collect();
        let n = surveys.len().min(SURVEY_SAMPLE);
        let wide: Vec<usize> = (0..n)
            .map(|i| surveys[i * surveys.len() / n])
            .filter(|&k| scans[k].profile)
            .collect();
        let picked = taken(index, &wide, places, holders, counts, held)?;
        if !picked.is_empty() {
            let again = measured(&picked, fallback);
            if again.peaks > 0 {
                e = again;
            }
        }
    }
    if let Some(w) = over.fwhm {
        e.params.w = w;
        e.params.wm = None;
    }
    e.params.k = over.threshold.unwrap_or(e.params.k);
    Ok(Some(e))
}

/// Scan `k` as a spectrum with the points `(mz, y)`, reduced to its centroids with the estimate `e` when it is profile.
fn reduced(
    s: &Scan,
    k: usize,
    (mz, y): (&[f64], &[f64]),
    e: &Estimate,
    buf: &mut Buf,
    flagged: &mut (usize, usize),
) -> Spectrum {
    let mut sp = Spectrum {
        index: k,
        level: s.level,
        rt: s.rt,
        polarity: s.polarity,
        profile: s.profile,
        intensity: y.iter().map(|&v| v as f32).collect(),
        wide: Some(y.to_vec()),
        mz: mz.to_vec(),
        ..Spectrum::default()
    };
    if s.profile {
        super::convert::reduce(&mut sp, &e.params, buf, flagged);
    }
    sp
}

/// The fallback peak width (Da) of a high-resolution file whose width could not be measured (`Estimate::peaks` 0).
pub const HR_FALLBACK_FWHM: f64 = 0.02;

/// The profile scans of `index` reduced to their centroids (`None` when it has no profile scan). `over` replaces the width and the threshold the
/// estimate finds, as in the `spectra.centroid` step. The scans that are centroids already, and every other scan, keep their points.
pub fn centroid_index<R: ReadAt>(index: &mut Index<R>, over: Over) -> Result<Option<Centroided>> {
    centroid_index_by(index, over, BATCH)
}

pub(super) fn centroid_index_by<R: ReadAt>(
    index: &mut Index<R>,
    over: Over,
    batch: usize,
) -> Result<Option<Centroided>> {
    if !index.scans.iter().any(|s| s.profile) {
        return Ok(None);
    }
    let places = places(index)?;
    let holders = holders(index, &places);
    let mut counts = Vec::with_capacity(holders.len());
    for (si, _) in &holders {
        counts.push(index.peak_counts(*si)?);
    }
    let points: usize = counts.iter().flatten().sum();
    let room = super::room::room(points as u64 * 16);
    let scans = index.scans.clone();
    let mut held = Batch::default();
    let Some(mut e) = estimated(index, over, &places, &holders, &counts, &mut held)? else {
        return Ok(None);
    };
    let (mut buf, mut flagged) = (Buf::default(), (0, 0));
    let mut made: Vec<Option<Spectrum>> = scans.iter().map(|_| None).collect();
    for ((si, of), counts) in holders.iter().zip(&counts) {
        let positions: Vec<usize> = (0..of.len()).filter(|&p| of[p].is_some()).collect();
        for some in batches(counts, &positions, batch) {
            held.gather(index, *si, counts, some)?;
            for (i, &p) in some.iter().enumerate() {
                if let Some(k) = of[p] {
                    let s = &scans[k];
                    made[k] = Some(reduced(s, k, held.scan(i), &e, &mut buf, &mut flagged));
                }
            }
        }
    }
    drop(held);
    // a scan no section holds has no points
    let spectra: Vec<Spectrum> = made
        .into_iter()
        .enumerate()
        .map(|(k, sp)| {
            sp.unwrap_or_else(|| reduced(&scans[k], k, (&[], &[]), &e, &mut buf, &mut flagged))
        })
        .collect();
    e.merged = flagged.0;
    e.saturated = flagged.1;
    let mut made = index_of(index, &spectra)?;
    // the room is given back when this index is dropped
    let bytes = std::mem::replace(&mut made.r, Box::new(Vec::new()));
    made.r = Box::new(super::room::Held { bytes, _room: room });
    Ok(Some(Centroided {
        index: made,
        estimate: e,
        flagged,
    }))
}

/// The index of `spectra`, the scans of `index` in order.
pub(super) fn index_of<R: ReadAt>(
    index: &Index<R>,
    spectra: &[Spectrum],
) -> Result<Index<Box<dyn ReadAt>>> {
    let table = ScanTable {
        level: index.scans.iter().map(|s| s.level).collect(),
        polarity: index.scans.iter().map(|s| s.polarity).collect(),
        rt: index.scans.iter().map(|s| s.rt).collect(),
        tic: index.scans.iter().map(|s| s.tic).collect(),
        // a high-resolution file stays one: its centroids keep the f32 MS1 sections and the ppm axis the recipe reads from `hr1`
        hr1: index.hr1(),
        ..ScanTable::default()
    };
    let made = mzidx::in_memory(&table, spectra)?;
    let scans = scans_without_profile(index);
    let run = run_with_chroms(&index.run);
    let layout = Layout::of_index(&index.source, &scans);
    layout
        .seed(&run, false)
        .ok_or_else(|| Error::new("error.badIndex"))?;
    // the tables of the source are replaced one by one; what it found in its own peaks is not kept
    let mut out = Index::of_tables(
        Box::new(made.bytes) as Box<dyn ReadAt>,
        (Arc::new(scans), made.keys, made.sections),
        if made.shared.is_empty() { 5 } else { 6 },
        (index.source.clone(), run),
        layout,
    );
    out.crcs = made.crcs;
    for one in made.shared {
        out.share(one, f64::NAN)?;
    }
    Ok(out)
}

/// `run` as an mzML index keeps it: the index of a vendor file has no chromatogram list, and the rebuilt one (read as an mzML index) needs one. The
/// centroids are for untargeted detection, which does not read chromatograms, so the list is empty.
fn run_with_chroms(run: &Value) -> Value {
    let mut o = match run {
        Value::Obj(o) => o.clone(),
        _ => Vec::new(),
    };
    if !o.iter().any(|(k, _)| k == "chromatograms") {
        o.push(("chromatograms".into(), Value::Arr(Vec::new())));
    }
    Value::Obj(o)
}
