//! An `indexedmzML` around an `<mzML>` element that is copied and not written by `MzmlWriter`: every byte is counted and hashed, the start of each spectrum and
//! chromatogram is noted, and `finish` writes the index list and the checksum of `index.rs`. Used by `reindex` and by the rewrite of `mzlab-lettori`.
use std::io::Write;

use super::content::{unique_id, unique_spectrum_id};
use super::index::{tail, Index};
use super::{io, Result, INDEXED_OPEN};

pub struct IndexedOut<'a> {
    out: &'a mut dyn Write,
    idx: Index,
    spectrum_ids: std::collections::HashSet<u64>,
    chrom_ids: Vec<String>,
}

impl<'a> IndexedOut<'a> {
    pub fn new(out: &'a mut dyn Write) -> Self {
        IndexedOut {
            out,
            idx: Index::new(),
            spectrum_ids: Default::default(),
            chrom_ids: Vec::new(),
        }
    }

    pub fn put(&mut self, b: &[u8]) -> Result<()> {
        self.idx.feed(b);
        self.out.write_all(b).map_err(io)
    }

    /// The `<indexedmzML>` start tag on its line; the `<mzML>` element comes next.
    pub fn open(&mut self) -> Result<()> {
        self.put(INDEXED_OPEN.as_bytes())
    }

    /// The id to write for a spectrum (or chromatogram) called `id`: a repeated one gets a number, as `MzmlWriter` gives it.
    pub fn unique(&mut self, spectrum: bool, mut id: String) -> String {
        if !spectrum {
            return unique_id(&mut self.chrom_ids, &id);
        }
        unique_spectrum_id(&mut self.spectrum_ids, &mut id);
        id
    }

    /// Bytes written so far.
    pub fn at(&self) -> u64 {
        self.idx.pos
    }

    /// A spectrum (or chromatogram) called `id`, as its attribute spells it without entities, starts at `at`.
    pub fn mark(&mut self, spectrum: bool, id: String, at: u64) {
        let list = match spectrum {
            true => &mut self.idx.spectra,
            false => &mut self.idx.chroms,
        };
        list.push((id, at));
    }

    /// Spectra and chromatograms noted so far.
    pub fn counts(&self) -> (usize, usize) {
        (self.idx.spectra.len(), self.idx.chroms.len())
    }

    /// After `</mzML>`: the index, its offset and the checksum. Gives the bytes of the whole file.
    pub fn finish(mut self) -> Result<u64> {
        self.put(b"\n")?;
        let pos = self.idx.pos;
        let rest = tail(self.idx);
        self.out.write_all(rest.as_bytes()).map_err(io)?;
        Ok(pos + rest.len() as u64)
    }
}
