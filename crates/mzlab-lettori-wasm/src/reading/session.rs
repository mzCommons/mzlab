//! The session interface of a module, in plain Rust (the `wasm_bindgen` functions of `lib.rs` only convert): a reader stays open under a handle, and the engine's external reader asks it for the
//! index, a scan, a chromatogram, the header of a scan and the method. Answers are JSON, or one byte array for the index and a scan (`mzlab_core::transport`); an error is `{error_key, params}`.
use std::collections::HashMap;

use super::json_text::{chromatograms_json, fields_json, header_json, rows, samples_json};
use mzlab_core::json::Out;
use mzlab_core::mzml::Spectrum;
use mzlab_core::readers::{Reader, Skips};
use mzlab_core::transport::{encode_extra, encode_index, encode_scan};
use mzlab_core::Result;

#[derive(Default)]
pub struct Sessions {
    open: HashMap<u32, Box<dyn Reader>>,
    next: u32,
    // the last scan of `scan_parts`, whose columns the engine reads in place
    last: Option<Spectrum>,
    // which scan `last` is: (handle, sample, scan)
    last_of: (u32, usize, usize),
}

impl Sessions {
    /// Keeps `l` open and gives its handle.
    pub fn insert(&mut self, l: Box<dyn Reader>) -> u32 {
        self.next += 1;
        self.open.insert(self.next, l);
        self.next
    }

    pub fn close(&mut self, h: u32) {
        self.open.remove(&h);
    }

    pub(super) fn reader(&mut self, h: u32) -> Result<&mut Box<dyn Reader>> {
        self.open
            .get_mut(&h)
            .ok_or_else(|| mzlab_core::Error::new("error.badIndex").with("h", h))
    }

    /// `{formato, campioni:[{id,name,scans}], not_carried:[[field,reason]]}` of the reader.
    pub fn samples(&mut self, h: u32) -> Result<String> {
        let l = self.reader(h)?;
        let mut o = Out::default();
        o.raw("{\"formato\":")
            .str(l.format().id())
            .raw(",\"campioni\":");
        samples_json(&mut o, l.samples());
        // what the mzML of this reader leaves out (`Reader::not_carried`), for the `conversion/1` of the engine's writer
        o.raw(",\"not_carried\":");
        rows(&mut o, l.not_carried(), |r| vec![r.0, r.1]);
        o.raw("}");
        Ok(std::mem::take(&mut o.0))
    }

    /// The index of sample `c` as one block of bytes in columns (`transport.rs`).
    pub fn index(&mut self, h: u32, c: usize) -> Result<Vec<u8>> {
        Ok(encode_index(self.reader(h)?.index(c)?))
    }

    /// `index` as `Reader::index_rows` gives it.
    #[cfg(feature = "bruker")]
    pub fn index_rows(&mut self, h: u32, c: usize) -> Result<Vec<u8>> {
        Ok(encode_index(self.reader(h)?.index_rows(c)?))
    }

    /// Scan `k` of sample `c` as one block of bytes: a fixed head, the m/z, the intensities (`transport.rs`). The id and the filter are those of the index.
    pub fn scan(&mut self, h: u32, c: usize, k: usize) -> Result<Vec<u8>> {
        Ok(encode_scan(&self.reader(h)?.scan_data(c, k)?))
    }

    /// The profile points scan `k` of sample `c` keeps apart from its peaks (`Reader::scan_profile`), as `scan` writes a scan; `None` when it has none.
    #[cfg(feature = "thermo")]
    pub fn scan_profile(&mut self, h: u32, c: usize, k: usize) -> Result<Option<Vec<u8>>> {
        let s = self.reader(h)?.scan_profile(c, k)?;
        Ok(s.map(|s| encode_scan(&s)))
    }

    /// Scan `k` of sample `c` kept here until the next one: `scan_parts` hands over views of its columns instead of a block.
    pub fn scan_parts(&mut self, h: u32, c: usize, k: usize) -> Result<&Spectrum> {
        self.last = None;
        let s = self.reader(h)?.scan_data(c, k)?;
        self.last_of = (h, c, k);
        Ok(self.last.insert(s))
    }

    /// What the mzML says of scan `k` of sample `c` besides its points (`Reader::scan_extra`, `transport::encode_extra`), for the scan as this
    /// reader gives it: the one `scan_parts` just handed over when it is that scan, else read again.
    pub fn scan_extra(&mut self, h: u32, c: usize, k: usize) -> Result<Vec<u8>> {
        self.extra_of(h, c, k, false)
    }

    /// `Reader::decoded_elsewhere` of scan `k`, of which only the intensities are given.
    #[cfg(feature = "bruker")]
    pub fn decoded_elsewhere(&mut self, h: u32, c: usize, k: usize, y: Vec<f64>) -> Result<()> {
        let s = Spectrum {
            wide: Some(y),
            ..Default::default()
        };
        self.reader(h)?.decoded_elsewhere(c, k, &s)
    }

    /// `scan_extra` less what no row of the index reads (`Reader::row_extra`): what the engine builds the `.mzidx` from.
    pub fn row_extra(&mut self, h: u32, c: usize, k: usize) -> Result<Vec<u8>> {
        self.extra_of(h, c, k, true)
    }

    fn extra_of(&mut self, h: u32, c: usize, k: usize, row: bool) -> Result<Vec<u8>> {
        let kept = self.last.take().filter(|_| self.last_of == (h, c, k));
        let l = self.reader(h)?;
        let s = match kept {
            Some(s) => s,
            // a scan that does not decode keeps what its row says (`Skips`), as in the app
            None => {
                let s = l.scan_data(c, k);
                Skips::default().take(&mut **l, (c, k), s)?
            }
        };
        let e = if row {
            l.row_extra(c, k, &s)
        } else {
            l.scan_extra(c, k, &s)
        };
        self.last = Some(s);
        self.last_of = (h, c, k);
        Ok(encode_extra(&e))
    }

    /// Scan `k` of sample `c` with the mobility of its points (`mobility_frames::pack`).
    #[cfg(any(
        feature = "aperti",
        feature = "bruker",
        feature = "agilent",
        feature = "waters"
    ))]
    pub fn frame(&mut self, h: u32, c: usize, k: usize) -> Result<Vec<u8>> {
        mzlab_core::mobility_frames::pack(&mut **self.reader(h)?, c, k)
    }

    pub fn scan_header(&mut self, h: u32, c: usize, k: usize) -> Result<String> {
        Ok(fields_json(&self.reader(h)?.scan_header(c, k)?))
    }
}

impl Sessions {
    /// The chromatograms of sample `c` without their points.
    pub fn chromatograms(&mut self, h: u32, c: usize) -> Result<String> {
        Ok(chromatograms_json(&self.reader(h)?.chromatograms(c)?))
    }

    /// One chromatogram with its points: `{id, kind, q1, q3, unit, time, intensity}`.
    pub fn chromatogram(&mut self, h: u32, c: usize, id: &str) -> Result<String> {
        Ok(mzlab_lettori::json::chromatogram_json(
            &self.reader(h)?.chromatogram(c, id)?,
        ))
    }

    /// The `method/1` document of sample `c`.
    pub fn method(&mut self, h: u32, c: usize) -> Result<String> {
        self.reader(h)?.method(c)
    }

    /// The spectra of sample `c` the file declares beyond the ones read, or its lost detectors or damaged chromatograms when only they are (`Losses::shown`).
    pub fn missing(&mut self, h: u32, c: usize) -> Result<usize> {
        Ok(self.reader(h)?.losses(c)?.shown())
    }

    /// The spectra sample `c` declares, read or not (`Losses::declared`).
    pub fn declared(&mut self, h: u32, c: usize) -> Result<usize> {
        Ok(self.reader(h)?.losses(c)?.declared)
    }

    /// The key of why sample `c` has scans `missing` (`Losses::shown_cause`), empty when none.
    pub fn cause(&mut self, h: u32, c: usize) -> Result<String> {
        Ok(self.reader(h)?.losses(c)?.shown_cause().to_string())
    }

    /// The `read-report/1` of sample `c`: the same document `file info` gives as `read_report` (`readers::report::of_reader`).
    pub fn read_report(&mut self, h: u32, c: usize) -> Result<String> {
        let l = self.reader(h)?;
        let losses = l.losses(c)?;
        Ok(mzlab_core::readers::report::of_reader(&mut **l, c, &losses))
    }

    /// The header of the mzML of sample `c` (`Lettore::mzml_header`), `null` when the reader has none: `{run, sources, instrument:[acc,name]|null, components:[[kind,acc,name]],
    /// software:[name,version], acquired, serial, source_sha1, source_cv:[[acc,name]], sample:[id,name]|null, run_params:[[name,value]], content:[[acc,name]],
    /// extra_software:[[acc,name,version]], no_ms1, centroided}`.
    pub fn file_header(&mut self, h: u32, c: usize) -> Result<String> {
        Ok(self
            .reader(h)?
            .mzml_header(c)?
            .map_or_else(|| "null".into(), |t| header_json(&t)))
    }
    /// `file_header` with only what the scan table reads (`Reader::table_header`): the header the index builder asks.
    pub fn table_header(&mut self, h: u32, c: usize) -> Result<String> {
        Ok(self
            .reader(h)?
            .table_header(c)?
            .map_or_else(|| "null".into(), |t| header_json(&t)))
    }
}

#[cfg(test)]
#[path = "session_hard.rs"]
mod hard;

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
