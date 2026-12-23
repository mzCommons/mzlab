//! Which MS2 scans belong to a row. An isolation window lets the neighbours of the picked ion in, so a row inside the window is not enough: the row must be the
//! ion the scan isolated (`Scan::isolated_ion`), else it would get the fragments, and the library name, of another compound. A scan of its isotope peak counts
//! when the window holds the row too, and only when no scan of the ion itself is there. Where no scan picks a single ion (a DIA file) or the masses are
//! nominal (unit resolution) the window decides alone.

use crate::sortc::SortC;
use mzlab_core::acquisition::of_file;
use mzlab_core::idxread::{Index, ReadAt, Scan};
use mzlab_core::isolated_ion::is_isotope;

/// Half window around the precursor of a scan that declares no isolation window, m/z (the one `ms2::link` assumes).
const HALF_WINDOW: f64 = 0.6;
/// The row and the isolated ion are the same within this share of the m/z: the instrument picks the ion in one survey scan, and on a TOF one scan is up to
/// 6 ppm off the mean m/z of the peak.
const SAME: f64 = 1e-5;
/// The same on a time-of-flight file, Da: the instrument writes the ion it picked before the last calibration, so all its picks lie to one side of the peaks.
pub(crate) const TOF_PICK: f64 = 0.02;

/// Whether the survey scans come from a time-of-flight analyzer: the file says so, or it is of high resolution and names none (`HRMS`).
pub(crate) fn time_of_flight<R: ReadAt>(index: &Index<R>) -> bool {
    let (mut tof, mut all) = (0usize, 0usize);
    for s in index.scans.iter().filter(|s| s.level == 1 && !s.is_lock()) {
        all += 1;
        tof += usize::from(matches!(s.an.as_deref(), Some("TOFMS" | "HRMS")));
    }
    tof * 2 > all
}

/// Two rows of one ion (isomers) differ by the noise of their m/z only, under this share of it.
pub(crate) const ONE_ION: f64 = 3e-6;

/// A row an MS2 scan can belong to: its number, its m/z, whether its peak holds the scan and how far its apex is, min.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Near {
    pub row: usize,
    pub mz: f64,
    pub holds: bool,
    pub d_rt: f64,
}

/// The row of a scan of `prec` among those within `window` Da of it. A peak that holds the scan comes first, then the closest m/z. The rows of that same ion
/// are isomers: which of them has the closer m/z is noise, so the nearest apex wins, then the closer m/z, then the first row.
pub(crate) fn row_of_scan(prec: f64, window: f64, near: &[Near]) -> Option<usize> {
    let held = near.iter().any(|n| n.holds);
    let fit = || near.iter().filter(move |n| n.holds || !held);
    let off = |n: &Near| (n.mz - prec).abs();
    let first = fit().min_by(|a, b| off(a).total_cmp(&off(b)).then(a.row.cmp(&b.row)))?;
    // at unit resolution the m/z of a row is known to a tenth
    let noise = if window >= 0.1 {
        window / 5.0
    } else {
        ONE_ION * prec
    };
    fit()
        .filter(|n| (n.mz - first.mz).abs() <= noise)
        .min_by(|a, b| {
            (a.d_rt.total_cmp(&b.d_rt))
                .then(off(a).total_cmp(&off(b)))
                .then(a.row.cmp(&b.row))
        })
        .map(|n| n.row)
}

/// A row as the choice of its scans needs it: m/z, charge (0 = not known), polarity and the edges of the peak, min.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ion {
    pub mz: f64,
    pub charge: i8,
    pub polarity: i8,
    pub rt: (f64, f64),
}

/// The scans found for a row (indices into `Index::scans`, in time order).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Found {
    pub scans: Vec<u32>,
    /// `false`: no scan of the row's ion; these are the scans of a co-isolated one, to look at and never to name the row.
    pub own: bool,
}

impl Found {
    /// The scan with the highest TIC.
    pub fn best<R: ReadAt>(&self, index: &Index<R>) -> Option<u32> {
        let tic = |g: u32| index.scans[g as usize].tic;
        self.scans
            .iter()
            .copied()
            .max_by(|&x, &y| tic(x).total_cmp(&tic(y)))
    }

    /// The scans when they are of the row's ion.
    pub fn of_the_row(self) -> Option<Found> {
        self.own.then_some(self)
    }
}

/// How a scan stands to a row that its window holds.
#[derive(Clone, Copy, PartialEq)]
enum Link {
    Same,
    /// The ion as a time-of-flight instrument picks it (`TOF_PICK`).
    Close,
    Isotope,
    Other,
}

/// Half of the last digit of an unpicked target typed to two decimals in a method («524.21» is exact to 0.005), 0 for a measured m/z.
/// The index stores `precursor` as `f64` without original text precision, so integer/1-decimal widenings (±0.5/±0.05 Da) are not inferred.
fn typed_half(s: &Scan, mz: f64) -> f64 {
    if s.path.is_some() {
        return 0.0;
    }
    if (mz * 100.0 - (mz * 100.0).round()).abs() < 1e-6 {
        0.005
    } else {
        0.0
    }
}

/// The MS2 scans of a file in time order, and whether the isolated ion can be told from its neighbours in it.
pub(crate) struct Ms2Scans {
    pub by_rt: Vec<u32>,
    /// `false`: unit resolution, or DIA windows, which hold many ions and pick none.
    picks: bool,
    tof: bool,
}

impl Ms2Scans {
    pub fn of<R: ReadAt>(index: &Index<R>) -> Ms2Scans {
        let level = |two: bool| -> Vec<&Scan> {
            let it = index.scans.iter();
            it.filter(|s| (s.level >= 2) == two).collect()
        };
        let mut by_rt: Vec<u32> = (0..index.scans.len() as u32)
            .filter(|&g| index.scans[g as usize].level == 2 && !index.scans[g as usize].is_lock())
            .collect();
        by_rt.sortc_by(|&a, &b| {
            let rt = |g: u32| index.scans[g as usize].rt;
            rt(a).total_cmp(&rt(b))
        });
        let dia = matches!(of_file(&level(false), &level(true)).0, Some(("DIA", _)));
        Ms2Scans {
            by_rt,
            picks: index.hr1() && !dia,
            tof: time_of_flight(index),
        }
    }

    fn link(&self, s: &Scan, ion: &Ion) -> Link {
        if !self.picks {
            return Link::Same;
        }
        let Some(p) = s.isolated_ion() else {
            return Link::Other;
        };
        let z = i64::from(ion.charge).abs().max(1);
        if (p - ion.mz).abs() <= (SAME * p).max(typed_half(s, p)) {
            Link::Same
        } else if self.tof && (p - ion.mz).abs() <= TOF_PICK {
            Link::Close
        } else if is_isotope(ion.mz, p, Some(z)) {
            Link::Isotope
        } else {
            Link::Other
        }
    }

    /// The scans for a row, among those whose isolation window holds its m/z and whose time lies between its edges: the ones that isolated its ion, else its
    /// isotope peak, else (`own` false) all of them.
    pub fn of_ion<R: ReadAt>(&self, index: &Index<R>, ion: &Ion) -> Found {
        let scan = |g: u32| &index.scans[g as usize];
        let a = self.by_rt.partition_point(|&g| scan(g).rt < ion.rt.0);
        let held: Vec<(u32, Link)> = self.by_rt[a..]
            .iter()
            .copied()
            .take_while(|&g| scan(g).rt <= ion.rt.1)
            .filter(|&g| {
                let s = scan(g);
                let (lo, hi) = match (s.iso, s.precursor) {
                    (Some((a, b)), _) => (a, b),
                    (None, Some(p)) if p != 0.0 => (p - HALF_WINDOW, p + HALF_WINDOW),
                    _ => return false,
                };
                (lo..=hi).contains(&ion.mz)
                    && (s.polarity == ion.polarity || (ion.polarity != 0 && s.polarity == 0))
            })
            .map(|g| (g, self.link(scan(g), ion)))
            .collect();
        let of = |l: Link| -> Vec<u32> { held.iter().filter(|h| h.1 == l).map(|h| h.0).collect() };
        for l in [Link::Same, Link::Close, Link::Isotope] {
            let scans = of(l);
            if !scans.is_empty() {
                return Found { scans, own: true };
            }
        }
        Found {
            scans: of(Link::Other),
            own: false,
        }
    }
}
