//! A Thermo `.raw` whose index is lost (`opentfraw::recover`): the points of each scan packet, in their order, and nothing else. Level (0), polarity,
//! time, precursor and filter are written with the index and the events, so they are not stated: no one of them is made up.

use super::*;
use crate::readers::NO_INDEX;
use opentfraw::recover::{packet, packets};

pub(super) struct CutReader {
    src: Stream,
    name: String,
    sha1: Option<Option<String>>,
    /// Where the packet of each row starts.
    at: Vec<u64>,
    rows: Vec<ScanEntry>,
    /// Packets that hold a profile and no centroid list: without the calibration of their event they give no m/z.
    empty: usize,
    samples: Vec<Sample>,
}

/// The scans of a file that has lost its index; `None` when no packet with points can be walked.
pub(super) fn open(
    mut src: Stream,
    name: &str,
    sha1: Option<Option<String>>,
    limits: &Limits,
) -> Option<Result<Box<dyn Reader>>> {
    let found = packets(&mut src).ok()?;
    if let Err(e) = limits.ok_entries(found.len() as u64) {
        return Some(Err(e));
    }
    let mut at = Vec::new();
    let mut rows = Vec::new();
    let mut empty = 0;
    for (k, &start) in found.iter().enumerate() {
        let peaks = packet(&mut src, start).ok().map(|p| p.peaks);
        let Some(peaks) = peaks.filter(|p| !p.is_empty()) else {
            empty += 1;
            continue;
        };
        at.push(start);
        rows.push(ScanEntry {
            // the number of the packet, counted from the first: the file's own first number is lost with the index
            id: format!("controllerType=0 controllerNumber=1 scan={}", k + 1),
            rt: 0.0,
            livello: 0,
            polarita: 0,
            tic: peaks.iter().map(|p| f64::from(p.abundance)).sum(),
            base_peak: None,
            filtro: String::new(),
            precursore: None,
            position: None,
        });
    }
    if rows.is_empty() {
        return None;
    }
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let samples = vec![Sample {
        id: 1,
        name: stem.to_string(),
        scansioni: rows.len(),
        size: None,
    }];
    Some(Ok(Box::new(CutReader {
        src,
        name: name.to_string(),
        sha1,
        at,
        rows,
        empty,
        samples,
    })))
}

impl CutReader {
    fn one(&self, c: usize) -> Result<()> {
        if c != 0 {
            return Err(Error::new("error.badIndex").with("c", c));
        }
        Ok(())
    }
}

impl Reader for CutReader {
    fn format(&self) -> Format {
        Format::ThermoRaw
    }
    fn not_carried(&self) -> &'static [(&'static str, &'static str)] {
        crate::conv::THERMO
    }
    fn samples(&self) -> &[Sample] {
        &self.samples
    }
    fn index(&mut self, c: usize) -> Result<&[ScanEntry]> {
        self.one(c)?;
        Ok(&self.rows)
    }
    fn scan(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        self.one(c)?;
        let (Some(&start), Some(row)) = (self.at.get(k), self.rows.get(k)) else {
            return Err(Error::new("error.badIndex").with("k", k));
        };
        let p = packet(&mut self.src, start)
            .map_err(|e| Error::new("err.file.raw").with("detail", e))?;
        Ok(Spectrum {
            index: k,
            id: row.id.clone(),
            level: 0,
            rt: 0.0,
            polarity: 0,
            profile: false,
            filter: String::new(),
            precursor: None,
            mz: p.peaks.iter().map(|x| x.mz).collect(),
            intensity: p.peaks.iter().map(|x| x.abundance).collect(),
            wide: None,
        })
    }
    fn scan_header(&mut self, c: usize, _k: usize) -> Result<Vec<Field>> {
        self.one(c)?;
        Ok(Vec::new())
    }
    fn chromatograms(&mut self, c: usize) -> Result<Vec<ChromatogramEntry>> {
        self.one(c)?;
        Ok(Vec::new())
    }
    fn chromatogram(&mut self, _c: usize, id: &str) -> Result<Chromatogram> {
        Err(Error::new("err.channel.unknown").with("id", id))
    }
    fn method(&mut self, c: usize) -> Result<String> {
        self.one(c)?;
        let bytes = std::io::Seek::seek(&mut self.src, std::io::SeekFrom::End(0)).unwrap_or(0);
        let source = crate::method::Source {
            format: "thermo-raw",
            files: vec![crate::method::SrcFile {
                name: self.name.clone(),
                sha1: self.sha1.clone().flatten(),
                bytes,
            }],
            sample: None,
        };
        let doc = crate::method::obj(vec![
            ("schema", Some(crate::method::V::s(crate::method::SCHEMA))),
            ("origin", crate::method::origin(&source, None)),
        ]);
        Ok(doc.map_or_else(String::new, |d| d.json()))
    }
    fn scan_extra(&mut self, _c: usize, _k: usize, _s: &Spectrum) -> SpectrumExtra {
        SpectrumExtra {
            untimed: true,
            ..SpectrumExtra::default()
        }
    }
    fn losses(&mut self, c: usize) -> Result<Losses> {
        self.one(c)?;
        let n = self.rows.len();
        Ok(Losses::of(n + self.empty, n, TRUNCATED)
            .with_other_mz(NO_INDEX)
            .with_no_times(true))
    }
}
