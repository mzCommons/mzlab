//! An mzML of an ion-mobility run with one spectrum per drift bin (msconvert without `--combineIonMobilitySpectra`), or of a SONAR run with one per
//! quadrupole position: the bins of one frame and one precursor window are one scan, as the readers of the makers' files and the combined mzML give it.
//! Read bin by bin, every chromatogram is a comb and every area wrong.
use super::NumpressReader;
use mzlab_core::error::{Error, Result};
use mzlab_core::mzml::{Spectrum, MOBILITY_ARRAY_ACCESSIONS};
use mzlab_core::mzmlwrite::{Column, Frame, DRIFT_ARRAY};
use mzlab_core::readers::{Position, ScanEntry};
use mzlab_core::scantable::Row;

/// An isolation window this wide (m/z) is one of all ions or of DIA.
const WIDE: f64 = 10.0;

impl NumpressReader {
    /// The rows of scan `k`.
    fn rows_of(&self, k: usize) -> Result<std::ops::Range<usize>> {
        let r = self.scans.get(k);
        r.map(|&(a, b)| a as usize..b as usize)
            .ok_or_else(|| Error::new("error.badIndex").with("k", k))
    }

    /// The bytes of the spectrum that stands for scan `k`.
    pub(super) fn head_byte(&mut self, k: usize) -> Result<Vec<u8>> {
        let rows = self.rows_of(k)?;
        let from = rows.start;
        let head = self.rows.get(rows).map_or(0, head_of);
        self.byte(from + head)
    }

    /// Puts into `s`, the spectrum of scan `k`, the points of all its bins, and gives them with their mobility.
    pub(super) fn add_bins(&mut self, k: usize, s: &mut Spectrum) -> Result<Option<Frame>> {
        let mut points = Points::default();
        for r in self.rows_of(k)? {
            let byte = self.byte(r)?;
            let (part, ..) = self.readable(&byte, k)?;
            points.add(&part, self.rows.get(r).and_then(|r| r.mob));
        }
        Ok(points.into_scan(s))
    }
}

/// The index of the file: one entry for each of the `scans` of `rows`.
pub(super) fn entries(rows: &[Row], scans: &[(u32, u32)]) -> Result<Vec<ScanEntry>> {
    let mut index = Vec::with_capacity(scans.len());
    for (k, &(a, b)) in scans.iter().enumerate() {
        let bins = rows.get(a as usize..b as usize).unwrap_or_default();
        let (Some(first), Some(last)) = (bins.first(), bins.last()) else {
            continue;
        };
        let r = bins.get(head_of(bins)).unwrap_or(first);
        let length = u32::try_from(last.end - first.start).map_err(|_| Error::memory_budget())?;
        index.push(ScanEntry {
            id: if first.native.is_empty() {
                format!("index={k}")
            } else {
                first.native.to_string()
            },
            rt: r.rt,
            livello: r.level,
            polarita: r.polarity,
            tic: tic_of(bins),
            base_peak: None,
            filtro: r.filter.to_string(),
            precursore: r.precursor(),
            position: Some(Position {
                membro: 0,
                offset: first.start,
                length,
            }),
        });
    }
    Ok(index)
}

/// The rows of each scan, as ranges `a..b` of the table.
pub(super) fn scans(rows: &[Row], untimed: bool) -> Vec<(u32, u32)> {
    let mut v: Vec<(u32, u32)> = Vec::with_capacity(rows.len());
    for (k, r) in rows.iter().enumerate() {
        let joins = !untimed
            && k.checked_sub(1)
                .and_then(|j| rows.get(j))
                .is_some_and(|before| same_frame(before, r));
        match v.last_mut() {
            Some(last) if joins => last.1 = k as u32 + 1,
            _ => v.push((k as u32, k as u32 + 1)),
        }
    }
    if v.len() < rows.len() {
        drop_strays(rows, &mut v);
    }
    v
}

/// Takes out the bins of an MS2 frame that are outside every precursor window (msconvert writes them without a precursor; the combined mzML and the
/// makers' readers leave them out): with the TIC of the whole frame they would be counted once more each.
fn drop_strays(rows: &[Row], v: &mut Vec<(u32, u32)>) {
    let row = |g: &(u32, u32)| rows.get(g.0 as usize);
    let named = |r: &Row| r.precursor().is_some() || r.isolation().0.is_some();
    let mut keep = Vec::with_capacity(v.len());
    for frame in v.chunk_by(|a, b| {
        row(a).zip(row(b)).is_some_and(|(a, b)| {
            a.level == b.level && a.rt.to_bits() == b.rt.to_bits() && a.filter == b.filter
        })
    }) {
        let windows = frame.iter().any(|g| row(g).is_some_and(named));
        keep.extend(frame.iter().copied().filter(|g| {
            !windows || row(g).is_none_or(|r| r.level < 2 || r.mob.is_none() || named(r))
        }));
    }
    *v = keep;
}

/// Whether row `b` is one more bin of the scan of row `a`, the one before it.
fn same_frame(a: &Row, b: &Row) -> bool {
    a.level == b.level
        && a.polarity == b.polarity
        && a.rt.is_finite()
        && a.rt.to_bits() == b.rt.to_bits()
        && a.filter == b.filter
        && (a.mob.is_some() && b.mob.is_some() || next_in_block(&a.native, &b.native))
        && (a.level < 2 || same_window(a, b))
}

/// The ids of two spectra of one Waters block, `function=F process=P scan=N` and `N + 1`: at one time they are the parts of one scan.
fn next_in_block(a: &str, b: &str) -> bool {
    let (Some((fa, na)), Some((fb, nb))) = (a.rsplit_once(" scan="), b.rsplit_once(" scan="))
    else {
        return false;
    };
    fa.starts_with("function=")
        && fa == fb
        && na.parse::<u64>().ok().and_then(|n| n.checked_add(1)) == nb.parse().ok()
}

/// The same precursor window and energy. msconvert draws a window of all ions up to the highest mass of each bin, so wide windows with one low end are one.
fn same_window(a: &Row, b: &Row) -> bool {
    let ((wa, ea), (wb, eb)) = (a.isolation(), b.isolation());
    if ea != eb {
        return false;
    }
    match (wa, wb) {
        (Some(x), Some(y)) if (x.1 - x.0).max(y.1 - y.0) >= WIDE => (x.0 - y.0).abs() < 0.01,
        _ => a.precursor() == b.precursor() && wa == wb,
    }
}

/// The row that stands for the scan of `rows`: that of the widest window, else the first.
fn head_of(rows: &[Row]) -> usize {
    let width = |r: &Row| r.isolation().0.map_or(0.0, |w| w.1 - w.0);
    let mut best = 0;
    for (k, r) in rows.iter().enumerate() {
        if rows.get(best).is_some_and(|b| width(r) > width(b)) {
            best = k;
        }
    }
    best
}

/// The TIC cell of a scan of several bins: the frame total when every bin states it (Waters), else the sum of the bins; 0 (not stated) when one says none.
fn tic_of(rows: &[Row]) -> f64 {
    let first = rows.first().map_or(0.0, |r| r.tic);
    if rows.iter().any(|r| r.tic.to_bits() == 0) {
        0.0
    } else if rows.iter().all(|r| r.tic.to_bits() == first.to_bits()) {
        first
    } else {
        rows.iter().map(|r| r.tic).sum()
    }
}

/// The points of the bins of one scan, added one by one.
#[derive(Default)]
struct Points {
    mz: Vec<f64>,
    y: Vec<f64>,
    mob: Vec<f64>,
    unit: &'static str,
}

impl Points {
    fn add(&mut self, s: &Spectrum, mob: Option<(f64, &'static str)>) {
        let n = s.mz.len().min(s.intensity.len());
        self.mz.extend(s.mz.iter().take(n));
        self.y.extend((0..n).map(|i| s.intensity_f64(i)));
        if let Some((v, unit)) = mob {
            self.mob.resize(self.mz.len(), v);
            self.unit = unit;
        }
    }

    /// Puts into `s` the points of all the bins, those of one m/z added, and gives them with their mobility (`None` for bins that have none).
    fn into_scan(self, s: &mut Spectrum) -> Option<Frame> {
        let order = crate::order::ascending(self.mz.len(), &|i| self.mz[i]);
        let sorted = |v: Vec<f64>| match &order {
            Some(o) if v.len() == o.len() => o.iter().map(|&i| v[i]).collect(),
            _ => v,
        };
        let (mz, y, mob) = (sorted(self.mz), sorted(self.y), sorted(self.mob));
        let (mut out, mut sums, mut from) = (Vec::new(), Vec::new(), 0);
        for group in mz.chunk_by(|a, b| a == b) {
            let of_group = y.get(from..from + group.len()).unwrap_or_default();
            // from the last point back, as the parser adds them (`Frame::belongs`)
            sums.push(of_group.iter().rev().fold(0.0, |sum, v| v + sum));
            out.extend(group.first());
            from += group.len();
        }
        s.mz = out;
        s.intensity = sums.iter().map(|&v| v as f32).collect();
        s.wide = Some(sums);
        s.narrow();
        (!mz.is_empty() && mob.len() == mz.len()).then(|| Frame {
            intensity: Column::of(y),
            mobility: Column::of(mob),
            // a drift time, else the raw 1/K0 array
            array: if self.unit == "ms" { DRIFT_ARRAY } else { 0 },
            curve: None,
            mz,
        })
    }
}

/// What the head of a file says of one spectrum, as far as telling bins apart needs.
struct Glance<'a> {
    id: &'a str,
    level: &'a str,
    time: &'a str,
    target: &'a str,
    drift: bool,
}

/// The value of the attribute `value` of the first tag of `text` that has `mark`.
fn value_of<'a>(text: &'a str, mark: &str) -> &'a str {
    let tag = text.split_once(mark).map_or("", |x| x.1);
    let tag = tag.split('>').next().unwrap_or("");
    let value = tag.split_once("value=\"").map_or("", |x| x.1);
    value.split('"').next().unwrap_or("")
}

/// The spectrum `xml` (up to before its closing tag), `None` for one whose points carry a mobility of their own: a combined one.
fn glance(xml: &str) -> Option<Glance<'_>> {
    let (head, arrays) = xml.split_once("<binaryDataArrayList").unwrap_or((xml, ""));
    let named = |t: &str, acc: &str| t.contains(&format!("accession=\"{acc}\""));
    if MOBILITY_ARRAY_ACCESSIONS.iter().any(|a| named(arrays, a)) {
        return None;
    }
    let tag = head.rsplit_once("<spectrum ").map_or("", |x| x.1);
    let id = tag.split_once(" id=\"").map_or("", |x| x.1);
    Some(Glance {
        id: id.split('"').next().unwrap_or(""),
        level: value_of(head, "accession=\"MS:1000511\""),
        time: value_of(head, "accession=\"MS:1000016\""),
        target: value_of(head, "accession=\"MS:1000827\""),
        drift: named(head, "MS:1002476") || named(head, "MS:1002815"),
    })
}

/// Yes when `text` holds a single whole spectrum that the next one may be a bin of, so the head must be read further.
pub(super) fn may_open_a_frame(text: &str) -> bool {
    let Some((first, rest)) = text.split_once("</spectrum>") else {
        return false;
    };
    !rest.contains("</spectrum>")
        && glance(first).is_some_and(|g| g.drift || g.id.starts_with("function="))
}

/// Yes when two whole spectra in a row of `text`, the head of an mzML, are bins of one scan.
pub(super) fn in_head(text: &str) -> bool {
    let Some((whole, _)) = text.rsplit_once("</spectrum>") else {
        return false;
    };
    let mut before: Option<Glance> = None;
    for xml in whole.split("</spectrum>") {
        let now = glance(xml);
        let bins = before.as_ref().zip(now.as_ref()).is_some_and(|(a, b)| {
            !a.time.is_empty()
                && (a.level, a.time, a.target) == (b.level, b.time, b.target)
                && (a.drift && b.drift || next_in_block(a.id, b.id))
        });
        if bins {
            return true;
        }
        before = now;
    }
    false
}

#[cfg(test)]
#[path = "mzml_bins_tests.rs"]
mod tests;
