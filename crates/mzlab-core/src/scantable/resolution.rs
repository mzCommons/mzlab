//! High resolution read from the peaks, for a file that names no analyzer or a quadrupole alone: an mzXML has room for one analyzer and msconvert writes
//! the first, so a Q-Orbitrap and a Q-TOF both read `quadrupole`. The same look serves an mzML (`from_data`) and a reader (`reader_names_it`).

use super::{hr_of, Head, Row, Source, Table};
use crate::error::Result;
use crate::idxread::ReadAt;
use crate::mzml::{Item, Spectrum};
use crate::mzmlwrite::Header;
use crate::readers::Reader;

/// The detector (MS:1000624) that only an Orbitrap and an FT-ICR have: it names the analyzer of an mzXML of msconvert, which holds just the first one.
pub(crate) const IMAGE_CURRENT: &str = "inductive detector";

/// The analyzer written when the peaks show high resolution, for a file that names no analyzer or a quadrupole alone.
pub const FROM_DATA: &str = "HRMS";

/// Neighbouring scans that are looked at, from the middle of the run (neighbours share the block a reader fetches: the look costs a few blocks of 1 MB).
const RUN: usize = 12;
/// Bytes of the scans of an mzML that are looked at, all together: twelve ordinary ones, or the first few of a run whose profile scans take more
/// than 1 MB each (a time of flight over a wide range).
const LOOK_BYTES: u64 = 12 << 20;
/// Only peaks up to this m/z: above it the peaks of a high-resolution scan are wide too.
const TOP_MZ: f64 = 1000.0;
/// Fewer gaps than this say nothing.
const MIN_GAPS: usize = 100;
/// Two centroids of one scan this close need a resolving power of thousands: unit-resolution peaks are 0.5 wide or more.
const CLOSE: f64 = 0.02;
/// The share of close gaps in high-resolution centroids. Above the range the points are a profile, whatever the label says.
const SHARE: std::ops::RangeInclusive<f64> = 0.05..=0.75;
/// The lowest share for a Waters file, whose analyzer msconvert never names: a sparse Q-TOF run has few close gaps, a quadrupole none. A dense ion trap
/// has as many, but its file names it.
const WATERS_SHARE: f64 = 0.02;
/// Profile peaks measured, and their median m/z over width at half height: a unit-resolution peak of 0.5 gives 2000 at `TOP_MZ`.
const MIN_PEAKS: usize = 20;
const MIN_POWER: f64 = 4000.0;
/// A profile peak lower than this share of the tallest point is noise.
const NOISE: f64 = 0.05;
/// Points at or above half height that make a width.
const MIN_POINTS: usize = 3;

/// Whether an analyzer read from the header leaves the resolution open.
fn open(an: &str) -> bool {
    matches!(an, "?" | "SQMS")
}

/// What the scans looked at show.
#[derive(Default)]
struct Look {
    /// Gaps between neighbouring centroids, and those under `CLOSE`.
    gaps: usize,
    close: usize,
    /// The ids are the ones of a Waters file.
    waters: bool,
    /// m/z over width at half height of the profile peaks.
    power: Vec<f64>,
}

impl Look {
    fn add(&mut self, s: &Spectrum) {
        self.waters |= s.id.starts_with("function=");
        let (mut n, mut close) = (0, 0);
        for w in s.mz.windows(2) {
            if let [a, b] = w
                && *b <= TOP_MZ
                && b > a
            {
                n += 1;
                close += usize::from(b - a < CLOSE);
            }
        }
        if s.profile || (n >= MIN_GAPS / 5 && close as f64 > SHARE.end() * n as f64) {
            self.widths(s);
        } else {
            self.gaps += n;
            self.close += close;
        }
    }

    /// The width at half height of every profile peak that stands out.
    fn widths(&mut self, s: &Spectrum) {
        let n = s.mz.len().min(s.intensity.len());
        let y: Vec<f64> = (0..n).map(|i| s.intensity_f64(i)).collect();
        let floor = NOISE * y.iter().copied().fold(0.0, f64::max);
        let mut i = 1;
        while i + 1 < n {
            let (top, mz) = (y[i], s.mz[i]);
            if mz > TOP_MZ {
                break;
            }
            if top <= floor || top <= y[i - 1] || top < y[i + 1] {
                i += 1;
                continue;
            }
            let half = top / 2.0;
            let (mut a, mut b) = (i, i);
            while a > 0 && y[a] >= half {
                a -= 1;
            }
            while b + 1 < n && y[b] >= half {
                b += 1;
            }
            // the m/z where the side from the point under half height `u` to the one over it `o` crosses it
            let cross = |u: usize, o: usize| {
                let share = (half - y[u]) / (y[o] - y[u]);
                s.mz[u] + share * (s.mz[o] - s.mz[u])
            };
            if y[a] < half && y[b] < half && b - a > MIN_POINTS {
                let width = cross(b, b - 1) - cross(a, a + 1);
                if width > 0.0 {
                    self.power.push(mz / width);
                }
            }
            i = b.max(i + 1);
        }
    }

    fn high(mut self) -> bool {
        let share = self.close as f64 / self.gaps.max(1) as f64;
        let few = self.waters && (WATERS_SHARE..*SHARE.end()).contains(&share);
        if self.gaps >= MIN_GAPS && (few || SHARE.contains(&share)) {
            return true;
        }
        let half = self.power.len() / 2;
        self.power.len() >= MIN_PEAKS
            && *self.power.select_nth_unstable_by(half, f64::total_cmp).1 >= MIN_POWER
    }
}

/// The `RUN` middle ones of `all`.
fn middle<T: Copy>(all: &[T]) -> impl Iterator<Item = T> + '_ {
    let from = (all.len() / 2).saturating_sub(RUN / 2);
    all.iter().skip(from).take(RUN).copied()
}

/// Reads the resolution from the peaks when no scan names a sharper analyzer or a resolving power: `FROM_DATA` for all of them when it is high.
/// The survey scans are looked at, or the product-ion scans of a file without survey.
pub(super) fn from_data<R: ReadAt>(src: &mut Source<'_, R>, t: &mut Table) {
    let silent = |r: &Row| open(r.an) && r.res.is_none_or(|v| v == 0.0);
    if !t.rows.iter().all(silent) {
        return;
    }
    let survey = t.rows.iter().any(|r| r.level == 1);
    let scans = t.rows.iter().filter(|r| (r.level == 1) == survey);
    let scans: Vec<(u64, u64)> = scans.map(|r| (r.start, r.end)).collect();
    let mut look = Look::default();
    let mut left = LOOK_BYTES;
    for (a, b) in middle(&scans) {
        let Some(rest) = left.checked_sub(b - a) else {
            continue;
        };
        left = rest;
        let Ok(bytes) = src.read_long(a, b) else {
            return;
        };
        let Ok(bytes) = crate::mzml::with_start(bytes, a, |head| src.r.read_at(0, head)) else {
            return;
        };
        // a scan that cannot be decoded says nothing here; the index reports it
        let _ = crate::mzml::parse_one(&bytes, |item| {
            if let Item::Spectrum(s) = item {
                look.add(&s);
            }
        });
        src.give(bytes);
    }
    if look.high() {
        t.rows.iter_mut().for_each(|r| r.an = FROM_DATA);
        let ms1 = t.rows.iter().filter(|r| r.level == 1);
        t.hr1 = hr_of(&ms1.map(|r| (r.an, r.res)).collect::<Vec<_>>());
    }
}

/// Adds an analyzer to the header the rows of a reader are named from (the header of the mzML we write does not get it).
fn name(h: &mut Header, analyzer: &str) {
    let term = ("analyzer".into(), String::new(), analyzer.into());
    h.components.push(term);
}

/// The same look at sample `c` of a reader before its first row: `h`, the header its rows are named from, gets `FROM_DATA` as an analyzer, or
/// the detector that names one.
pub(crate) fn reader_names_it(l: &mut dyn Reader, c: usize, h: &mut Header) -> Result<()> {
    if !Head::da_testata(h).is_some_and(|head| open(head.analyzer("", None))) {
        return Ok(());
    }
    if h.components.iter().any(|c| c.2.contains(IMAGE_CURRENT)) {
        name(h, IMAGE_CURRENT);
        return Ok(());
    }
    let levels: Vec<u8> = l.index_without_tic(c)?.iter().map(|v| v.livello).collect();
    let survey = levels.contains(&1);
    let scans: Vec<usize> = (0..levels.len())
        .filter(|&k| levels.get(k).is_some_and(|v| (*v == 1) == survey))
        .collect();
    let mut look = Look::default();
    for k in middle(&scans) {
        let Ok(s) = l.scan(c, k) else { continue };
        // a scan that names its analyzer in the filter, or its resolving power, speaks for the file
        let extra = l.row_extra(c, k, &s);
        let head = Head::da_testata(h);
        let named = head.is_some_and(|head| !open(head.analyzer(&s.filter, None)));
        let power = extra.params.iter().any(|p| p.0 == "opentfraw.resolution");
        #[cfg(feature = "precursori")]
        let power = power || extra.cv_params.iter().any(|p| p.accession == "MS:1000800");
        if named || power {
            return Ok(());
        }
        look.add(&s);
    }
    if look.high() {
        name(h, FROM_DATA);
    }
    Ok(())
}

/// The resolution of a run told while its scans go by, for the centroider, which has no scan table to ask (`Table::hr1`): the analyzer that the header or
/// the filter names, else the peaks. The survey scans count, or the others in a run without survey.
#[derive(Default)]
pub(crate) struct Sharp {
    survey: Seen,
    others: Seen,
}

#[derive(Default)]
struct Seen {
    look: Look,
    filters: Vec<String>,
}

impl Sharp {
    pub fn add(&mut self, s: &Spectrum) {
        let seen = if s.level == 1 {
            &mut self.survey
        } else {
            &mut self.others
        };
        seen.look.add(s);
        seen.filters.push(s.filter.clone());
    }

    /// Whether the run is high resolution; `h`: its header.
    pub fn high(self, h: &Header) -> bool {
        let seen = if self.survey.filters.is_empty() {
            self.others
        } else {
            self.survey
        };
        let head = Head::da_testata(h);
        let an = |f: &String| head.as_ref().map_or("?", |x| x.analyzer(f, None));
        let rows: Vec<(&'static str, Option<f64>)> =
            seen.filters.iter().map(|f| (an(f), None)).collect();
        if rows.iter().all(|r| open(r.0)) {
            return seen.look.high();
        }
        hr_of(&rows)
    }
}

#[cfg(test)]
#[path = "tests_resolution.rs"]
mod tests;
