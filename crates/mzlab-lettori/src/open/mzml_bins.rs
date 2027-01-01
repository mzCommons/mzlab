//! An mzML of an ion-mobility run with one spectrum per drift bin (msconvert without `--combineIonMobilitySpectra`), or of a SONAR run with one per
//! quadrupole position: the bins of one frame and one precursor window are one scan, as the readers of the makers' files and the combined mzML give it.
//! Read bin by bin, every chromatogram is a comb and every area wrong.
use super::super::mzml_extra::param_list;
use super::{field, NumpressReader};
use mzlab_core::error::{Error, Result};
use mzlab_core::mzml::{mobility_of, Spectrum};
use mzlab_core::mzmlwrite::{Column, Frame, SpectrumExtra, DRIFT_ARRAY};
use mzlab_core::readers::{Field, Position, ScanEntry};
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

    /// Makes of `s` and `extra`, read from one bin of scan `k`, those of the scan: the points of all the bins with their mobility, and no value of one
    /// bin alone (the other arrays, read from one bin, have no value for an added point: the caller drops them).
    pub(super) fn merge_bins(
        &mut self,
        k: usize,
        s: &mut Spectrum,
        extra: &mut SpectrumExtra,
    ) -> Result<()> {
        let mut points = Points::default();
        for r in self.rows_of(k)? {
            let byte = self.byte(r)?;
            let (part, ..) = self.readable(&byte, k)?;
            points.add(&part, self.rows.get(r).and_then(|r| r.mob));
        }
        extra.frame = points.into_scan(s);
        extra.tic = self.indice.get(k).map(|e| e.tic).filter(|v| *v > 0.0);
        extra.base_peak = None;
        // every point has its own drift in the frame
        let drift = |a: &str| a == "MS:1002476" || a == "MS:1002815";
        extra.scan_params.retain(|p| !drift(&p.accession));
        Ok(())
    }

    /// Settles the TIC of the scans of several bins where their headers do not: bins with none give the sum of their points; bins that all state one
    /// TIC state the total of the frame (msconvert, Waters and Bruker), unless every bin holds that much on its own (bins that state their own TIC and
    /// happen to be equal), and then the scan has their sum. The latter reads up to the first bin that tells them apart.
    pub(super) fn settle_tics(&mut self) {
        for k in 0..self.scans.len() {
            let Ok(of) = self.rows_of(k) else { continue };
            let bins = self.rows.get(of.clone()).unwrap_or_default();
            let tic = bins.first().map_or(0.0, |r| r.tic);
            let none = bins.iter().any(|r| r.tic.to_bits() == 0);
            let one = bins.iter().all(|r| r.tic.to_bits() == tic.to_bits()) && tic > 0.0;
            if bins.len() < 2 || !(none || one) {
                continue;
            }
            let (count, mut total, mut own) = (bins.len(), 0.0, one);
            for r in of {
                let sum = self
                    .byte(r)
                    .and_then(|b| self.readable(&b, k))
                    .map(|(s, ..)| {
                        (0..s.intensity.len())
                            .map(|i| s.intensity_f64(i))
                            .sum::<f64>()
                    });
                total += sum.as_ref().map_or(0.0, |v| *v);
                // msconvert prints six digits
                own = own && sum.is_ok_and(|v| (v - tic).abs() <= 1e-4 * tic);
                if !own && !none {
                    break;
                }
            }
            let settled = if none {
                Some(total)
            } else {
                own.then_some(tic * count as f64)
            };
            if let (Some(e), Some(v)) = (self.indice.get_mut(k), settled) {
                e.tic = v;
            }
        }
    }

    /// The header values of scan `k`: those of the bin that stands for it; of several bins, the TIC is that of all of them and the values of one bin go.
    pub(super) fn header_of(&mut self, k: usize) -> Result<Vec<Field>> {
        const ONE_BIN: [&str; 6] = [
            "MS:1000504",
            "MS:1000505",
            "MS:1000528",
            "MS:1000527",
            "MS:1002476",
            "MS:1002815",
        ];
        let byte = self.head_byte(k)?;
        let mut fields: Vec<Field> = param_list(&byte)
            .into_iter()
            .map(|p| field(&p.name, p.value, p.units.as_deref(), Some(&p.acc)))
            .collect();
        if self.binned {
            let tic = self.indice.get(k).map_or(0.0, |e| e.tic);
            let is = |f: &Field, acc: &str| f.cv.as_deref() == Some(acc);
            fields.retain(|f| {
                !ONE_BIN.iter().any(|a| is(f, a)) && (tic > 0.0 || !is(f, "MS:1000285"))
            });
            for f in fields.iter_mut().filter(|f| is(f, "MS:1000285")) {
                f.valore = tic.to_string();
            }
        }
        Ok(fields)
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
            (a.level, a.polarity) == (b.level, b.polarity)
                && a.rt.to_bits() == b.rt.to_bits()
                && a.filter == b.filter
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

/// The same precursor window and energy. msconvert draws a window of all ions up to the highest mass of each bin, so two wide windows with one low end are one.
fn same_window(a: &Row, b: &Row) -> bool {
    let ((wa, ea), (wb, eb)) = (a.isolation(), b.isolation());
    if ea != eb {
        return false;
    }
    match (wa, wb) {
        (Some(x), Some(y)) if (x.1 - x.0).min(y.1 - y.0) >= WIDE => (x.0 - y.0).abs() < 0.01,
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
    let mut accessions = arrays.split("accession=\"").skip(1);
    if accessions.any(|t| t.split('"').next().and_then(mobility_of).is_some()) {
        return None;
    }
    // the id may come first or after `index`, on one line or more
    let after = |(i, m): (usize, &str)| head.get(i + m.len()..);
    let tag = head
        .rmatch_indices("<spectrum")
        .filter_map(after)
        .find(|t| t.starts_with(|c: char| c.is_ascii_whitespace()))
        .unwrap_or("");
    let id = tag
        .match_indices("id=\"")
        .find(|&(i, _)| {
            tag.get(..i)
                .is_some_and(|b| b.ends_with(|c: char| c.is_ascii_whitespace()))
        })
        .and_then(|(i, m)| tag.get(i + m.len()..))
        .unwrap_or("");
    Some(Glance {
        id: id.split('"').next().unwrap_or(""),
        level: value_of(head, "accession=\"MS:1000511\""),
        time: value_of(head, "accession=\"MS:1000016\""),
        target: value_of(head, "accession=\"MS:1000827\""),
        drift: named(head, "MS:1002476") || named(head, "MS:1002815"),
    })
}

/// Yes when the next spectrum may be a bin of the last whole one of `text` and `text` ends before it says so: the head must be read further.
pub(super) fn may_open_a_frame(text: &str) -> bool {
    let Some((whole, next)) = text.rsplit_once("</spectrum>") else {
        return false;
    };
    let last = whole.rsplit("</spectrum>").next().unwrap_or(whole);
    !next.contains("<binaryDataArrayList")
        && !next.contains("</spectrumList>")
        && glance(last).is_some_and(|g| g.drift || g.id.starts_with("function="))
}

/// Yes when two spectra in a row of `text`, the head of an mzML, are bins of one scan. The last may be cut, once its arrays have begun.
pub(super) fn in_head(text: &str) -> bool {
    let Some((whole, next)) = text.rsplit_once("</spectrum>") else {
        return false;
    };
    let cut = Some(next).filter(|t| t.contains("<binaryDataArrayList"));
    let mut before: Option<Glance> = None;
    for xml in whole.split("</spectrum>").chain(cut) {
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
