//! The base of the containers `.mzfeatf` and `.mzfeat` (magic, alignment, version, error, origin, size of the pieces, the section written in
//! pieces) that `store` writes and `store_read` reads, apart from both so that the reader and `evid` do not depend on the writer. `store` re-exports it.

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::ReadAt;

use crate::facts::FileFacts;

pub(crate) const MAGIC: &[u8; 8] = b"MZFEAT01";
pub(crate) const ALIGN: usize = 64;
/// Version of the container of the aligned table (`"version"` of its meta): 2 adds the `id`, the summaries of the rows and, optional, the identity columns (`identity` = 1 in the meta); the files of version 1 are still read.
pub const TABLE_FORMAT: i64 = 2;
/// Version written when the table holds the optional per-cell `snr` column (`Aligned::snr`, opt-in `cell_snr`); a table without it keeps `TABLE_FORMAT`, byte for byte. The reader accepts up to this one.
pub const TABLE_FORMAT_SNR: i64 = 3;

pub(crate) fn bad() -> Error {
    Error::new("error.badMzfeat")
}

/// Any `ReadAt` behind one type, so that the whole table reader is compiled once and not once for each kind of source (about 8 KB of `.wasm`).
pub(crate) struct AnySource<'a>(pub(crate) &'a mut dyn ReadAt);

impl ReadAt for AnySource<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.0.read_at(off, buf)
    }
}

/// What the meta says about the origin of a table.
#[derive(Debug, Clone, Default)]
pub struct Origin {
    /// `(name, SHA-256)` of every input file, in the order of the files of the table.
    pub inputs: Vec<(String, String)>,
    /// SHA-256 of the file each input is a copy of (`spectra.centroid`), same order as `inputs`; empty for an input that is no copy. A shorter list stands for
    /// empty ones, and the meta names only the others: a table with no copy has the bytes it always had.
    pub originals: Vec<String>,
    /// How each input was acquired (meta `columns`, same order as `inputs`); empty when not read.
    pub facts: Vec<FileFacts>,
    /// SHA-256 of the `samples/1` document of the series (meta `samples`), when there is one.
    pub samples: Option<String>,
    /// `(step, seconds)`; leave empty to get the same bytes in two runs.
    pub times: Vec<(String, f64)>,
}

impl Origin {
    /// The origin of the table of one file: its name, its SHA-256 and the one of the file it is a copy of (empty when it is none).
    pub fn of_file(name: &str, sha256: String, original: &str) -> Origin {
        Origin {
            inputs: vec![(name.to_string(), sha256)],
            originals: vec![original.to_string()],
            ..Origin::default()
        }
    }

    /// Adds the inputs of `other`, with their originals, after the ones of this origin.
    pub fn add_inputs(&mut self, other: Origin) {
        self.originals.resize(self.inputs.len(), String::new());
        self.inputs.extend(other.inputs);
        self.originals.extend(other.originals);
    }

    /// The SHA-256 of the file input `k` is a copy of; `None` when it is no copy, or an older table that does not say.
    pub fn original(&self, k: usize) -> Option<&str> {
        let copy = &self.inputs.get(k)?.1;
        let original = self.originals.get(k)?;
        (!original.is_empty() && original != copy).then_some(original)
    }
}

/// Elements converted and written at a time (the buffer of a write is at most `PIECE * 8` bytes).
pub(crate) const PIECE: usize = 8192;

/// A section that is written in pieces and whose length is known beforehand (the `evid` graph: tens of MB that never exist as one buffer).
pub trait Section {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Gives the bytes, in order, to `put`; they must add up to `len()`.
    fn emit(&mut self, put: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()>;
}

impl Section for &[u8] {
    fn len(&self) -> usize {
        <[u8]>::len(self)
    }
    fn emit(&mut self, put: &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> {
        put(self)
    }
}

/// Which columns of a `.mzfeatf` a reader wants and which rows (a half-open range of m/z; the file is sorted by m/z).
#[derive(Clone, Copy)]
pub struct Want {
    /// Only what the alignment reads (m/z, RT, limits, area, height, flags, charge, role, family): 39 bytes per row instead of 91.
    pub lean: bool,
    pub mz: Option<(f64, f64)>,
    /// With `lean`, also the S/N column (4 more bytes a row): only the alignment with `cell_snr` asks for it.
    pub snr: bool,
}

impl Want {
    pub const ALL: Want = Want {
        lean: false,
        mz: None,
        snr: false,
    };
}
