//! Published product ions of a listed compound (`frags` in the lists) looked up in the MS2 spectra of the run (MGF of `spectra.ms2`). Fragments support a family,
//! never one isomer, so they do not raise a level; a spectrum with none of them takes back what a series or a constant area added.

use super::identity::lower;
use super::Hit;
use crate::aligned::Aligned;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out};

/// A peak counts from this share of the base peak.
const MIN_REL: f64 = 0.01;
/// Window of a fragment in Da at high resolution; a unit-resolution table uses its own window.
const FRAG_DA: f64 = 0.01;
/// How far in minutes the spectrum may be from the apex of the row.
const RT_MIN: f64 = 0.2;

/// What the spectra of a row say about the listed fragments of its ion.
pub struct Fragments {
    pub seen: Vec<f64>,
    pub listed: usize,
}

impl Fragments {
    pub fn write(&self, o: &mut Out) {
        o.raw(",\"bg_fragments\":[");
        for (n, &mz) in self.seen.iter().enumerate() {
            o.raw(if n > 0 { "," } else { "" }).num(round(mz, 4));
        }
        o.raw("],\"bg_fragments_listed\":").int(self.listed as i64);
    }
}

struct Spec {
    mz: f64,
    rt: Option<f64>,
    peaks: Vec<(f64, f64)>,
}

fn read(text: &[u8]) -> Result<Vec<Spec>> {
    let bad = || Error::new("error.badStatInput").with("detail", "spectra (MGF)");
    let text = std::str::from_utf8(text).map_err(|_| bad())?;
    let (mut out, mut open) = (Vec::new(), None::<Spec>);
    let mut blocks = 0;
    for line in text.lines().map(str::trim) {
        if line == "BEGIN IONS" {
            blocks += 1;
            open = Some(Spec {
                mz: 0.0,
                rt: None,
                peaks: Vec::new(),
            });
        } else if line == "END IONS" {
            out.extend(open.take());
        } else if let Some(s) = open.as_mut() {
            let first = |v: &str| v.split_whitespace().next().and_then(|x| x.parse().ok());
            if let Some(v) = line.strip_prefix("PEPMASS=") {
                s.mz = first(v).unwrap_or(0.0);
            } else if let Some(v) = line.strip_prefix("RTINSECONDS=") {
                s.rt = first(v).map(|x: f64| x / 60.0);
            } else if !line.contains('=') {
                let mut words = line.split_whitespace().map(str::parse::<f64>);
                if let (Some(Ok(mz)), Some(Ok(i))) = (words.next(), words.next()) {
                    s.peaks.push((mz, i));
                }
            }
        }
    }
    if blocks == 0 && !text.trim().is_empty() {
        return Err(bad());
    }
    Ok(out)
}

/// Adds the fragment evidence to the rows whose listed ion has fragments and that have an MS2 spectrum of their own m/z and time.
pub fn apply(
    t: &Aligned,
    ppm: f64,
    da: f64,
    unit: bool,
    mgf: &[u8],
    hits: &mut [Hit],
) -> Result<()> {
    let spectra = read(mgf)?;
    for h in hits.iter_mut().filter(|h| !h.ion.frags.is_empty()) {
        let (mz, rt) = (t.mz[h.row], t.rt[h.row]);
        let win = if unit { da } else { mz * ppm * 1e-6 };
        let own: Vec<&Spec> = spectra
            .iter()
            .filter(|s| (s.mz - mz).abs() <= win && s.rt.is_none_or(|r| (r - rt).abs() <= RT_MIN))
            .collect();
        if own.is_empty() {
            h.reason.push_str("; no MS2 spectrum of this row");
            continue;
        }
        let tol = if unit { da } else { FRAG_DA };
        let found = |f: f64| {
            own.iter().any(|s| {
                let base = s.peaks.iter().fold(0.0_f64, |m, p| m.max(p.1));
                s.peaks
                    .iter()
                    .any(|p| (p.0 - f).abs() <= tol && p.1 > 0.0 && p.1 >= MIN_REL * base)
            })
        };
        let seen: Vec<f64> = h.ion.frags.iter().copied().filter(|&f| found(f)).collect();
        let listed = h.ion.frags.len();
        if seen.is_empty() {
            h.reason.push_str(
                "; its MS2 shows none of the published fragments: the signal may be another compound",
            );
            lower(h);
        } else {
            h.reason.push_str(&format!(
                "; its MS2 shows {} of {listed} published fragments, which other isomers can also give",
                seen.len()
            ));
        }
        h.fragments = Some(Fragments { seen, listed });
    }
    Ok(())
}
