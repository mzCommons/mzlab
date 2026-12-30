//! Builder of `.mzlib` files with bounded memory: cleaned spectra are spilled to scratch space as they come; at the end they are read back in
//! (polarity, precursor) order and streamed into the peak and metadata blocks, while the Flash index entries are routed to m/z buckets in the
//! scratch space and sorted one bucket at a time. In memory: one small key per spectrum, the open blocks and one bucket.

use crate::clean::{clean_into, quant_mz, weighted_into, CleanOpts, CleanScratch, MAX_MZ};
use crate::codec::compress;
use crate::error::{Error, Result};
use crate::format::*;
use crate::io::{ExtentStore, Scratch, Sink};
use crate::libinfo::{Declared, Detect};
use crate::spec::{Meta, Spectrum, META_FIELDS};
use crate::util::{crc32c, le_f32, le_f64, le_u16, le_u32};
use mzlab_picchi::sortc;

#[path = "build_parts/index.rs"]
mod index;
pub(crate) use index::read_meta_record;
use index::{chunk_dir_bytes, copy_stream, entry_bytes, write_index_sections};
#[path = "build_parts/complete.rs"]
mod complete;
#[path = "build_parts/dedup.rs"]
mod dedup;
pub use complete::{complete_bytes, complete_index, Completed};
#[path = "build_parts/finish.rs"]
mod finish;
#[path = "build_parts/record.rs"]
mod record;
use record::{quantise_into, record_into};

const S_REC: usize = 0;
/// Largest record stream (bytes) the sorted pass keeps in memory.
const REC_IN_MEMORY: u64 = 48 << 20;
const S_META: usize = 1;
const S_TABLE: usize = 2;
const BUCKETS: usize = 128;
/// Width of an index bucket in 1e-5 Da units (16 Da); the last bucket takes everything above.
const BUCKET_WIDTH: u32 = 16 * 100_000;
const S_FRAG: usize = 3;
const S_NL: usize = S_FRAG + BUCKETS;
/// One `u64` InChIKey hash per spectrum, in arrival order of the sorted pass.
const S_IK: usize = S_NL + BUCKETS;
const N_STREAMS: usize = S_IK + 1;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BuildOpts {
    pub clean: CleanOpts,
    /// Kind and technique stated by the caller; what is left `None` is detected from the records.
    pub declared: Declared,
    /// Leaves out a spectrum that repeats one already added (`build_parts/dedup.rs`); off for user imports, on for the public packages.
    pub dedup: bool,
    /// Also leaves out a near-repeat: the same compound, polarity and precursor (0.001) as an earlier spectrum and a spectral entropy similarity of at least
    /// `dedup::NEAR_SIMILARITY` (0.9) with it. Native packages builder only (as `dedup`, which it needs on).
    pub near_dup: bool,
    /// Writes the library without the two Flash index sections (a «slim» file: about a third of the size, no search until `complete_index` has added them).
    pub slim: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuildInfo {
    pub n_spectra: u32,
    pub n_peaks: u64,
    pub bytes: u64,
    /// Spectra with no peak left after the cleaning.
    pub emptied: u64,
    pub pos: u32,
    pub neg: u32,
}

#[derive(Clone, Copy)]
struct Key {
    prec: f64,
    pol_key: u8,
    orig: u32,
    off: u32,
    len: u32,
}

/// The longest chromatography name (characters); the page input uses the same limit.
pub const MAX_CHROM_CHARS: usize = 200;

pub struct Builder<T: Scratch> {
    store: ExtentStore<T>,
    keys: Vec<Key>,
    opts: BuildOpts,
    next_orig: u32,
    emptied: u64,
    merged: u64,
    dedup: Option<dedup::Dedup>,
    detect: Detect,
    /// Buffers of `add`, reused from one spectrum to the next.
    clean_scratch: CleanScratch,
    mz_buf: Vec<f64>,
    it_buf: Vec<f64>,
    q_buf: Vec<(u32, f64)>,
    rec_buf: Vec<u8>,
    /// Source id, version and source SHA-256 written to the library info.
    source: [String; 3],
    /// The chromatography of the retention times, written to the library info.
    chrom: String,
}

impl<T: Scratch> Builder<T> {
    pub fn new(scratch: T, opts: BuildOpts) -> Self {
        Builder {
            store: ExtentStore::new(scratch, N_STREAMS),
            keys: Vec::new(),
            opts,
            next_orig: 0,
            emptied: 0,
            merged: 0,
            dedup: (opts.dedup || opts.near_dup).then(|| dedup::Dedup::new(opts.near_dup)),
            detect: Detect::default(),
            clean_scratch: CleanScratch::default(),
            mz_buf: Vec::new(),
            it_buf: Vec::new(),
            q_buf: Vec::new(),
            rec_buf: Vec::new(),
            source: Default::default(),
            chrom: String::new(),
        }
    }

    /// States the chromatography the retention times were measured with (column, mobile phase, gradient); written to the library info.
    /// A name longer than [`MAX_CHROM_CHARS`] is refused, never cut: a cut name would no longer match the one a query states.
    pub fn set_chrom(&mut self, chrom: &str) -> crate::error::Result<()> {
        let c = chrom.trim();
        // a name, not a document: bounded so the library info always stays far below the reader's section limit
        if c.chars().count() > MAX_CHROM_CHARS {
            return Err(crate::error::Error::too_large("chrom"));
        }
        self.chrom = c.to_string();
        Ok(())
    }

    /// Keeps at most `n` peaks (the highest) of the spectra added from now on (`CleanOpts::max_peaks`): a merged package cuts the noisy GNPS spectra to 30
    /// and leaves the others whole. `n` is limited to the format's `MAX_PEAKS`.
    pub fn set_max_peaks(&mut self, n: usize) {
        self.opts.clean.max_peaks = n.clamp(1, crate::clean::MAX_PEAKS);
    }

    /// States where the library comes from (catalogue id, version, SHA-256 of the source file); written to the library info.
    pub fn set_source(&mut self, source: &str, version: &str, sha256: &str) {
        self.source = [source.into(), version.into(), sha256.into()];
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Spectra left out so far as repeats of an earlier one (`BuildOpts::dedup`).
    pub fn merged(&self) -> u64 {
        self.merged
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Cleans and stores a spectrum. `Ok(false)`: nothing left after the cleaning, or a repeat left out by `dedup` (counted, not an error).
    pub fn add(&mut self, s: &Spectrum) -> Result<bool> {
        if self.keys.len() as u64 >= MAX_SPECTRA as u64 - 1 {
            return Err(Error::too_large("spectra"));
        }
        let orig = self.next_orig;
        self.next_orig = self.next_orig.wrapping_add(1);
        clean_into(
            s.prec,
            &s.mz,
            &s.it,
            &self.opts.clean,
            &mut self.clean_scratch,
            &mut self.mz_buf,
            &mut self.it_buf,
        );
        // quantise; peaks that land on the same m/z unit are merged
        let mut q = std::mem::take(&mut self.q_buf);
        quantise_into(&self.mz_buf, &self.it_buf, &mut q);
        if q.is_empty()
            || !((s.prec > 0.0 || (s.prec == 0.0 && (s.ei || s.ri.is_some()))) && s.prec < MAX_MZ)
        {
            self.emptied += 1;
            self.q_buf = q;
            return Ok(false);
        }
        let mx = q.iter().fold(0.0f64, |a, x| a.max(x.1));
        let mut rec = std::mem::take(&mut self.rec_buf);
        rec.clear();
        record_into(&mut rec, s, &q, mx, orig);
        if self.dedup.as_mut().is_some_and(|d| d.repeats(s, &rec)) {
            self.merged += 1;
            self.q_buf = q;
            self.rec_buf = rec;
            return Ok(false);
        }
        let off = u32::try_from(self.store.len(S_REC)).map_err(|_| Error::too_large("records"))?;
        self.keys
            .try_reserve(1)
            .map_err(|_| Error::memory_budget())?;
        self.store.append(S_REC, &rec)?;
        self.detect.observe(s);
        self.keys.push(Key {
            prec: s.prec,
            pol_key: pol_key(s.pol),
            orig,
            off,
            len: rec.len() as u32,
        });
        self.q_buf = q;
        self.rec_buf = rec;
        Ok(true)
    }
}

/// Convenience for tests and small libraries: builds in memory.
pub fn build_in_memory(spectra: &[Spectrum], opts: BuildOpts) -> Result<(Vec<u8>, BuildInfo)> {
    let mut b = Builder::new(Vec::<u8>::new(), opts);
    for s in spectra {
        b.add(s)?;
    }
    let mut out = Vec::new();
    let info = b.finish(&mut out)?;
    Ok((out, info))
}
