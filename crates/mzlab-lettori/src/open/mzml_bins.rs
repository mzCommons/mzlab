//! An mzML of an ion-mobility run with one spectrum per drift bin (msconvert without `--combineIonMobilitySpectra`), or of a SONAR run with one per
//! quadrupole position: the bins of one frame and one precursor window are one scan, as the readers of the makers' files and the combined mzML give it.
//! Read bin by bin, every chromatogram is a comb and every area wrong.
use super::super::mzml_extra::param_list;
use super::super::mzml_header::tag_di;
use super::{field, NumpressReader};
use mzlab_core::error::{Error, Result};
use mzlab_core::method::{self, obj, text, V};
use mzlab_core::mzml::{mobility_of, Spectrum};
use mzlab_core::mzmlwrite::{Column, Frame, SpectrumExtra, DRIFT_ARRAY};
use mzlab_core::readers::{Field, Position, ScanEntry};
use mzlab_core::scantable::Row;

/// An isolation window this wide (m/z) is one of all ions or of DIA.
const WIDE: f64 = 10.0;

/// A turned copy has one scan for each drift bin; no fewer times than this make the match telling.
const TURNED_LEAST: usize = 50;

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
        if !self.binned {
            return;
        }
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

/// The functions of a Waters mobility run that are another one turned over: their scan times (min) are, one for one, the drift times (ms) of the bins of
/// another function. Their points are those of that function again, on a false time axis (`waters/drift.rs` says the same of a folder).
pub(super) fn turned(rows: &[Row]) -> Vec<&str> {
    let mut of: Vec<(&str, Vec<f64>, Vec<f64>)> = Vec::new();
    for r in rows {
        let Some(f) = function(&r.native) else {
            continue;
        };
        let k = match of.iter().position(|e| e.0 == f) {
            Some(k) => k,
            None => {
                of.push((f, Vec::new(), Vec::new()));
                of.len() - 1
            }
        };
        let Some((_, times, drifts)) = of.get_mut(k) else {
            continue;
        };
        if times.last().is_none_or(|t| t.to_bits() != r.rt.to_bits()) {
            times.push(r.rt);
        }
        if let Some((d, "ms")) = r.mob {
            drifts.push(d);
        }
    }
    for (_, times, drifts) in &mut of {
        for v in [times, drifts] {
            v.sort_by(f64::total_cmp);
            v.dedup();
        }
    }
    // the times of a copy are written rounded, so they may leave the drift axis by a part of a bin
    let same = |a: &[f64], b: &[f64]| {
        let span = b.last().zip(b.first()).map_or(0.0, |(l, f)| l - f);
        let bin = span / b.len().max(2).saturating_sub(1) as f64;
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.1 * bin)
    };
    of.iter()
        .filter(|(f, times, _)| {
            times.len() >= TURNED_LEAST
                && of
                    .iter()
                    .any(|(g, _, drifts)| g != f && same(times, drifts))
        })
        .map(|e| e.0)
        .collect()
}

/// `function=F` of a Waters native id.
fn function(native: &str) -> Option<&str> {
    let (f, _) = native.split_once(' ')?;
    f.starts_with("function=").then_some(f)
}

/// The note of a function left out as a turned copy.
pub(super) fn turned_note(name: &str, function: &str) -> String {
    let n = function.trim_start_matches("function=");
    format!("{name}: function {n}: a copy of another function turned over (its scan times are drift times), its scans are left out")
}

/// The `method/1` document of an mzML: the one it carries (mzLab's), else the notes of the turned copies left out, else `{}`.
pub(super) fn method_of(name: &str, head: &str, rows: &[Row]) -> String {
    if let Some(m) = method::from_userparam(head) {
        return m;
    }
    let notes: Vec<V> = turned(rows)
        .into_iter()
        .filter_map(|f| {
            let place = turned_note(name, f);
            obj(vec![
                ("key", text("meta.notDecoded")),
                ("place", text(&place)),
            ])
        })
        .collect();
    let doc = (!notes.is_empty()).then(|| {
        obj(vec![
            ("schema", Some(V::s(method::SCHEMA))),
            ("warnings", Some(V::Arr(notes))),
        ])
    });
    doc.flatten().map_or_else(|| "{}".to_string(), |d| d.json())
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
        let copies = turned(rows);
        v.retain(|g| {
            let f = rows.get(g.0 as usize).and_then(|r| function(&r.native));
            f.is_none_or(|f| !copies.contains(&f))
        });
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

/// Whether row `b` is one more bin of the scan of row `a`, the one before it. Two Waters functions at one time are two scans.
fn same_frame(a: &Row, b: &Row) -> bool {
    function(&a.native) == function(&b.native)
        && a.level == b.level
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
struct Glance {
    id: String,
    level: String,
    time: String,
    target: String,
    drift: bool,
}

/// The spectrum `xml` (up to before its closing tag), `None` for one whose points carry a mobility of their own: a combined one. The tags are read, not
/// searched: attributes come in any order, with either quote and with spaces around `=`.
fn glance(xml: &str) -> Option<Glance> {
    let (head, arrays) = xml.split_at(xml.find("<binaryDataArrayList").unwrap_or(xml.len()));
    if tag_di(arrays)
        .iter()
        .any(|t| mobility_of(t.get("accession")).is_some())
    {
        return None;
    }
    let tags = tag_di(head);
    // the first part of a file holds its header too: the spectrum starts at its own tag
    let from = tags.iter().rposition(|t| t.name == "spectrum").unwrap_or(0);
    let own = tags.get(from..).unwrap_or_default();
    let found = |acc: &str| own.iter().find(|t| t.get("accession") == acc);
    let value = |acc: &str| found(acc).map_or("", |t| t.get("value")).to_string();
    Some(Glance {
        id: own.first().map_or("", |t| t.get("id")).to_string(),
        level: value("MS:1000511"),
        time: value("MS:1000016"),
        target: value("MS:1000827"),
        drift: found("MS:1002476").or(found("MS:1002815")).is_some(),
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
                && (&a.level, &a.time, &a.target) == (&b.level, &b.time, &b.target)
                && (a.drift && b.drift || next_in_block(&a.id, &b.id))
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
